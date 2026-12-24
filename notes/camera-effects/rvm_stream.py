"""Process tightly packed 16:9 I420 on stdin and emit matching I420 on stdout."""

import argparse
import sys

import cv2 as cv
import ncnn
import numpy as np
from benchmark import render
from vulkan import Matte


def stream(source, sink, model, height, effect, image=None):
    size = (height * 16 // 9, height)
    width, height = size
    length = width * height * 3 // 2
    background = (
        cv.resize(image, size)
        if image is not None
        else np.full((height, width, 3), (0, 255, 0), np.uint8)
    )
    model.reset()
    try:
        while data := source.read(length):
            if len(data) != length:
                raise ValueError("Truncated I420 frame")
            yuv = np.frombuffer(data, np.uint8).reshape(height * 3 // 2, width)
            output, mask = render(yuv, size, model, effect, background)
            if not np.isfinite(mask).all():
                raise ValueError("Non-finite alpha")
            sink.write(output)
            sink.flush()
    finally:
        model.reset()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--height", type=int, choices=(720, 1080), default=720)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--blur", action="store_true")
    mode.add_argument("--background", metavar="IMAGE")
    args = parser.parse_args()
    image = None
    if args.background:
        image = cv.imread(args.background)
        if image is None:
            parser.error("Unable to decode background")
    cv.setNumThreads(1)
    if (
        not ncnn.get_gpu_count()
        or "llvmpipe" in str(ncnn.get_gpu_info(0).device_name()).lower()
    ):
        parser.error("Select a hardware Vulkan device")
    stream(
        sys.stdin.buffer,
        sys.stdout.buffer,
        Matte("fixed", True),
        args.height,
        "quarter" if args.blur else "green",
        image,
    )


if __name__ == "__main__":
    main()
