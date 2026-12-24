"""Isolated native clients that publish their own test results in their title."""

import os
import subprocess
import time
from contextlib import contextmanager
from pathlib import Path

from .clipboard import stop_client
from .control import ControlError

FIXTURES = Path(__file__).resolve().parents[1] / "fixtures/keyboard"


def command(name, profile):
    python = os.environ.get("KEYBOARD_TEST_PYTHON", "python3")
    if name == "qt":
        return [python, str(FIXTURES / "qt.py")]
    if name == "game":
        return [python, str(FIXTURES / "game.py")]
    if name == "firefox":
        (profile / "user.js").write_text(
            'user_pref("browser.aboutwelcome.enabled", false);\nuser_pref("browser.shell.checkDefaultBrowser", false);\nuser_pref("browser.startup.firstrunSkipsHomepage", true);\n'
        )
        return [
            "firefox",
            "--no-remote",
            "--new-instance",
            "--profile",
            str(profile),
            (FIXTURES / "editor.html").as_uri(),
        ]
    if name == "electron":
        return [
            "electron",
            "--ozone-platform=wayland",
            "--enable-wayland-ime",
            "--wayland-text-input-version=3",
            f"--user-data-dir={profile}",
            str(FIXTURES / "electron.cjs"),
        ]
    raise ValueError(name)


@contextmanager
def client(smoke, env, name):
    profile = smoke.artifacts / f"{name}-profile"
    profile.mkdir(mode=0o700)
    command_line = command(name, profile)
    local = {
        **env,
        "QT_QPA_PLATFORM": "wayland",
        "MOZ_ENABLE_WAYLAND": "1",
        "SDL_VIDEODRIVER": "wayland",
        "SDL_VIDEO_WAYLAND_ALLOW_LIBDECOR": "0",
        "HOME": str(profile),
    }
    for key in (
        "DISPLAY",
        "XAUTHORITY",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "AT_SPI_BUS_ADDRESS",
        "QT_IM_MODULE",
    ):
        local.pop(key, None)
    with (smoke.artifacts / f"{name}.log").open("w") as log:
        proc = subprocess.Popen(command_line, env=local, stdout=log, stderr=log)
        try:

            def window():
                if proc.poll() is not None:
                    raise ControlError(f"{name} exited early, see {name}.log")
                return next(
                    (
                        w
                        for w in smoke.control.status()["windows"]
                        if w["mapped"] and "Keyboard probe [" in w["title"]
                    ),
                    None,
                )

            win = smoke.until(f"{name} fixture", window)
            smoke.record(
                "keyboard-client",
                name=name,
                window=win,
                pid=proc.pid,
                argv=command_line,
            )
            if win["client_type"] != "wayland":
                raise ControlError(f"{name} did not use Wayland")
            yield win["id"]
        finally:
            stop_client(proc)
    smoke.until(f"{name} unmapped", lambda: smoke.window(win["id"]) is None)


def check(smoke, env, name, keys, tap):
    with client(smoke, env, name) as wid:

        def expect(text):
            def matches():
                window = smoke.window(wid)
                return (
                    window
                    and window["focused"]
                    and f"Keyboard probe [{text}]" in window["title"]
                )

            smoke.until(f"{name} content {text!r}", matches)

        time.sleep(0.6)
        window = smoke.window(wid)
        if name == "game" and not window["fullscreen"]:
            smoke.control.request(f"fullscreen-window {wid} true")
            smoke.until(
                "fullscreen presentation", lambda: smoke.window(wid)["fullscreen"]
            )
        if name != "game":
            tap(
                smoke.control,
                window["x"] + window["width"] // 2,
                window["y"] + window["height"] * 2 // 3,
            )
            time.sleep(1.2)

        def status():
            return smoke.control.status().get("soft_keyboard")

        automatic = name != "game"
        if not automatic:
            smoke.control.request("toggle-keyboard")
        panel = smoke.until(f"{name} keyboard", status)
        if panel["automatic"] != automatic:
            raise ControlError(f"unexpected activation for {name}")
        smoke.record("keyboard-opening", client=name, automatic=automatic, panel=panel)
        smoke.capture(f"{name}-open")
        if name == "game":
            if not smoke.window(wid)["fullscreen"]:
                raise ControlError("SDL game did not enter fullscreen")
            keys("a", "Ctrl", "c")
            expect("40-cyan")
            smoke.record("game-input", fullscreen=True, movement=40, shortcut="Ctrl+C")
        else:
            keys("q", "é", "Emoji", "😀", "Emoji", "a")
            time.sleep(0.3)
            smoke.capture(f"{name}-typed")
            smoke.record("editor-result", client=name, title=smoke.window(wid)["title"])
            expect("qé😀a")
            keys("Ctrl", "a", "Ctrl", "c", "Back")
            expect("")
            keys("Ctrl", "v")
            expect("qé😀a")
            smoke.record("editor-paste", client=name, text="qé😀a")
        smoke.capture(f"{name}-result")
        if not automatic:
            keys("Hide")
    smoke.until("keyboard dismissed", lambda: not status())
