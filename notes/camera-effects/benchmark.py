"""Run from the fixture directory. No camera or desktop access required."""

import csv
import sys
from time import perf_counter_ns, process_time_ns

import cv2 as cv
import numpy as np
from ai_edge_litert.interpreter import Interpreter


def segmenter(name):
    model = Interpreter(model_path=name + ".tflite", num_threads=1)
    model.allocate_tensors()
    source = model.get_input_details()[0]
    output = model.get_output_details()[0]["index"]
    _, h, w, _ = source["shape"]

    def segment(frame):
        small = cv.resize(frame, (w, h))
        rgb = cv.cvtColor(small, cv.COLOR_BGR2RGB)
        model.set_tensor(source["index"], rgb[None].astype(np.float32) / 255)
        model.invoke()
        return model.get_tensor(output)[0, :, :, 0]

    return segment


def render(yuv, size, segment, effect, green):
    frame = cv.cvtColor(yuv, cv.COLOR_YUV2BGR_I420)
    if effect == "off":
        return cv.cvtColor(frame, cv.COLOR_BGR2YUV_I420), None
    mask = segment(frame)
    alpha = cv.resize(mask, size)
    if effect == "blur":
        background = cv.GaussianBlur(frame, (33, 33), 0)
    elif effect == "quarter":
        small = cv.resize(
            frame, tuple(n // 4 for n in size), interpolation=cv.INTER_AREA
        )
        background = cv.resize(cv.GaussianBlur(small, (9, 9), 0), size)
    else:
        background = green
    result = cv.blendLinear(frame, background, alpha, 1 - alpha)
    return cv.cvtColor(result, cv.COLOR_BGR2YUV_I420), mask


def measure(frames, size, segment, effect):
    green = np.full((*size[::-1], 3), (0, 255, 0), np.uint8)
    times, cpu, masks = [], [], []
    for index, frame in enumerate(frames):
        start_cpu = process_time_ns()
        start = perf_counter_ns()
        result, mask = render(frame, size, segment, effect, green)
        elapsed = perf_counter_ns() - start
        used = process_time_ns() - start_cpu
        assert result.shape == frame.shape
        if index >= 10:
            times.append(elapsed / 1e6)
            cpu.append(used / 1e6)
            if mask is not None:
                masks.append(mask)
    if masks:
        assert np.isfinite(masks).all() and np.min(masks) < 0.1 and np.max(masks) > 0.9
    return [
        *np.percentile(times, [50, 95]),
        np.mean(cpu),
        sum(t > 1000 / 30 for t in times),
    ]


def main():
    cv.setNumThreads(1)
    clip = cv.VideoCapture("foreman.y4m")
    frames = []
    for _ in range(110):
        ok, frame = clip.read()
        if not ok:
            raise ValueError("Expected 110 frames from foreman.y4m")
        frames.append(frame[45:243])
    clip.release()
    models = [segmenter("selfie_segmenter_landscape"), segmenter("selfie_segmenter")]
    cases = [
        ("off", None, "off"),
        ("landscape", models[0], "green"),
        ("square", models[1], "green"),
        ("landscape", models[0], "blur"),
        ("landscape", models[0], "quarter"),
    ]
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(
        [
            "height",
            "run",
            "model",
            "effect",
            "median_ms",
            "p95_ms",
            "mean_cpu_ms",
            "over_budget",
        ]
    )
    for height in [720, 1080]:
        size = (height * 16 // 9, height)
        inputs = [
            cv.cvtColor(cv.resize(f, size), cv.COLOR_BGR2YUV_I420) for f in frames
        ]
        for run in range(3):
            for name, model, effect in cases[run:] + cases[:run]:
                stats = measure(inputs, size, model, effect)
                writer.writerow(
                    [
                        height,
                        run + 1,
                        name,
                        effect,
                        *(round(float(v), 3) for v in stats),
                    ]
                )
                sys.stdout.flush()


if __name__ == "__main__":
    main()
