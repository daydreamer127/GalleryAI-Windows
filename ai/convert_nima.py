"""Convert titu1994/neural-image-assessment v0.3 MobileNet v1 to ONNX.
Usage: python ai/convert_nima.py mobilenet_weights.h5 nima.onnx
Requires h5py, numpy and onnx. The application normalizes RGB to [-1,1].
"""
import hashlib
from pathlib import Path
import sys

import h5py
import onnx
from onnx import TensorProto, helper, numpy_helper

source = Path(sys.argv[1])
if hashlib.sha256(source.read_bytes()).hexdigest() != "feff35c54daed3fcd2534c310ebe82257bfdd488b8d227d25c736bce95aef9e2":
    raise ValueError("Expected v0.3 mobilenet_weights.h5")
weights = h5py.File(source, "r")
nodes, params = [], []


def tensor(layer, key, axes=None):
    name = f"{layer}/{key}"
    value = weights[f"{layer}/{name}:0"][:]
    if axes:
        value = value.transpose(axes)
    params.append(numpy_helper.from_array(value, name))
    return name


def op(kind, *args, **attrs):
    output = "layer_" + str(len(nodes))
    nodes.append(helper.make_node(kind, list(args), [output], **attrs))
    return output


def block(x, name, stride=1, depth=False):
    if depth:
        kernel = tensor(name, "depthwise_kernel", (2, 3, 0, 1))
    else:
        kernel = tensor(name, "kernel", (3, 2, 0, 1))
    groups = params[-1].dims[0] if depth else 1
    x = op("Conv", x, kernel, group=groups, strides=[stride, stride], auto_pad="SAME_UPPER")
    bn = [tensor(name + "_bn", k) for k in ("gamma", "beta", "moving_mean", "moving_variance")]
    x = op("BatchNormalization", x, *bn, epsilon=0.001)
    return op("Clip", x, min=0.0, max=6.0)


x = op("Transpose", "image", perm=[0, 3, 1, 2])
x = block(x, "conv1", 2)
for i in range(1, 14):
    x = block(x, f"conv_dw_{i}", 2 if i in (2, 4, 6, 12) else 1, True)
    x = block(x, f"conv_pw_{i}")
x = op("Flatten", op("GlobalAveragePool", x), axis=1)
x = op("Gemm", x, tensor("dense_1", "kernel"), tensor("dense_1", "bias"))
x = op("Softmax", x, axis=1)
info = helper.make_tensor_value_info
graph = helper.make_graph(nodes, "NIMA-MobileNet-v1",
    [info("image", TensorProto.FLOAT, [1, 224, 224, 3])],
    [info(x, TensorProto.FLOAT, [1, 10])], params)
model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 10)], ir_version=7)
onnx.checker.check_model(model, full_check=True)
onnx.save(model, sys.argv[2])
