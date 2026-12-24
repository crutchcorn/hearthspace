"""Exercise the native docked keyboard against real GTK editors and a PTY."""

import subprocess
import sys
import time
from contextlib import ExitStack

from .clipboard import ClipboardRun, stop_client
from .control import ControlError
from .viewport_fixture import set_viewport


def targets(output):
    """Interior points in the default dock, in output-logical coordinates."""
    width, height = output["logical_width"], output["logical_height"]
    if width < 1024 or height < 720:
        raise ControlError("keyboard smoke requires at least 1024×720 logical pixels")
    dock = min(430, max(310, (height * 43 + 50) // 100))
    top = height - dock
    row = (dock - 62) / 4
    points = {
        "e": (width / 4 + 6, top + 51 + row / 2),
        "é": (width / 4 + 6 - 80, top + 28),
        "q": (width * 0.055, top + 51 + row / 2),
        "a": (width * 0.10, top + 51 + row * 1.5),
        "c": (width * 0.40, top + 51 + row * 2.5),
        "v": (width * 0.50, top + 51 + row * 2.5),
        "Back": (width * 0.92, top + 51 + row * 2.5),
        "Ctrl": (width * 0.045, top + 51 + row * 3.5),
        "Emoji": (width - 73, top + 27),
        "😀": (360, top + 27),
        "Hide": (width - 32, top + 27),
    }
    return {
        name: (round(x + output["logical_x"]), round(y + output["logical_y"]))
        for name, (x, y) in points.items()
    }


def tap(control, x, y, *, slide=None):
    control.request(f"touch-down keyboard-smoke 1 {x} {y}")
    try:
        control.request("touch-frame keyboard-smoke")
        if slide:
            time.sleep(0.65)
            control.request(f"touch-motion keyboard-smoke 1 {slide[0]} {slide[1]}")
            control.request("touch-frame keyboard-smoke")
            time.sleep(0.15)
    finally:
        control.request("touch-up keyboard-smoke 1")
        control.request("touch-frame keyboard-smoke")


def editor(run, keys, backend):
    client = run.launch(backend, f"keyboard-{backend}", 80)
    run.focus(client)
    window = run.window(client)
    if backend == "wayland":
        tap(run.control, window["x"] + 80, window["y"] + 120)
    else:
        run.control.request("toggle-keyboard")
    time.sleep(1)
    run.smoke.capture(f"{backend}-open")
    keys("q")
    run.wait(client, "keyboard letter", lambda s: s.get("text") == "q")
    if backend == "wayland":
        keys("é")
        run.wait(client, "long-press accent", lambda s: s.get("text") == "qé")
    # A trailing letter ensures a missing X11 keysym cannot be confused
    # with an outstanding asynchronous delivery or a dead input connection.
    keys("Emoji", "😀", "Emoji", "a")
    state = run.wait(
        client, "typing after emoji", lambda s: s.get("text", "").endswith("a")
    )
    text = state["text"]
    expected = "qé😀a" if backend == "wayland" else "q😀a"
    if text != expected:
        if backend != "x11" or text != "qa":
            raise ControlError(f"unexpected {backend} text {text!r}")
        run.smoke.record(
            "unsupported", backend=backend, feature="emoji keysym", observed=text
        )
    run.smoke.capture(f"{backend}-typed")
    keys("Ctrl", "a", "Ctrl", "c")
    run.wait(
        client,
        "Ctrl+C clipboard ownership",
        lambda s: s.get("clipboard_revision", 0) > state["clipboard_revision"],
    )
    keys("Back")
    run.wait(client, "delete selection", lambda s: s.get("text") == "")
    keys("Ctrl", "v")
    run.wait(
        client,
        "paste exact selection",
        lambda s: (
            s.get("paste_completed", 0) > state["paste_completed"]
            and s.get("text") == text
            and s.get("focused")
        ),
    )
    run.smoke.capture(f"{backend}-paste")
    run.smoke.record(
        "keyboard-copy", backend=backend, text=text, automatic=backend == "wayland"
    )
    if backend == "x11":
        keys("Hide")
    # Leave the automatic keyboard visible when the Wayland client exits.
    stop_client(client["process"])
    run.smoke.until("editor exit", lambda: run.window(client) is None)


INTERRUPT = """
import signal, sys
from pathlib import Path
def interrupted(*_):
    Path(sys.argv[2]).touch()
signal.signal(signal.SIGINT, interrupted)
Path(sys.argv[1]).touch()
while True:
    signal.pause()
"""


def terminal(smoke, env, keys):
    ready = smoke.artifacts / "terminal-ready"
    signal = smoke.artifacts / "terminal-interrupted"
    with (smoke.artifacts / "foot.log").open("w") as log:
        process = subprocess.Popen(
            [
                "foot",
                "--config=/dev/null",
                "--app-id=foot-keyboard-smoke",
                sys.executable,
                "-I",
                "-c",
                INTERRUPT,
                str(ready),
                str(signal),
            ],
            env=env,
            stdout=log,
            stderr=log,
        )
        try:

            def focused():
                if process.poll() is not None:
                    raise ControlError("terminal exited, see foot.log")
                return ready.exists() and any(
                    w["focused"] and w["app_id"] == "foot-keyboard-smoke"
                    for w in smoke.control.status()["windows"]
                )

            smoke.until("foreground terminal", focused)
            smoke.control.request("toggle-keyboard")
            time.sleep(1)
            smoke.capture("terminal-open")
            if signal.exists():
                raise ControlError("unexpected signal before keyboard input")
            keys("Ctrl", "c")
            smoke.until("terminal SIGINT", signal.exists)
            smoke.record("keyboard-interrupt", client="foot", signal="SIGINT")
        finally:
            stop_client(process)


def run_keyboard(smoke, env, fixture):
    outputs = smoke.control.status()["outputs"]
    if len(outputs) != 1:
        raise ControlError("keyboard smoke currently requires one output")
    points = targets(outputs[0])
    set_viewport(smoke, x=0, y=0, scale=1)

    def keys(*names):
        for name in names:
            if name == "é":
                tap(smoke.control, *points["e"], slide=points["é"])
            else:
                tap(smoke.control, *points[name])
            time.sleep(0.10)

    with ExitStack() as resources:
        run = ClipboardRun(smoke, env, fixture, resources)
        for backend in ("wayland", "x11"):
            editor(run, keys, backend)
        terminal(smoke, env, keys)
