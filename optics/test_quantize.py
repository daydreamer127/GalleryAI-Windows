# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
import sys
import hashlib
import numpy as np
from render import quantize

rng = np.random.default_rng(42)
def reference(x,dtype):
    return np.ascontiguousarray(np.rint(np.clip(x,0,1)*np.iinfo(dtype).max),dtype=dtype)

if len(sys.argv)>1:
    import resource
    x = rng.random((3000,4000,3),dtype=np.float32)
    before = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    y = reference(x,"<u2") if sys.argv[1]=="old" else quantize(x,x.shape,"<u2")
    print(sys.argv[1],hashlib.sha256(memoryview(y)).hexdigest(),
          resource.getrusage(resource.RUSAGE_SELF).ru_maxrss-before, "KiB above previous peak")
else:
    for dt in ("f4","f8"):
        x = rng.uniform(-.2,1.2,size=(513,1025,3)).astype(dt)[:,::-1]
        x.setflags(write=False)
        for output in ("<u2","u1"):
            assert np.array_equal(reference(x,output),quantize(x,x.shape,output))
    for bad in [np.inf,-np.inf,np.nan]:
        try:
            quantize(np.full((1,1,3),bad),(1,1,3),"u1")
        except ValueError:
            continue
        raise AssertionError("accepted invalid output")
    print("RGB16 and gain quantization match")
