"""Run cross-app clipboard acceptance on an owned native VT session."""

import argparse
import hashlib
import math
import os
import subprocess
from pathlib import Path

from .clipboard import run_clipboard
from .control import ControlError
from .keyboard_smoke import run_keyboard
from .smoke import Smoke

ROOT = Path(__file__).resolve().parents[2]


def run(args):
    fixture = ROOT / "target/debug/hearthspace-clipboard-test"
    if not fixture.is_file():
        raise ControlError(
            "build the clipboard fixture with --features test-apps first"
        )
    if (args.session / "session.json").exists():
        raise ControlError("clipboard smoke requires a new session directory")
    smoke = Smoke(args)
    with fixture.open("rb") as binary:
        smoke.record(
            "clipboard-fixture",
            path=str(fixture),
            sha256=hashlib.file_digest(binary, "sha256").hexdigest(),
        )
    error = None
    try:
        smoke.launcher(
            "start",
            "--no-build",
            *(["--isolated-profile"] if args.keyboard else []),
            "--watchdog",
            str(math.ceil(args.timeout + 90)),
        )
        manifest = smoke.connect()
        smoke.record("ready", manifest=manifest, status=smoke.control.status())
        env = {
            **os.environ,
            "XDG_RUNTIME_DIR": manifest["runtime_dir"],
            "WAYLAND_DISPLAY": manifest["wayland_display"],
            "DBUS_SESSION_BUS_ADDRESS": manifest["dbus_session_bus_address"],
            "GSETTINGS_BACKEND": "memory",
        }
        env.pop("DBUS_SESSION_BUS_PID", None)
        if args.keyboard:
            run_keyboard(smoke, env, fixture, manifest)
        else:
            run_clipboard(smoke, env, fixture)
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
    parser.add_argument("--timeout", type=float, default=120)
    parser.add_argument("--log-level", default="info")
    parser.add_argument(
        "--keyboard",
        action="store_true",
        help="exercise on-screen input in GTK and foot in an isolated profile",
    )
    parser.add_argument(
        "--keyboard-apps",
        nargs="+",
        choices=("gtk", "foot", "qt", "firefox", "electron", "game"),
        help="run selected on-screen keyboard checks",
    )
    parser.add_argument(
        "--keyboard-scale",
        type=float,
        choices=(1, 1.25, 1.5, 1.75, 2),
        help="set the isolated test output scale",
    )
    args = parser.parse_args()
    if args.keyboard_apps or args.keyboard_scale:
        args.keyboard = True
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
        print(f"clipboard smoke failed: {error}")
        return 1
