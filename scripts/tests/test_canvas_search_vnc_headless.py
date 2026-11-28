"""Search must accept remote input while a large app catalog creates previews."""

import contextlib
import json
import os
import shutil
import socket
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from agentlib.control import Deadline
from agentlib.daily_checks import a11y
from headless_process import owned_process
from shell_headless import run_shell_session
from wayvnc_client import VncClient

EDITOR = "Search apps, windows, files, folders, widgets, controls, and tools"


@contextlib.contextmanager
def services(directory, _evidence, env, _deadline):
    data = directory / "data"
    applications = data / "applications"
    applications.mkdir(parents=True)
    for index in range(40):
        command = "foot --app-id=vnc-search-launched" if index == 12 else "true"
        (applications / f"vnc-{index}.desktop").write_text(
            f"[Desktop Entry]\nType=Application\nName=VNC App {index:02}\n"
            f"Exec={command}\n"
        )
    desktop = directory / "Desktop"
    desktop.mkdir()
    (Path(env["XDG_CONFIG_HOME"]) / "user-dirs.dirs").write_text(
        f'XDG_DESKTOP_DIR="{desktop}"\n'
    )
    env.update(XDG_DATA_DIRS=str(data), HEARTHSPACE_DEV="0")
    yield env.copy()


def press(client, symbol):
    client.key(symbol, True)
    client.key(symbol, False)


def open_search(client):
    client.key(0xFFEB, True)  # Super / macOS Command.
    press(client, ord("k"))
    client.key(0xFFEB, False)


def save_frame(smoke, client, name):
    pixels = client.frame()
    (smoke.artifacts / f"{name}.bgrx").write_bytes(pixels)
    (smoke.artifacts / f"{name}.json").write_text(
        json.dumps({"width": client.width, "height": client.height, "format": "BGRX"})
    )


@unittest.skipUnless(os.environ.get("HEARTHSPACE_E2E") == "1", "set HEARTHSPACE_E2E=1")
class CanvasSearchVncHeadlessTests(unittest.TestCase):
    def test_editor_remote_typing_and_launch_with_a_cold_app_catalog(self):
        self.assertIsNotNone(shutil.which("wayvnc"), "install wayvnc for E2E tests")
        self.assertIsNotNone(shutil.which("foot"), "install foot for E2E tests")

        def workflow(smoke):
            # shell_ready precedes initial native renderer creation. Start the
            # interaction after every starter widget has its initial buffer;
            # the first one can map while the shared renderer still initializes.
            smoke.until(
                "all starter widgets mapped",
                lambda: (
                    (
                        widgets := [
                            widget
                            for output in smoke.control.query("layout-status")[
                                "outputs"
                            ]
                            for widget in output["widgets"]
                        ]
                    )
                    and all(widget.get("mapped") for widget in widgets)
                ),
            )
            with socket.socket() as listener:
                listener.bind(("127.0.0.1", 0))
                port = listener.getsockname()[1]
            with (
                (smoke.directory / "wayvnc.log").open("w") as log,
                owned_process(
                    [
                        "wayvnc",
                        "--config",
                        "/dev/null",
                        "--render-cursor",
                        "--disable-resizing",
                        "127.0.0.1",
                        str(port),
                    ],
                    env=smoke.service_fixture,
                    stdout=log,
                    stderr=log,
                ) as server,
            ):

                def connect():
                    self.assertIsNone(server.poll(), "WayVNC exited")
                    try:
                        return VncClient(port)
                    except ConnectionRefusedError:
                        return None

                with smoke.until("WayVNC connection", connect) as client:
                    client.frame()
                    start = time.monotonic()
                    open_search(client)
                    # Match the compositor's five-second first-buffer input
                    # reservation. Continuous RFB readback reproduces the stall.
                    deadline = Deadline(5)
                    while True:
                        deadline.remaining()
                        client.frame()
                        state = smoke.control.query("canvas-search-status")
                        deadline.remaining()
                        if state["active"] and state["field_ready"]:
                            break
                    smoke.record(
                        "editor-first-buffer", seconds=time.monotonic() - start
                    )
                    self.assertEqual(
                        sum(r["kind"] == "app" for r in state["results"]), 40
                    )
                    smoke.until(
                        "accessible focused search editor",
                        lambda: a11y(
                            smoke,
                            "find",
                            f"//*[@name='{EDITOR}' and @focused='true']",
                            capture=False,
                        )["elements"],
                    )
                    save_frame(smoke, client, "search-open")
                    client.type("VNC App 12")
                    smoke.until(
                        "remote query and matching preview",
                        lambda: (
                            (s := smoke.control.query("canvas-search-status"))["query"]
                            == "VNC App 12"
                            and len(s["results"]) == 1
                            and s["results"][0]["mapped"]
                        ),
                    )
                    save_frame(smoke, client, "search-filtered")
                    press(client, 0xFF1B)  # Escape.
                    smoke.until(
                        "search closed",
                        lambda: (
                            not smoke.control.query("canvas-search-status")["active"]
                        ),
                    )
                    open_search(client)
                    # Type before the replacement editor maps: these keys must
                    # belong to this session and survive first-buffer startup.
                    client.type("VNC App 12")
                    smoke.until(
                        "early remote query",
                        lambda: (
                            smoke.control.query("canvas-search-status")["query"]
                            == "VNC App 12"
                        ),
                    )
                    press(client, 0xFF0D)  # Enter.
                    smoke.until(
                        "search-launched focused terminal",
                        lambda: any(
                            w.get("app_id") == "vnc-search-launched"
                            and w.get("mapped")
                            and w.get("focused")
                            for w in smoke.control.status()["windows"]
                        ),
                    )
                    self.assertFalse(
                        smoke.control.query("canvas-search-status")["active"]
                    )
                    save_frame(smoke, client, "search-launched")
            smoke.control.request("quit")

        with tempfile.TemporaryDirectory(prefix="hs-search-vnc-") as temporary:
            directory = Path(temporary)
            root = os.environ.get("HEARTHSPACE_SHELL_EVIDENCE")
            evidence = Path(root) / "canvas-search-vnc" if root else directory
            evidence.mkdir(parents=True, exist_ok=True)
            run_shell_session(
                self,
                directory,
                evidence,
                workflow,
                "HEARTHSPACE_SEARCH_VNC",
                size=(1600, 1000),
                scale=1,
                services=services,
                timeout=90,
                remote_desktop=True,
            )
