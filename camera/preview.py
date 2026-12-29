"""Standalone local camera viewer. All blocking work stays outside GTK."""

import json
import os
import select
import socket
import subprocess
import threading
import time
from pathlib import Path

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk, GLib, Gtk

WIDTH, HEIGHT = 800, 450
FRAME = WIDTH * HEIGHT * 3


def status(path):
    try:
        with socket.socket(socket.AF_UNIX) as client:
            client.settimeout(1)
            client.connect(str(path))
            client.sendall(b'{"mode":"status"}\n')
            with client.makefile("rb") as reader:
                return json.loads(reader.readline(1024))["mode"]
    except (OSError, ValueError, KeyError):
        return "unavailable"


def open_reader():
    return subprocess.Popen(
        [
            "gst-launch-1.0",
            "-q",
            "pipewiresrc",
            "target-object=hearthspace.camera",
            "!",
            "videoconvert",
            "!",
            "videoscale",
            "!",
            f"video/x-raw,format=RGB,width={WIDTH},height={HEIGHT}",
            "!",
            "fdsink",
            "fd=1",
            "sync=false",
        ],
        stdout=subprocess.PIPE,
        bufsize=0,
    )


def read_frames(path, stop, publish):
    while not stop.is_set():
        mode = status(path)
        if mode in ("off", "unavailable"):
            publish(
                "Camera off. Choose an effect in Settings to resume."
                if mode == "off"
                else "Waiting for Hearthspace Camera…"
            )
            stop.wait(0.2)
            continue
        publish("Connecting to camera…")
        reader = open_reader()
        try:
            frame = bytearray()
            checked = last_frame = time.monotonic()
            while not stop.is_set():
                now = time.monotonic()
                if now - checked >= 0.25:
                    if status(path) in ("off", "unavailable") or now - last_frame > 3:
                        break
                    checked = now
                if not select.select([reader.stdout], [], [], 0.1)[0]:
                    continue
                chunk = reader.stdout.read(FRAME - len(frame))
                if not chunk:
                    break
                frame.extend(chunk)
                if len(frame) == FRAME:
                    publish(bytes(frame))
                    last_frame = time.monotonic()
                    frame.clear()
        finally:
            publish("Waiting for camera…")
            reader.terminate()
            try:
                reader.wait(timeout=0.5)
            except subprocess.TimeoutExpired:
                reader.kill()
                reader.wait()
            reader.stdout.close()
        stop.wait(0.1)


class Preview:
    def __init__(self, application, path):
        self.window = Gtk.ApplicationWindow(
            application=application, title="Hearthspace Camera Preview"
        )
        self.window.set_default_size(WIDTH, HEIGHT)
        self.picture = Gtk.Picture()
        self.label = Gtk.Label()
        self.stack = Gtk.Stack()
        self.stack.add_child(self.picture)
        self.stack.add_child(self.label)
        self.window.set_child(self.stack)
        self.stopped = threading.Event()
        self.latest = None
        self.thread = threading.Thread(
            target=read_frames, args=(path, self.stopped, self.publish)
        )
        self.thread.start()
        self.window.connect("close-request", self.close)
        GLib.timeout_add(25, self.refresh)
        self.window.present()

    def publish(self, value):
        self.latest = value

    def refresh(self):
        if self.stopped.is_set():
            return False
        value = self.latest
        if value is not None and value is not getattr(self, "displayed", None):
            self.displayed = value
            if isinstance(value, str):
                self.picture.set_paintable(None)
                self.label.set_label(value)
                self.stack.set_visible_child(self.label)
            else:
                texture = Gdk.MemoryTexture.new(
                    WIDTH,
                    HEIGHT,
                    Gdk.MemoryFormat.R8G8B8,
                    GLib.Bytes.new(value),
                    WIDTH * 3,
                )
                self.picture.set_paintable(texture)
                self.stack.set_visible_child(self.picture)
        return True

    def close(self, _window):
        self.stopped.set()
        return False


if __name__ == "__main__":
    app = Gtk.Application()
    path = Path(os.environ["HEARTHSPACE_SESSION_DIR"]) / "camera.sock"
    app.connect("activate", lambda app: Preview(app, path))
    raise SystemExit(app.run([]))
