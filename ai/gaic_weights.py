"""Read the pinned legacy GAIC state dict without importing PyTorch or loading executable globals."""
from collections import OrderedDict
from hashlib import sha256
from io import BytesIO
import pickle
from struct import unpack
import numpy as np

CHECKPOINT = 'dd649fdeac59bb586d9f47cbb2fd768584c8d943670247d035260ca8fa6f1d5e'


class State(pickle.Unpickler):
    def find_class(self, module, name):
        return {
            ('collections', 'OrderedDict'): OrderedDict,
            ('torch', 'FloatStorage'): '<f4',
            ('torch', 'LongStorage'): '<i8',
            ('torch._utils', '_rebuild_tensor_v2'): lambda storage, offset, shape, strides, *_: (storage, offset, shape, strides),
        }[module, name]

    def persistent_load(self, obj):
        tag, dtype, key, _, count, view = obj
        if tag != 'storage' or view is not None:
            raise ValueError('Unsupported storage')
        self.index[key] = (dtype, count)
        return key


def load(data):
    if sha256(data).hexdigest() != CHECKPOINT:
        raise ValueError('Expected original GAIC journal MobileNetV2 checkpoint')
    stream = BytesIO(data)
    index = {}
    def read():
        reader = State(stream)
        reader.index = index
        return reader.load()
    for _ in range(3):
        read()
    weights = read()
    arrays = {}
    for key in read():
        dtype, count = index[key]
        if unpack('<q', stream.read(8))[0] != count:
            raise ValueError('Storage length mismatch')
        arrays[key] = np.frombuffer(stream.read(count*np.dtype(dtype).itemsize), dtype)
    out = {}
    for name, (key, offset, shape, strides) in weights.items():
        arr = arrays[key][offset:].reshape(shape)
        if arr.strides != tuple(v*arr.itemsize for v in strides) and arr.size != 1:
            raise ValueError(name)
        out[name] = arr
    return out
