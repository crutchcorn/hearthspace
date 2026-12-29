"""Compare masks in motion on a common grid. Neither model is ground truth."""

import cv2 as cv
import numpy as np
from benchmark import segmenter


def main():
    cv.setNumThreads(1)
    models = [segmenter("selfie_segmenter_landscape"), segmenter("selfie_segmenter")]
    clip = cv.VideoCapture("foreman.y4m")
    masks = []
    for _ in range(110):
        ok, frame = clip.read()
        if not ok:
            raise ValueError("Missing video frame")
        image = cv.resize(frame[45:243], (1280, 720))
        yuv = cv.cvtColor(image, cv.COLOR_BGR2YUV_I420)
        image = cv.cvtColor(yuv, cv.COLOR_YUV2BGR_I420)
        masks.append([cv.resize(model(image), (352, 198)) > 0.5 for model in models])
    clip.release()
    data = np.array(masks[10:])
    for name, series in zip(("landscape", "square"), data.transpose(1, 0, 2, 3)):
        changes = np.mean(series[1:] != series[:-1], axis=(1, 2))
        print(name, "foreground fraction", series.mean(), "mean change", changes.mean())
    print("mean disagreement", np.mean(data[:, 0] != data[:, 1]))


if __name__ == "__main__":
    main()
