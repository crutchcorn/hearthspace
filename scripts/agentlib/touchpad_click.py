"""Native clickfinger regression through uinput, libinput, and a Wayland client."""

import argparse
import json
import math
import os
import shutil
import subprocess
from contextlib import contextmanager
from pathlib import Path

from .control import ControlError
from .input import Input
from .smoke import Smoke
from .touchpad import TouchDevice


@contextmanager
def client(smoke, manifest):
    state = smoke.artifacts / "client-state.json"
    fixture = Path(__file__).resolve().parents[1] / "tests/fixtures/touchpad_click.py"
    env = {
        **os.environ,
        "DBUS_SESSION_BUS_ADDRESS": manifest["dbus_session_bus_address"],
        "XDG_RUNTIME_DIR": manifest["runtime_dir"],
        "WAYLAND_DISPLAY": manifest["wayland_display"],
        "GDK_BACKEND": "wayland",
        "GSETTINGS_BACKEND": "memory",
    }
    for name in ("DISPLAY", "AT_SPI_BUS_ADDRESS", "HEARTHSPACE_COMMAND_SOCKET"):
        env.pop(name, None)
    with (smoke.artifacts / "client.log").open("w") as log:
        process = subprocess.Popen(
            ["/usr/bin/python3", str(fixture), str(state)],
            env=env,
            stdout=log,
            stderr=log,
        )
        try:

            def mapped():
                if process.poll() is not None:
                    raise ControlError("touchpad click client exited early")
                return next(
                    (
                        window
                        for window in smoke.control.status()["windows"]
                        if window.get("title") == "Touchpad click fixture"
                        and window.get("mapped")
                        and state.exists()
                    ),
                    None,
                )

            window = smoke.until("mapped click client", mapped)
            smoke.capture("client-ready")
            yield state, window
        finally:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=5)


def click(smoke, device, state, window, fingers, button, *, phase="initial"):
    # Opening another app can move the canvas projection. Resolve the stable
    # client identity again instead of reusing its original screen coordinates.
    window = smoke.window(window["id"])
    if window is None:
        raise ControlError("click fixture disappeared")
    with Input(smoke.control) as inputs:
        inputs.motion(
            window["x"] + window["width"] / 2, window["y"] + window["height"] / 2
        )
    before = json.loads(state.read_text())["events"]
    device.request("begin", fingers=fingers, distance=300)
    device.request("button", pressed=True)
    expected = [*before, {"button": button, "pressed": True}]

    def received(events):
        current = json.loads(state.read_text())
        if current["events"] != events[: len(current["events"])]:
            raise ControlError(
                f"wrong button sequence: {current['events']}, expected {events}"
            )
        return current if current["events"] == events else None

    smoke.until(f"{fingers}-finger button press", lambda: received(expected))
    # Lifting contacts first must still release the logical button chosen on press.
    device.request("end")
    device.request("button", pressed=False)
    expected.append({"button": button, "pressed": False})
    smoke.until(f"{fingers}-finger button release", lambda: received(expected))
    if button == 3:
        smoke.until(
            "client context menu", lambda: json.loads(state.read_text())["menu"]
        )
    smoke.capture(f"{phase}-{fingers}-finger-button-{button}")
    smoke.record("client-button", phase=phase, fingers=fingers, events=expected[-2:])
    if button == 3:
        with Input(smoke.control) as inputs:
            inputs.chord("escape")
        smoke.until(
            "dismissed client menu", lambda: not json.loads(state.read_text())["menu"]
        )


def acceptance(smoke, manifest):
    with (
        client(smoke, manifest) as (state, window),
        (smoke.artifacts / "libinput.log").open("w") as log,
    ):
        with TouchDevice(
            smoke.directory, log, deadline=smoke.control.deadline
        ) as device:
            smoke.record("touchpad-added", device=device.device)
            click(smoke, device, state, window, 1, 1)
            click(smoke, device, state, window, 2, 3)
            click(smoke, device, state, window, 3, 2)
        if Path(device.device["device"]).exists():
            raise ControlError("temporary touchpad survived cleanup")
        # A newly discovered device must receive the same policy after unplug.
        with TouchDevice(
            smoke.directory, log, deadline=smoke.control.deadline
        ) as device:
            click(smoke, device, state, window, 2, 3, phase="replacement")
        if Path(device.device["device"]).exists():
            raise ControlError("replacement touchpad survived cleanup")


def run(args):
    if (args.session / "session.json").exists():
        raise ControlError("touchpad click smoke requires a new session directory")
    if shutil.which("libinput") is None:
        raise ControlError("touchpad click smoke requires libinput-tools")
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
    except BaseException as error:
        smoke.record("operation-failed", error=str(error))
        raise
    finally:
        if (smoke.directory / "session.json").exists():
            smoke.launcher("stop")
            smoke.verify_restored()
    smoke.record("complete", ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--session", type=Path, required=True)
    parser.add_argument("--timeout", type=float, default=90)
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
        print(f"touchpad click smoke failed: {error}")
        return 1
