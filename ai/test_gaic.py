"""Runtime check with different frame dimensions, duplicate boxes and crop positions."""
import sys
import onnxruntime as ort
import numpy as np
session = ort.InferenceSession(sys.argv[1],providers=['CPUExecutionProvider'])
for h,w in ((256,384),(320,256),(256,256)):
    rgb = np.random.default_rng(123).normal(size=(1,3,h,w)).astype('f')
    boxes = np.array([[0,0,w-1,h-1],[5,16,w-32,h-48],[0,0,w-1,h-1],[20,3,w-1,h-2]],'f')
    def run(b):
        return session.run(None,dict(image=rgb,boxes=b))[0]
    s = run(boxes)
    print((h,w),s)
    assert s.shape==(4,) and np.isfinite(s).all() and np.ptp(s)>1e-5
    np.testing.assert_allclose(s[[0,1]],run(boxes[:2]),atol=1e-5)
    np.testing.assert_allclose(s[2],run(boxes[:1])[0],atol=1e-5)
