"""Opt-in camera test on an isolated graph. Discard webcam pixels in memory."""

import argparse
import json
import os
import socket
import subprocess
import tempfile
import time
from contextlib import ExitStack
from pathlib import Path


def request(directory, mode):
    with socket.socket(socket.AF_UNIX) as client:
        client.settimeout(8)
        client.connect(str(directory / "camera.sock"))
        client.sendall(json.dumps({"mode": mode}).encode() + b"\n")
        with client.makefile("rb") as reader:
            reply = json.loads(reader.readline(1024))
    if reply["error"] or (mode != "status" and reply["mode"] != mode):
        raise RuntimeError(reply)
    return reply["message"]


def wait_until(condition):
    deadline = time.monotonic() + 8
    while not condition():
        if time.monotonic() > deadline:
            raise TimeoutError("Camera graph did not reach expected state")
        time.sleep(0.05)


def stop(child):
    if child.poll() is None:
        child.terminate()
        try:
            child.wait(timeout=3)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()


def owns(worker, device):
    for fd in Path(f"/proc/{worker.pid}/fd").glob("*"):
        try:
            if fd.samefile(device):
                return True
        except FileNotFoundError:
            continue
    return False


def exercise(runtime, root, stack):
    device = Path((root / "device").read_text().strip())
    env = dict(
        os.environ,
        HEARTHSPACE_SESSION_DIR=str(runtime),
        PIPEWIRE_RUNTIME_DIR=str(runtime),
        PIPEWIRE_REMOTE="pipewire-0",
    )

    def start(*args):
        child = subprocess.Popen(args, env=env)
        stack.callback(stop, child)
        return child

    def ports(flag):
        return subprocess.check_output(["pw-link", flag], env=env, text=True, timeout=3)

    start("pipewire")
    wait_until((runtime / "pipewire-0").is_socket)
    worker = start(root / "env/bin/python", "-E", "-s", root / "service.py")
    wait_until((runtime / "camera.sock").is_socket)
    request(runtime, "green")
    wait_until(lambda: "hearthspace.camera:" in ports("-o"))
    if owns(worker, device):
        raise RuntimeError("Unexpected idle camera capture")
    for effect in ["blur", "green"]:
        reader = start(
            "gst-launch-1.0",
            "-q",
            "pipewiresrc",
            "num-buffers=60",
            "stream-properties=props,node.name=HearthReader",
            "!",
            "video/x-raw,format=I420,width=1280,height=720,framerate=30/1",
            "!",
            "fakesink",
        )
        wait_until(lambda: "HearthReader:" in ports("-i"))
        subprocess.run(
            ["pw-link", "hearthspace.camera", "HearthReader"],
            env=env,
            check=True,
            timeout=4,
        )
        wait_until(lambda: request(runtime, "status") == "Streaming")
        if not owns(worker, device):
            raise RuntimeError("No physical camera open")
        request(runtime, effect)
        if reader.wait(timeout=10):
            raise RuntimeError("Camera reader failed")
        wait_until(lambda: not owns(worker, device))
        print(f"Reader finished with {effect}, physical camera released")
    request(runtime, "off")
    wait_until(lambda: "hearthspace.camera:" not in ports("-o"))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--use-webcam", action="store_true", required=True)
    parser.parse_args()
    data = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share")
    with tempfile.TemporaryDirectory() as directory, ExitStack() as stack:
        exercise(Path(directory), data / "hearthspace/camera", stack)
