"""Compare masks returned to host memory, including recurrent state transfers."""

import csv
import sys
from pathlib import Path
from time import perf_counter_ns, process_time_ns

import cv2 as cv
import ncnn
import numpy as np
import onnxruntime as ort
from benchmark import render, segmenter


class Matte:
    def __init__(self, name, gpu):
        self.rvm = name == "fixed"
        self.net = ncnn.Net()
        self.net.opt.num_threads = 2
        if gpu:
            self.net.opt.use_vulkan_compute = True
            self.net.set_vulkan_device(0)
        if self.net.load_param(name + ".ncnn.param") or self.net.load_model(
            name + ".ncnn.bin"
        ):
            raise RuntimeError(name)
        if gpu and not self.net.opt.use_vulkan_compute:
            raise RuntimeError("Vulkan unavailable")
        self.reset()

    def reset(self):
        self.state = []
        if self.rvm:
            self.state = [
                np.zeros((c, 288 >> i, 512 >> i), np.float32)
                for i, c in enumerate((16, 20, 40, 64), 1)
            ]

    def inputs(self, frame):
        rgb = cv.cvtColor(cv.resize(frame, (512, 288)), cv.COLOR_BGR2RGB)
        x = np.ascontiguousarray(rgb.transpose(2, 0, 1), dtype=np.float32) / 255
        return [x, *self.state] if self.rvm else [x * 2 - 1]

    def __call__(self, frame):
        ex = self.net.create_extractor()
        for i, v in enumerate(self.inputs(frame)):
            if ex.input(f"in{i}", ncnn.Mat(v).clone()):
                raise RuntimeError("Input failed")
        outputs = []
        for i in range(1, 6) if self.rvm else [0]:
            status, value = ex.extract(f"out{i}")
            if status:
                raise RuntimeError("Extraction failed")
            outputs.append(np.array(value))
        self.state = outputs[1:]
        return outputs[0][0]


def verify(name, model, frames):
    options = ort.SessionOptions()
    options.intra_op_num_threads = 2
    session = ort.InferenceSession(("rvm" if model.rvm else name) + ".onnx", options)
    state = model.state
    for frame in frames[:4]:
        args = {"src" if model.rvm else "input": model.inputs(frame)[0][None]}
        if model.rvm:
            args["downsample_ratio"] = np.ones(1, np.float32)
            args.update({f"r{i}i": v[None] for i, v in enumerate(state, 1)})
        refs = session.run(None, args)
        if model.rvm:
            state = [v[0] for v in refs[2:]]
        error = np.abs(refs[int(model.rvm)][0, 0] - model(frame)).mean()
        print(name, "alpha MAE", error, file=sys.stderr)
        if not error < 0.01:
            raise ValueError("Conversion mismatch")
    model.reset()


def sample(frames, size, model, label, run, writer):
    if isinstance(model, Matte):
        model.reset()
    green = np.full((*size[::-1], 3), (0, 255, 0), np.uint8)
    times = []
    cpu = []
    for i, yuv in enumerate(frames):
        start_cpu = process_time_ns()
        start = perf_counter_ns()
        result, mask = render(yuv, size, model, "green", green)
        elapsed = (perf_counter_ns() - start) / 1e6
        used = (process_time_ns() - start_cpu) / 1e6
        if i >= 10:
            times.append(elapsed)
            cpu.append(used)
        if not np.isfinite(mask).all():
            raise ValueError("Invalid mask")
        if (
            run == 0
            and size[1] == 720
            and i in (10, 55, 109)
            and not cv.imwrite(
                f"{label}-{i}.png", cv.cvtColor(result, cv.COLOR_YUV2BGR_I420)
            )
        ):
            raise OSError("Cannot save sample")
    stats = [*np.percentile(times, [50, 95]), np.mean(cpu)]
    writer.writerow(
        [
            size[1],
            label,
            run + 1,
            *np.round(stats, 3),
            sum(t > 1000 / 30 for t in times),
        ]
    )
    sys.stdout.flush()


def main():
    cv.setNumThreads(1)
    device = ncnn.get_gpu_info(0).device_name()
    print(device, file=sys.stderr)
    if "llvmpipe" in str(device).lower():
        raise RuntimeError("Software renderer")
    clip = cv.VideoCapture("foreman.y4m")
    frames = []
    for _ in range(110):
        ok, f = clip.read()
        if not ok:
            raise ValueError("Missing frame")
        frames.append(f[45:243])
    clip.release()
    cases = [("baseline", segmenter("selfie_segmenter_landscape"))]
    for name, label in [("modnet", "modnet"), ("fixed", "rvm")]:
        for gpu in [True, False]:
            model = Matte(name, gpu)
            verify(name, model, frames)
            cases.append((label + ("-gpu" if gpu else "-cpu"), model))
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(
        ["height", "model", "run", "median_ms", "p95_ms", "cpu_ms", "over_budget"]
    )
    for h in [720, 1080]:
        size = (h * 16 // 9, h)
        inputs = [
            cv.cvtColor(cv.resize(f, size), cv.COLOR_BGR2YUV_I420) for f in frames
        ]
        for run in range(3):
            for label, model in cases[run:] + cases[:run]:
                if h == 1080 and label.endswith("-cpu"):
                    continue
                sample(inputs, size, model, label, run, writer)
                if run == 0:
                    for path in Path("/proc/self/fdinfo").glob("*"):
                        try:
                            for line in path.read_text().splitlines():
                                if "drm-engine" in line:
                                    print(label, line, file=sys.stderr)
                        except FileNotFoundError:
                            pass


if __name__ == "__main__":
    main()
