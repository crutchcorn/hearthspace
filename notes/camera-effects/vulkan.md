# Comparing portrait matting on Vulkan

Use the [CPU experiment](README.md#reproduce) to prepare the fixtures and
Python environment first. In that same scratch directory, install the
experiment-only packages. No models ship with Hearthspace.

```bash
env/bin/python -m pip install ncnn==1.0.20261020 onnx==1.24.0 onnxruntime==1.32.0
env/bin/python -m pip install --no-deps pnnx==20261020
curl -fLsS -o modnet.onnx https://huggingface.co/Xenova/modnet/resolve/main/onnx/model.onnx
curl -fLsS -o rvm.onnx https://github.com/PeterL1n/RobustVideoMatting/releases/download/v1.0.0/rvm_mobilenetv3_fp32.onnx
sha256sum -c "$scripts/models.sha256"
env/bin/python "$scripts/freeze.py"
converter=env/lib/python3.12/site-packages/pnnx/pnnx
"$converter" modnet.onnx 'inputshape=[1,3,288,512]' fp16=0
"$converter" fixed.onnx 'inputshape=[1,3,288,512],[1,16,144,256],[1,20,72,128],[1,40,36,64],[1,64,18,32]' fp16=0
env/bin/python "$scripts/vulkan.py" > gpu.csv 2> gpu.log
set -o pipefail
env/bin/python "$scripts/compare.py" | ffmpeg -loglevel error -f rawvideo -pix_fmt bgr24 -s 2560x1440 -r 30000/1001 -i - -c:v libx264 -crf 16 -pix_fmt yuv420p comparison.mp4
```

Choose the intended hardware Vulkan driver with VK_DRIVER_FILES if necessary.
Check device zero in the log. The [test machine](../../docs/TESTED_ENVIRONMENTS.md#fedora-45-on-asus-rog-flow-z13-2026-12-23)
used RADV. Its per-process Linux DRM compute counter increased by 737 ms
during the first MODNet Vulkan pass and 585 ms during RVM. Neither CPU
control advanced it. Other drivers can expose different counters.

## Method

Both networks see 512×288 RGB. MODNet takes values in [-1,1]. RVM MobileNetV3
takes [0,1] and a fixed downsample ratio of one. Start with zero recurrent
state, then feed all four outputs back in order for each subsequent frame.
The four-frame conversion check compares against original ONNX Runtime CPU
inference with independent state. Maximum frame mean absolute alpha error
was below 0.001 for both Vulkan models. This checks conversion fidelity,
not whether foreground labels are correct.

Use the same ten warm-up and 100 measured frames as the CPU experiment.
Repeat three times with rotating order. ncnn uses two CPU threads and its
default Vulkan precision options. Include upload, readback of masks and
recurrent tensors, CPU color conversion and green compositing. Exclude
startup, decoding, saving examples, capture and application delivery.
Run MediaPipe again in the same process to account for different host load.

## Results and choice

Prefer [Robust Video Matting](https://github.com/PeterL1n/RobustVideoMatting)
for the next quality prototype. In the saved Foreman examples both Vulkan
models recover the hard hat at frame 10. At frames 55 and 109
[MODNet](https://github.com/ZHKKKe/MODNet) leaves green patches in its crown.
RVM preserves more of it, though the brim still fades at frame 109. The
MediaPipe baseline removes most of the hat. This is a visual judgment on
one upscaled clip. It cannot predict accuracy on hair, glasses or motion
in real HD calls. Check licensing and model provenance before packaging.
RVM's upstream repository uses GPL-3.0 and MODNet's uses Apache-2.0.

[Raw timings](gpu.csv) below are summarized as median of run medians /
highest run p95, in milliseconds. The first process terminated after all
720p runs. The 1080p runs used a fresh process with the same settings.

| Model and backend | 720p | 1080p |
| --- | --- | --- |
| MediaPipe CPU | 6.64 / 7.49 | 12.70 / 14.44 |
| MODNet CPU | 105.89 / 110.60 | untested |
| MODNet Vulkan | 13.35 / 16.14 | 19.32 / 22.95 |
| RVM CPU | 88.63 / 97.98 | untested |
| RVM Vulkan | 14.08 / 17.20 | 19.64 / 23.05 |

All 1,200 measured Vulkan frames fit 33.3 ms. Both two-thread CPU controls
missed every deadline. At 1080p RVM still used about 22.5 ms process CPU
time per frame versus 13 ms for MODNet. CPU time sums across threads.
Profile the recurrent state copies and keep those buffers on the device
before assessing battery use. Reset state on camera changes and stream
restarts. Measure startup and sustained capture-to-client latency separately.

[ncnn Vulkan](https://github.com/Tencent/ncnn/wiki/FAQ-ncnn-vulkan) gives
us a common path for modern AMD, NVIDIA and Intel drivers. Only AMD was
tested. Operators can fall back to CPU. Gate the effect on a hardware device,
verified inference and measured frame budget under concurrent desktop load.
Check each vendor with the same model hashes, CPU reference and visual
fixtures before advertising support. Keep pass-through available everywhere.
