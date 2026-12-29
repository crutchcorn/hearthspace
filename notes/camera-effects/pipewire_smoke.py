"""Send recorded RVM video through a private PipeWire graph to a second process."""

import os
import subprocess as sp
import sys
import time
from contextlib import ExitStack
from pathlib import Path
from tempfile import TemporaryDirectory

import cv2 as cv
import numpy as np

CAPS = "video/x-raw,format=I420,width=1280,height=720,framerate=30/1"


def stop(child):
    if child.poll() is None:
        child.terminate()
        try:
            child.wait(timeout=3)
        except sp.TimeoutExpired:
            child.kill()
            child.wait()


def wait_for(test, processes):
    deadline = time.monotonic() + 12
    while not test():
        if time.monotonic() > deadline or any(p.poll() is not None for p in processes):
            raise RuntimeError("Private camera graph failed to start")
        time.sleep(0.05)


def check_video(path):
    frames = np.fromfile(path, np.uint8).reshape(15, 1080, 1280)
    if len({frame.tobytes() for frame in frames}) < 10:
        raise ValueError("Expected changing frames")
    for frame in frames:
        b, g, r = cv.split(cv.cvtColor(frame, cv.COLOR_YUV2BGR_I420))
        green = (g > 240) & (b < 20) & (r < 20)
        if not 0.1 < green.mean() < 0.95:
            raise ValueError("Expected foreground and green background")
    print("Received 15 processed 720p frames")


def main():
    with TemporaryDirectory() as runtime, ExitStack() as stack:
        env = dict(
            os.environ,
            XDG_RUNTIME_DIR=runtime,
            PIPEWIRE_RUNTIME_DIR=runtime,
            PIPEWIRE_REMOTE="pipewire-0",
        )
        processes = []

        def start(command, **kwargs):
            child = sp.Popen(command, env=env, **kwargs)
            stack.callback(stop, child)
            processes.append(child)
            return child

        def ports(flag):
            return sp.check_output(["pw-link", flag], env=env, text=True, timeout=3)

        start(["pipewire"])
        wait_for((Path(runtime) / "pipewire-0").is_socket, processes)
        output = Path(runtime) / "received.yuv"
        reader = start(
            [
                "gst-launch-1.0",
                "-q",
                "pipewiresrc",
                "num-buffers=15",
                "stream-properties=props,node.name=HearthReader",
                "!",
                CAPS,
                "!",
                "filesink",
                f"location={output}",
            ]
        )
        video = start(
            [
                "ffmpeg",
                "-loglevel",
                "error",
                "-i",
                "foreman.y4m",
                "-vf",
                "crop=352:198,scale=1280:720",
                "-frames:v",
                "90",
                "-pix_fmt",
                "yuv420p",
                "-f",
                "rawvideo",
                "-",
            ],
            stdout=sp.PIPE,
        )
        worker = start(
            [sys.executable, str(Path(__file__).with_name("rvm_stream.py"))],
            stdin=video.stdout,
            stdout=sp.PIPE,
        )
        video.stdout.close()
        writer = start(
            [
                "gst-launch-1.0",
                "-q",
                "fdsrc",
                "fd=0",
                "!",
                # Keep video pool allocation queries away from the unframed byte source.
                "identity",
                "drop-allocation=true",
                "!",
                "rawvideoparse",
                "width=1280",
                "height=720",
                "format=i420",
                "framerate=30/1",
                "!",
                CAPS,
                "!",
                "pipewiresink",
                "mode=provide",
                "stream-properties=props,node.name=HearthCamera,media.class=Video/Source",
            ],
            stdin=worker.stdout,
        )
        worker.stdout.close()
        wait_for(
            lambda: "HearthReader:" in ports("-i") and "HearthCamera:" in ports("-o"),
            processes,
        )
        sp.run(
            ["pw-link", "HearthCamera", "HearthReader"], env=env, check=True, timeout=5
        )
        if reader.wait(timeout=15):
            raise RuntimeError("Reader failed")
        check_video(output)
        for child in (video, worker, writer):
            if child.wait(timeout=10):
                raise RuntimeError(f"Failed producer: {child.args[0]}")


if __name__ == "__main__":
    main()
