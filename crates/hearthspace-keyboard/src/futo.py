"""Offline swipe encoder. Only normalized paths and key centers cross stdin."""

import hashlib
import sys
from pathlib import Path

import torch
from executorch.extension.pybindings.portable_lib import _unsafe_reset_threadpool
from executorch.runtime import Runtime

model = Path(sys.argv[1])
digest = "725242bab5d14345e96ff214e8de2bfbc1f962c232d320df9c24cb82ffd1fbaf"
if hashlib.sha256(model.read_bytes()).hexdigest() != digest:
    raise ValueError("Unexpected swipe model")
torch.set_num_threads(1)
# ExecuTorch 1.2 has a separate global pool. Resize it before loading any method.
_unsafe_reset_threadpool(1)
encoder = Runtime.get().load_program(str(model)).load_method("forward")
keys = torch.zeros((1, 64, 2))
mask = torch.arange(64).reshape(1, 64) < 26
output = sys.stdout.buffer
output.write(b"R")
output.flush()
while packet := sys.stdin.buffer.read(4 * (64 + 26) * 2):
    data = torch.frombuffer(bytearray(packet), dtype=torch.float32)
    path = data[:128].reshape(1, 64, 2).transpose(1, 2).contiguous()
    keys[0, :26] = data[128:].reshape(26, 2)
    emissions = encoder.execute((path, keys, mask))[0]
    letters = torch.cat((emissions[0, :, :26], emissions[0, :, 64:]), dim=1)
    output.write(letters.numpy().tobytes())
    output.flush()
