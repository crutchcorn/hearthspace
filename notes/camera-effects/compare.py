"""Export the same model outputs as a silent 2x2 comparison, outside timing."""

import sys

import cv2 as cv
import numpy as np
from benchmark import render, segmenter
from vulkan import Matte


def main():
    cv.setNumThreads(1)
    clip = cv.VideoCapture("foreman.y4m")
    models = [
        ("Original", None),
        ("MediaPipe CPU", segmenter("selfie_segmenter_landscape")),
        ("MODNet Vulkan", Matte("modnet", True)),
        ("RVM Vulkan", Matte("fixed", True)),
    ]
    green = np.full((720, 1280, 3), (0, 255, 0), np.uint8)
    for i in range(110):
        ok, frame = clip.read()
        if not ok:
            raise ValueError("Missing frame")
        size = (1280, 720)
        yuv = cv.cvtColor(cv.resize(frame[45:243], size), cv.COLOR_BGR2YUV_I420)
        tiles = []
        for label, model in models:
            result, _ = render(yuv, size, model, "green" if model else "off", green)
            tile = cv.cvtColor(result, cv.COLOR_YUV2BGR_I420)
            if not model and i in (10, 55, 109):
                cv.imwrite(f"{i}-off.png", tile)
            cv.rectangle(tile, (0, 660), (360, 720), (24, 24, 24), -1)
            cv.putText(
                tile,
                label,
                (14, 702),
                cv.FONT_HERSHEY_SIMPLEX,
                1.2,
                (255, 255, 255),
                2,
                cv.LINE_AA,
            )
            tiles.append(tile)
        sys.stdout.buffer.write(
            np.vstack([np.hstack(tiles[:2]), np.hstack(tiles[2:])]).tobytes()
        )
    clip.release()


if __name__ == "__main__":
    main()
