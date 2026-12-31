"""Run against patched AnyCam with python test_draft.py film/data source.dcp."""
from pathlib import Path
import sys
import numpy as np
import test_transport as transport


def check(assets, source):
    sensor = np.random.default_rng(13).integers(0, 64000, (171, 260, 3), dtype="<u2")
    empty = np.empty(0, dtype="<u2")
    req = dict(path="card.dng", src=str(source), assets=str(assets), w=260, h=171,
               wb=[2, 1, 1.6], head=1, bias=0, srgb_input=False, engine="arri_logc3",
               look="standard", settings=dict(backend="cpu", arri_display="natural"),
               wide=True, hdr=False)
    ref = transport.invoke(req, sensor)
    req["draft_id"] = 1
    np.testing.assert_array_equal(transport.invoke(req, sensor), ref)
    worker = transport.child
    try:
        transport.invoke(dict(req, look="0000"), empty)
    except ValueError as error:
        assert "0000" in str(error), error
    else:
        raise AssertionError("missing look accepted")
    np.testing.assert_array_equal(transport.invoke(req, empty), ref)
    assert worker is transport.child and worker.poll() is None
    print("ARRI P3: cached RGB16 equals uncached before and after missing look")


if __name__ == "__main__":
    check(*(Path(arg).resolve() for arg in sys.argv[1:]))
