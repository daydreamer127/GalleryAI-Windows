"""Usage: test_arri_p3.py installed-film-data source.dcp (patched AnyCam on PYTHONPATH)."""
import os
import sys
import tempfile
from pathlib import Path
import numpy as np
import torch
from anycam.core.color import P3_TO_XYZ, SRGB_TO_XYZ
from arri_p3 import p3_master
from test_transport import invoke

def pq_code(nits):
    v = (nits / 10000.)**(2610/16384)
    return ((3424/4096 + 2413/128*v)/(1+2392/128*v))**(2523/32)

# A neutral ramp repeated over each 2x2 gain block. Decode independently.
nits = np.array([0.,1.,18.,36.54,100.,203.,400.,1000.,2000.])
ramp = np.repeat(nits, 2)[None,:,None] * np.ones((2,1,3))
base,gain = p3_master(pq_code(ramp).astype("f"),True,torch.device("cpu"))
assert np.isfinite(base).all() and np.isfinite(gain).all()
assert np.all(np.diff(base[0,::2,0]) > 0)
def linear(rgb):
    return np.where(rgb < .04045,rgb/12.92,((rgb+.055)/1.055)**2.4)
low = linear(base[0,::2])
np.testing.assert_allclose(low[:,0],low[:,2],atol=2e-5)
np.testing.assert_allclose(low[:5,0],nits[:5]/203,atol=1e-4)
np.testing.assert_allclose(low[:,0]*10**gain[0,:,0]*203,nits,rtol=2e-4,atol=.001)
print("PQ 0..2000 nit roundtrip OK, white",low[5,0])

assets, src = [str(Path(p).resolve()) for p in sys.argv[1:]]
h,w = 131,173
sensor = np.random.default_rng(9).integers(100,64000,(h,w,3),dtype="<u2")
def render(style,mode,hdr,root=assets):
    return invoke(dict(path="sample.dng",src=src,assets=root,w=w,h=h,wb=[2,1,1.6],
               head=1,bias=0,wide=True,hdr=hdr,srgb_input=False,engine="arri_logc3",look=style,
               settings=dict(backend="cpu",arri_display=mode)),sensor)
os.environ.pop("ANYCAM_ARRI_DIR",None)
for look in ["standard","3110","2110","1110","4220","8170"]:
    sdr=render(look,"natural",False)
    hdr=render(look,"hdr",True)
    np.testing.assert_array_equal(sdr,hdr[:sensor.nbytes])
    assert hdr[sensor.nbytes:].max()>0
    p3=linear(sdr.view("<u2").reshape(-1,3)/65535.)
    srgb=p3 @ (np.linalg.inv(SRGB_TO_XYZ) @ P3_TO_XYZ).T
    outside=np.any((srgb<-.001)|(srgb>1.001),axis=1)
    print(look,"SDR/HDR bases identical, outside sRGB",outside.sum(),flush=True)
    if look=="standard":
        assert outside.any()
        assert not np.array_equal(sdr,render(look,"classic",False))

# For ordinary photos the source profile must describe linear Display P3.
from calibration import request
from pipeline import source_tags
with tempfile.TemporaryDirectory() as folder:
    key = Path(folder)/"source.dcp"
    token=request.set(dict(srgb_input=True,p3_input=True,src=str(key)))
    try:
        cm=source_tags(key)[50721][::2].reshape(3,3)
        np.testing.assert_allclose(np.linalg.inv(cm),P3_TO_XYZ,atol=1e-6)
    finally:
        request.reset(token)
with tempfile.TemporaryDirectory() as tmp:
    try:
        render("standard","natural",False,tmp)
    except ValueError as e:
        assert "65³" in str(e), str(e)
    else:
        raise AssertionError("missing LUT did not fail")
