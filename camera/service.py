"""One private session controller and one demand-driven PipeWire source."""

import ctypes
import json
import os
import select
import signal
import socket
import sys
import time
from pathlib import Path

import cv2 as cv
from effects import ROOT, SIZE, Effects


def bridge():
    lib = ctypes.CDLL(str(ROOT / "source.so"))
    lib.camera_close.restype = None
    lib.camera_submit.argtypes = [ctypes.c_int, ctypes.c_void_p, ctypes.c_size_t]
    return lib


def capture(device):
    camera = cv.VideoCapture(str(device), cv.CAP_V4L2)
    if not camera.isOpened():
        raise RuntimeError("Camera unavailable")
    camera.set(cv.CAP_PROP_FOURCC, cv.VideoWriter_fourcc(*"MJPG"))
    camera.set(cv.CAP_PROP_FRAME_WIDTH, SIZE[0])
    camera.set(cv.CAP_PROP_FRAME_HEIGHT, SIZE[1])
    camera.set(cv.CAP_PROP_FPS, 30)
    camera.set(cv.CAP_PROP_BUFFERSIZE, 2)
    # V4L2 starts streaming on the first grab. waitAny only polls active streams.
    if not camera.grab():
        camera.release()
        raise RuntimeError("Camera failed to start")
    return camera


class Service:
    def __init__(self, source, device, effects):
        self.source = source
        self.device = device
        self.effects = effects
        self.camera = None
        self.image = None
        self.owner = 0
        self.mode = "off"
        self.message = "Off"
        self.retry = 0

    def release(self):
        if self.camera is not None:
            self.camera.release()
            self.camera = None
            self.effects.reset()
        self.owner = 0

    def close(self):
        self.release()
        if self.mode != "off":
            self.source.camera_close()
        self.mode = "off"
        self.image = None
        self.message = "Off"

    def change(self, request):
        mode = request["mode"]
        if mode == "status":
            return
        if mode == "off":
            self.close()
            return
        if mode not in ("original", "green", "blur", "image"):
            raise ValueError("Unknown mode")
        image = None
        if mode == "image":
            path = Path(request["path"])
            if not path.is_absolute() or not path.is_file():
                raise ValueError("Missing image")
            image = cv.imread(str(path))
            if image is None:
                raise ValueError("Cannot decode image")
            image = cv.resize(image, SIZE)
        if mode != "original":
            self.effects.load()
        if self.mode == "off" and self.source.camera_open() != 0:
            raise RuntimeError("Cannot publish camera")
        if mode == "original":
            self.effects.reset()
        self.mode = mode
        self.image = image
        self.retry = 0
        self.message = "Streaming" if self.camera is not None else "Waiting for an app"

    def tick(self):
        if self.mode == "off":
            return
        demand = self.source.camera_demand()
        if demand < 0:
            self.close()
            self.message = "PipeWire disconnected. Select an effect to retry."
            return
        if demand != self.owner:
            self.release()
        if not demand:
            self.message = "Waiting for an app"
            self.retry = 0
            return
        if time.monotonic() < self.retry:
            return
        try:
            if self.camera is None:
                self.camera = capture(self.device)
                self.owner = demand
                self.deadline = time.monotonic() + 3
            ready, _ = cv.VideoCapture.waitAny([self.camera], 100_000_000)
            if not ready:
                if time.monotonic() > self.deadline:
                    raise RuntimeError("Camera timed out")
                return
            ok, frame = self.camera.retrieve()
            if not ok:
                raise RuntimeError("Camera disconnected")
            self.deadline = time.monotonic() + 3
            data = self.effects.apply(frame, self.mode, self.image)
            if self.source.camera_submit(demand, data.ctypes.data, data.nbytes) < 0:
                raise RuntimeError("PipeWire submission failed")
            self.message = "Streaming"
        except (cv.error, RuntimeError, OSError) as error:
            print(error, file=sys.stderr)
            self.release()
            self.message = "Video unavailable. Retrying…"
            self.retry = time.monotonic() + 2


def respond(client, service):
    client.settimeout(0.25)
    error = False
    try:
        with client.makefile("rb") as reader:
            line = reader.readline(8193)
        if not line.endswith(b"\n") or len(line) > 8192:
            return
        service.change(json.loads(line))
    except (KeyError, TypeError, ValueError, RuntimeError, OSError, cv.error):
        error = True
    response = {"mode": service.mode, "message": service.message, "error": error}
    client.sendall(json.dumps(response).encode() + b"\n")


def main():
    cv.setNumThreads(1)
    device = (ROOT / "device").read_text().strip()
    service = Service(bridge(), device, Effects())
    path = Path(os.environ["HEARTHSPACE_SESSION_DIR"]) / "camera.sock"
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
    with socket.socket(socket.AF_UNIX) as listener:
        listener.bind(str(path))
        try:
            path.chmod(0o600)
            listener.listen(4)
            while True:
                timeout = (
                    0
                    if service.camera is not None
                    else (0.1 if service.mode != "off" else None)
                )
                if select.select([listener], [], [], timeout)[0]:
                    client, _ = listener.accept()
                    with client:
                        try:
                            respond(client, service)
                        except OSError:
                            pass
                service.tick()
        finally:
            service.close()
            path.unlink(missing_ok=True)


if __name__ == "__main__":
    main()
