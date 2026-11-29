"""Native Settings preferences verified by actual client button and scroll events."""

import argparse
import json
import math
import os
import subprocess
from contextlib import contextmanager
from pathlib import Path

from .control import ControlError
from .daily_checks import a11y, read_line
from .favorite_ui import SETTINGS
from .input import Input
from .smoke import Smoke
from .touchpad import TouchDevice
from .touchpad_click import click, client

LABELS = {
    "two_finger_right_click": "Two-finger right-click",
    "touchpad_natural_scroll": "Touchpad natural scrolling",
    "mouse_natural_scroll": "Mouse natural scrolling",
}


def selector(name, condition=""):
    return f"{SETTINGS}//*[@role='toggle button' and @name='{name}' and @showing='true'{condition}]"


def applied(smoke, field, enabled):
    return smoke.until(
        f"applied native {field}={enabled}",
        lambda: smoke.control.status()["input_settings"][field] == enabled,
    )


def set_toggle(smoke, field, enabled, *, keyboard=False):
    smoke.control.request(f"focus-window {smoke.settings_id}")
    name = LABELS[field]
    target = selector(name)
    smoke.until(f"ready {name}", lambda: a11y(smoke, "find", target)["elements"])
    previous = smoke.control.status()["input_settings"][field]
    previous_state = " and @pressed='true'" if previous else " and not(@pressed='true')"
    smoke.until(
        f"current {name}",
        lambda: a11y(smoke, "find", selector(name, previous_state))["elements"],
    )
    if previous == enabled:
        return
    if keyboard:
        focus_toggle(smoke, name)
        with Input(smoke.control) as inputs:
            smoke.capture("input-keyboard-focus")
            inputs.chord("space")
    else:
        a11y(smoke, "activate", target, capture=False)
    checked = " and @pressed='true'" if enabled else " and not(@pressed='true')"
    smoke.until(
        f"saved {name}",
        lambda: a11y(smoke, "find", selector(name, checked))["elements"],
    )
    applied(smoke, field, enabled)
    smoke.record("input-toggle", name=name, enabled=enabled, keyboard=keyboard)


def focus_toggle(smoke, name):
    with Input(smoke.control) as inputs:
        for _ in range(20):
            if a11y(smoke, "find", selector(name, " and @focused='true'"))["elements"]:
                return
            inputs.chord("tab")
    raise ControlError(f"Tab did not reach {name}")


@contextmanager
def settings(smoke, manifest, label):
    env = {
        **os.environ,
        "DBUS_SESSION_BUS_ADDRESS": manifest["dbus_session_bus_address"],
        "XDG_RUNTIME_DIR": manifest["runtime_dir"],
        "WAYLAND_DISPLAY": manifest["wayland_display"],
        "HEARTHSPACE_SETTINGS_SOCKET": manifest["settings_socket"],
        "HEARTHSPACE_COMMAND_SOCKET": manifest["command_socket"],
    }
    for name in ("DISPLAY", "AT_SPI_BUS_ADDRESS", "DBUS_SESSION_BUS_PID"):
        env.pop(name, None)
    for name in ("CONFIG", "DATA", "STATE", "CACHE"):
        directory = smoke.artifacts / "settings-profile" / name.lower()
        directory.mkdir(parents=True, exist_ok=True)
        env[f"XDG_{name}_HOME"] = str(directory)
    with (smoke.artifacts / f"settings-{label}.log").open("w") as log:
        process = subprocess.Popen(
            [
                str(Path(manifest["binary_dir"]) / "hearthspace-settings"),
                "--page",
                "input",
            ],
            env=env,
            stdout=log,
            stderr=log,
        )
        try:

            def mapped():
                if process.poll() is not None:
                    raise ControlError("Settings exited before becoming ready")
                return next(
                    (
                        window
                        for window in smoke.control.status()["windows"]
                        if window["title"] == "Hearthspace Settings"
                        and window.get("mapped")
                    ),
                    None,
                )

            window = smoke.until("mapped input Settings", mapped)
            smoke.settings_id = window["id"]
            smoke.control.request(f"resize-window {smoke.settings_id} 680 600")
            smoke.until(
                "resized Settings",
                lambda: smoke.window(smoke.settings_id)["height"] >= 590,
            )
            smoke.until(
                "ready input controls",
                lambda: a11y(smoke, "find", selector(LABELS["two_finger_right_click"]))[
                    "elements"
                ],
            )
            smoke.capture(f"input-{label}")
            yield
        finally:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=5)


