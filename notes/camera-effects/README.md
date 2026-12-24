# Camera effects investigation

## Selected prototype

Use **RVM MobileNetV3 through ncnn Vulkan**. The [GPU comparison](vulkan.md)
covers timing and provenance. The [streaming test](vulkan.md#streaming-prototype)
uses recorded frames and a private PipeWire graph. See the [camera guide](../../docs/CAMERA.md) for
live capture and Settings. Remaining work includes portal and direct V4L2 compatibility.

The goal is to select **Hearthspace Camera** once in a call and switch between
the original feed, solid green, an image and blur while the call continues.
Keep physical cameras selectable. Apps that remember a physical device can
bypass effects. No privacy mode or device restrictions are planned.

## First experiment

Compare a pass-through baseline with both MediaPipe selfie segmenters on the
same recorded frames at 720p and 1080p. Measure warm median and p95 processing
time, process CPU time and frames over the 33.3 ms budget at 30 fps.
Include color conversion, mask scaling and composition. Compare full-size
blur against downsampling first. Check for degenerate masks and compare
moving edges before committing to a model. Keep capture and delivery separate
so the experiment can run without opening a camera.

## Integration sequence

1. Prototype a per-user worker outside the compositor. Publish a stable
   PipeWire video source and explicitly bind capture to a physical camera.
   Exclude our own outputs and distinguish color from IR. Keep a single
   latest frame, share processing across consumers and release capture after
   the last consumer or preview disconnects.
2. Verify discovery through the camera portal and native PipeWire clients.
   Offer default selection through WirePlumber. Test an optional V4L2
   loopback bridge for direct-device clients, including how to detect demand
   without holding capture open. Avoid duplicate entries in PipeWire.
3. Add settings for input, preview, effect and background image. Put live
   controls and a camera activity indicator in the shell. Send preferences
   and status over existing settings and IPC boundaries. Keep frames off
   control IPC. Apply changes between frames without changing stream format.
4. Test two simultaneous consumers, switching effects mid-call, device
   removal, suspend, worker failure and logout. Verify idle camera release,
   bounded latency, A/V sync, CPU and battery cost in a sustained call.
   Check browser, sandboxed and direct V4L2 clients individually. Record
   which require manual selection. Review model licensing before distribution.

See [architecture](../../docs/ARCHITECTURE.md) for ownership and
[screen sharing](../../docs/SCREEN_SHARING.md) for the separate screencast path.

## CPU benchmark results

The initial CPU candidate used the landscape model and quarter-size blur.
The CPU baseline leaves room for transport at 30 fps on the [test host](../../docs/TESTED_ENVIRONMENTS.md#fedora-45-on-asus-rog-flow-z13-2026-12-23).
The later Vulkan experiment supersedes this initial model choice.
These are processing times on one machine. They exclude camera capture,
decode, PipeWire, app buffering and display latency.

Each cell shows the median of three run medians followed by the range of
per-run p95 times, in milliseconds. [Raw results](results.csv) include
mean process CPU time and the number of frames over budget.

| Processing | 1280 × 720 | 1920 × 1080 |
| --- | --- | --- |
| I420 conversion round trip | 0.49 / 0.51–0.55 | 1.05 / 1.16–1.21 |
| Landscape, green | 4.23 / 4.54–5.71 | 8.05 / 8.53–10.93 |
| Square, green | 5.34 / 5.72–6.89 | 9.05 / 9.60–9.97 |
| Landscape, full blur | 10.94 / 11.53–12.04 | 21.60 / 22.18–22.35 |
| Landscape, quarter blur | 5.42 / 5.78–5.93 | 10.84 / 11.27–11.62 |

No measured frame exceeded 33.3 ms. At 1080p and 30 fps, green replacement
with the landscape model would consume about 25% of one CPU core, based on
8.06–8.48 ms CPU per frame. The worst p95 for that model exceeded the square
model's worst p95 at 1080p. Repeat on sustained workloads before choosing
a runtime. Blur used a 33×33 Gaussian kernel at full size or 9×9 at a
quarter of each dimension followed by bilinear upscaling. These approximate
a similar radius but may differ visibly around hair and hands.

### What the masks tell us

On the 720p sequence, thresholding at 0.5 on a shared 352×198 grid gave
27.9% foreground for landscape and 40.6% for square. Between adjacent
frames 2.1% and 9.0% of pixels respectively changed class on average.
The models disagreed on 13.9% of pixels. Motion counts include real movement.
A stable mask can still miss a shoulder. The source is low resolution and
the square input stretches the crop. Before shipping, compare against
labeled HD webcam footage with backlighting, hair, hand motion and empty
rooms. Include aspect-preserving preprocessing and score boundary errors.

### Reproduce

Use a scratch directory outside the checkout and Python 3.12. The scripts
only read local fixtures. The [MediaPipe models](https://developers.google.com/edge/mediapipe/solutions/vision/image_segmenter)
and [Xiph Foreman clip](https://media.xiph.org/video/derf/) stay out of Git.
Run from the repository root in Bash.

```bash
set -e
scripts="$PWD/notes/camera-effects"
work=$(mktemp -d)
cd "$work"
python3.12 -m venv env
env/bin/python -m pip install ai-edge-litert==2.0.3 numpy==2.2.6 opencv-python-headless==4.12.0.88
curl -fsSLo foreman.y4m https://media.xiph.org/video/derf/y4m/foreman_cif.y4m
for name in selfie_segmenter selfie_segmenter_landscape; do
  curl -fsSLO "https://storage.googleapis.com/mediapipe-models/image_segmenter/$name/float16/1/$name.tflite"
done
sha256sum -c "$scripts/fixtures.sha256"
env/bin/python "$scripts/benchmark.py" > results.csv
env/bin/python "$scripts/motion.py"
```

The benchmark runs single-threaded OpenCV and LiteRT XNNPACK on CPU,
unpaced, with the host's powersave governor. It center-crops 352×288 to
352×198 and precomputes resized I420 inputs. Each case warms up for ten
frames, then times the same next 100 frames. The starting case rotates
each run. Timing covers conversion to BGR, optional RGB preprocessing and
inference, bilinear mask resizing, optional blur, soft blending and I420
output. The baseline only converts formats. A real off path could forward
compatible buffers directly.

## Higher quality masks on Vulkan

See [GPU comparison](vulkan.md) for MODNet and recurrent video matting,
including CPU controls, actual hardware dispatch and a visual replay.
