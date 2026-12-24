"""RVM MobileNetV3 at a fixed 512×288, with state scoped to one capture."""

from pathlib import Path

import cv2 as cv
import ncnn
import numpy as np

ROOT = Path(__file__).resolve().parent
SIZE = (1280, 720)


class Effects:
    def __init__(self):
        self.green = np.full((720, 1280, 3), (0, 255, 0), np.uint8)
        self.net = None
        self.reset()

    def reset(self):
        self.state = [
            np.zeros((channels, 288 >> i, 512 >> i), np.float32)
            for i, channels in enumerate((16, 20, 40, 64), 1)
        ]

    def load(self):
        if self.net is not None:
            return
        if (
            not ncnn.get_gpu_count()
            or "llvmpipe" in str(ncnn.get_gpu_info(0).device_name()).lower()
        ):
            raise RuntimeError("Hardware Vulkan device unavailable")
        net = ncnn.Net()
        net.opt.num_threads = 2
        net.opt.use_vulkan_compute = True
        net.set_vulkan_device(0)
        if (
            net.load_param(str(ROOT / "fixed.ncnn.param"))
            or net.load_model(str(ROOT / "fixed.ncnn.bin"))
            or not net.opt.use_vulkan_compute
        ):
            raise RuntimeError("RVM initialization failed")
        self.net = net

    def matte(self, frame):
        rgb = cv.cvtColor(cv.resize(frame, (512, 288)), cv.COLOR_BGR2RGB)
        image = np.ascontiguousarray(rgb.transpose(2, 0, 1), dtype=np.float32) / 255
        ex = self.net.create_extractor()
        for i, value in enumerate([image, *self.state]):
            if ex.input(f"in{i}", ncnn.Mat(value).clone()):
                raise RuntimeError("RVM input failed")
        outputs = []
        for i in range(1, 6):
            status, value = ex.extract(f"out{i}")
            if status:
                raise RuntimeError("RVM extraction failed")
            outputs.append(np.array(value))
        alpha = outputs[0][0]
        if not np.isfinite(alpha).all():
            raise RuntimeError("Invalid RVM mask")
        self.state = outputs[1:]
        return cv.resize(alpha, SIZE)

    def apply(self, frame, mode, image):
        if frame.shape[:2] != (720, 1280):
            frame = cv.resize(frame, SIZE)
        if mode != "original":
            alpha = self.matte(frame)
            if mode == "blur":
                small = cv.resize(frame, (320, 180), interpolation=cv.INTER_AREA)
                background = cv.resize(cv.GaussianBlur(small, (9, 9), 0), SIZE)
            elif mode == "image":
                background = image
            else:
                background = self.green
            frame = cv.blendLinear(frame, background, alpha, 1 - alpha)
        return cv.cvtColor(frame, cv.COLOR_BGR2YUV_I420)