def focus_client(smoke, window):
    smoke.control.request(f"focus-window {window['id']}")
    current = smoke.until(
        "focused input client",
        lambda: (
            value
            if (value := smoke.window(window["id"])) and value.get("focused")
            else None
        ),
    )
    with Input(smoke.control) as inputs:
        inputs.motion(
            current["x"] + current["width"] / 2, current["y"] + current["height"] / 2
        )


def scroll(smoke, device, state, window, kind, label):
    focus_client(smoke, window)
    before = len(json.loads(state.read_text())["scrolls"])
    if kind == "touchpad":
        device.request("begin", fingers=2, distance=300)
        device.request("move", distance=300, translation=(0, 300))
        device.request("end")
    else:
        device.request("scroll", clicks=1)

    def received():
        values = json.loads(state.read_text())["scrolls"][before:]
        total = sum(value["y"] for value in values)
        return total if abs(total) > 0.01 else None

    total = smoke.until(f"{label} client scroll", received)
    smoke.record("client-scroll", name=label, kind=kind, vertical=total)
    return total


def daemon_set(smoke, manifest, request):
    response = read_line(
        manifest["settings_socket"], (request + "\n").encode(), smoke.control.deadline
    )
    if not response.startswith("ok "):
        raise ControlError(f"settings request failed: {response}")


