"""Frozen ClassifierKt outputs. Optional arguments: nima.onnx u2netp.onnx."""
from pathlib import Path
import subprocess
import os
import sys
import hashlib
probe = ([os.environ["GA_MODEL_PROBE"]] if "GA_MODEL_PROBE" in os.environ
         else [sys.executable, Path(__file__).with_name("labels.py")])
import numpy as np

root = Path(__file__).resolve().parents[1]
data = np.random.default_rng(1).bytes(224*224*3*12)
def run(cmd):
    return subprocess.check_output(cmd+[root/'public/mobilenet.onnx'],input=data).splitlines()

a = run(probe)
b = [b'971 488 455 794 904', b'971 490 455 904 488', b'971 794 904 488 443', b'971 488 443 549 455', b'971 488 904 455 490', b'971 488 490 904 443', b'971 490 455 904 443', b'971 490 455 488 904', b'971 488 904 455 490', b'971 490 488 455 904', b'971 488 490 455 904', b'971 794 488 455 443']
assert len(a)==12 and a==b
print("12/12 MobileNet top-5 identical")

for mode, side, model in zip(("nima","subject"),(224,320),sys.argv[1:]):
    frame = np.full((side,side,3), 40, dtype=np.uint8)
    frame[side//4:3*side//4,side//4:3*side//4] = [220,150,35]
    pixels = frame.tobytes()+bytes(frame.size)
    def predict(cmd):
        return subprocess.check_output(cmd+[model,mode],input=pixels).splitlines()
    native = predict(probe)
    old = [b'3.653491795063019', b'3.474631380289793']
    assert len(native)==2
    if mode=="nima":
        np.testing.assert_allclose(list(map(float,native)),list(map(float,old)),atol=1e-5)
    else:
        assert hashlib.sha256(b"\n".join(native)).hexdigest()=="580caf3d121c743db9f5db45b4bdd877890b27dbc66c5780f83c0d8415205b75"
    print(mode,"2/2 matched")
