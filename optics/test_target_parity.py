"""Verify packed and explicit targets on the same CPU HDR render.
Pass application assets, a source DCP and the legacy local target folder.
"""
import sys
from pathlib import Path
import numpy as np
from profiles import TARGETS
from test_transport import invoke

assets, src, legacy = [Path(p).resolve() for p in sys.argv[1:]]
sensor = np.random.default_rng(100).integers(200, 40000, (120, 160, 3), dtype="<u2")
for ident, engine, look in (("x2d", "hasselblad_x2d", "standard"),
                            ("oppo", "oppo_x9u_master", "x9u")):
    assert (assets/"calibration"/(ident+".gacal")).is_file()
    req = dict(path="sample.dng", src=str(src), assets=str(assets), w=160, h=120,
               wb=[2, 1, 1.6], head=1, bias=0, wide=True, hdr=True, srgb_input=False,
               engine=engine, look=look, settings={"backend": "cpu"})
    packed = invoke(req, sensor)
    explicit = invoke(dict(req, dst=str(legacy/TARGETS[ident][2])), sensor)
    assert packed[sensor.nbytes:].max() > 0
    np.testing.assert_array_equal(packed, explicit)
    print(engine, "RGB and HDR gain maps identical")