def acceptance(smoke, manifest):
    with (
        client(smoke, manifest) as (state, window),
        settings(smoke, manifest, "initial"),
    ):
        with (
            (smoke.artifacts / "libinput.log").open("w") as log,
            TouchDevice(smoke.directory, log, deadline=smoke.control.deadline) as pad,
            TouchDevice(
                smoke.directory, log, kind="mouse", deadline=smoke.control.deadline
            ) as mouse,
        ):
            set_toggle(smoke, "two_finger_right_click", False, keyboard=True)
            focus_client(smoke, window)
            click(smoke, pad, state, window, 2, 1, phase="disabled")
            set_toggle(smoke, "two_finger_right_click", True)
            focus_client(smoke, window)
            click(smoke, pad, state, window, 2, 3, phase="enabled")
            # A preference commit during a held click must not change its release.
            focus_client(smoke, window)
            before = json.loads(state.read_text())["events"]
            pad.request("begin", fingers=2, distance=300)
            pad.request("button", pressed=True)
            smoke.until(
                "held right press",
                lambda: (
                    json.loads(state.read_text())["events"]
                    == [*before, {"button": 3, "pressed": True}]
                ),
            )
            daemon_set(smoke, manifest, "set two-finger-right-click false")
            applied(smoke, "two_finger_right_click", False)
            pad.request("end")
            pad.request("button", pressed=False)
            expected = [
                *before,
                {"button": 3, "pressed": True},
                {"button": 3, "pressed": False},
            ]
            smoke.until(
                "original right release",
                lambda: json.loads(state.read_text())["events"] == expected,
            )
            smoke.until(
                "held-click context menu", lambda: json.loads(state.read_text())["menu"]
            )
            smoke.capture("held-click-release-preserved")
            with Input(smoke.control) as inputs:
                inputs.chord("escape")
            smoke.until(
                "dismissed held-click menu",
                lambda: not json.loads(state.read_text())["menu"],
            )
            set_toggle(smoke, "two_finger_right_click", True)
            standard_pad = scroll(
                smoke, pad, state, window, "touchpad", "touchpad-standard"
            )
            standard_mouse = scroll(
                smoke, mouse, state, window, "mouse", "mouse-standard"
            )
            set_toggle(smoke, "touchpad_natural_scroll", True)
            natural_pad = scroll(
                smoke, pad, state, window, "touchpad", "touchpad-natural"
            )
            unchanged_mouse = scroll(
                smoke, mouse, state, window, "mouse", "mouse-unaffected"
            )
            if standard_pad * natural_pad >= 0 or standard_mouse * unchanged_mouse <= 0:
                raise ControlError(
                    "touchpad scrolling preference also changed the mouse or did not invert"
                )
            set_toggle(smoke, "mouse_natural_scroll", True)
            natural_mouse = scroll(
                smoke, mouse, state, window, "mouse", "mouse-natural"
            )
            if standard_mouse * natural_mouse >= 0:
                raise ControlError("mouse natural scrolling did not invert")
            set_toggle(smoke, "touchpad_natural_scroll", False)
            restored_pad = scroll(
                smoke, pad, state, window, "touchpad", "touchpad-restored"
            )
            retained_mouse = scroll(
                smoke, mouse, state, window, "mouse", "mouse-still-natural"
            )
            if restored_pad * standard_pad <= 0 or retained_mouse * natural_mouse <= 0:
                raise ControlError(
                    "restoring touchpad direction changed the mouse preference"
                )
        if any(Path(device.device["device"]).exists() for device in (pad, mouse)):
            raise ControlError("owned input device survived cleanup")
        with (
            (smoke.artifacts / "replacement-mouse.log").open("w") as log,
            TouchDevice(
                smoke.directory, log, kind="mouse", deadline=smoke.control.deadline
            ) as replacement,
        ):
            replaced_mouse = scroll(
                smoke, replacement, state, window, "mouse", "replacement-mouse-natural"
            )
            if replaced_mouse * natural_mouse <= 0:
                raise ControlError("hotplug did not retain mouse scrolling preference")
        smoke.control.request(f"focus-window {smoke.settings_id}")
        smoke.capture("input-configured")
        from .input_settings_visual import inspect

        inspect(smoke)
    with settings(smoke, manifest, "reopened"):
        for field, enabled in (
            ("two_finger_right_click", True),
            ("touchpad_natural_scroll", False),
            ("mouse_natural_scroll", True),
        ):
            checked = " and @pressed='true'" if enabled else " and not(@pressed='true')"
            smoke.until(
                f"reopened {field}",
                lambda field=field, checked=checked: a11y(
                    smoke, "find", selector(LABELS[field], checked)
                )["elements"],
            )
        smoke.record(
            "input-preferences-retained",
            settings=smoke.control.status()["input_settings"],
        )


def run(args):
    if (args.session / "session.json").exists():
        raise ControlError("input settings smoke requires a new session directory")
    subprocess.run(
        [
            "/usr/bin/python3",
            "-c",
            "import evdev, gi; gi.require_version('Gtk', '3.0'); from gi.repository import Gtk",
        ],
        check=True,
        timeout=5,
    )
    smoke = Smoke(args)
    error = None
    try:
        smoke.launcher(
            "start",
            "--no-build",
            "--isolated-profile",
            "--watchdog",
            str(math.ceil(args.timeout + 90)),
        )
        manifest = smoke.connect()
        smoke.record("ready", manifest=manifest, status=smoke.control.status())
        acceptance(smoke, manifest)
    except BaseException as failure:
        error = failure
        smoke.record("operation-failed", error=str(failure))
        raise
    finally:
        if (smoke.directory / "session.json").exists():
            try:
                smoke.launcher("stop")
                smoke.verify_restored()
            except BaseException as failure:
                smoke.record("recovery-failed", error=str(failure))
                if error is None:
                    raise
    smoke.record("complete", ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--session", type=Path, required=True)
    parser.add_argument("--timeout", type=float, default=180)
    parser.add_argument("--log-level", default="info")
    args = parser.parse_args()
    try:
        run(args)
        return 0
    except (
        ControlError,
        OSError,
        ValueError,
        KeyError,
        subprocess.SubprocessError,
        KeyboardInterrupt,
    ) as error:
        print(f"input settings smoke failed: {error}")
        return 1
