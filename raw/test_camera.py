"""Compare low-resolution statistics to an independent rawpy decode, no images saved."""
import struct
import subprocess
import sys
import numpy as np
import rawpy

for path in sys.argv[2:]:
    with open(path, 'rb') as f:
        data = subprocess.check_output([sys.argv[1], 'anycam'], stdin=f, timeout=120)
    magic,w,h,r,g,b,bias,head,ev,black,white = struct.unpack_from("<4sII8f",data)
    assert magic==b"RAW2" and len(data)==44+w*h*6
    frame = np.frombuffer(data,"<u2",offset=44).reshape(h,w,3)
    actual = frame[::13,::13].astype(float)*head/65535
    with rawpy.imread(path) as raw:
        ref = raw.postprocess(demosaic_algorithm=rawpy.DemosaicAlgorithm.AHD,
            gamma=(1,1),no_auto_bright=True,output_bps=16,user_wb=[1]*4,
            output_color=rawpy.ColorSpace.raw,adjust_maximum_thr=0)
        assert ref.shape == frame.shape
        expected = ref[::13,::13].astype(float)/65535
    valid=(expected.min(axis=2)>.01)&(expected.max(axis=2)<.7)
    ratio=np.median(actual[valid]/expected[valid],axis=0)
    print(path,w,h,"midtones",valid.sum(),"median ratios",ratio,flush=True)
    assert valid.sum()>100 and np.max(np.abs(ratio-1))<.05
