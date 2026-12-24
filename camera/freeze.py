"""Specialize RVM at 512 by 288 for pnnx conversion."""

import numpy as np
import onnx as o

m = o.load("rvm.onnx")
g = m.graph
assert g.input[-1].name == "downsample_ratio"
g.input.pop()
g.initializer.append(
    o.numpy_helper.from_array(np.array([1], np.float32), "downsample_ratio")
)
for i, c in enumerate([3, 16, 20, 40, 64]):
    for d, n in zip(g.input[i].type.tensor_type.shape.dim, [1, c, 288 >> i, 512 >> i]):
        d.dim_value = n
o.save(m, "fixed.onnx")
