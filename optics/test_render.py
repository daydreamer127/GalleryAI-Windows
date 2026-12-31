# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
"""Run from the checkout with AnyCam dependencies available on PYTHONPATH."""
import test_transport
import os
import sys
import json
import tempfile
import struct
from pathlib import Path
import numpy as np
import torch
from anycam.engines.nikonz8 import ALL_PCS
sys.path.insert(0, str(Path(__file__).resolve().parent))
import render

assert render.camera_options("leica_m9", {}) == ["--wb", "camera"]
assert render.camera_options("oppo_x9u_master", {"o_lmt":"-1"}) == ["--lmt", "auto"]
assert render.camera_options("fuji_x100vi", {"hl":"0.5","fxb":"1"}) == ["--highlight","0.5","--fxb","1"]
table = torch.zeros(2,3)
first = render.calibration.inverse_table(torch.clone, table)
assert render.calibration.inverse_table(torch.clone, table.clone()) is first
table[0,0] = 1
assert render.calibration.inverse_table(torch.clone, table) is not first
render.calibration.clear_inverse()

assert set(ALL_PCS) == {p["id"] for p in json.loads(Path(__file__).with_name("z8.json").read_text(encoding="utf8"))["looks"]}
with tempfile.TemporaryDirectory() as tmp:
    original = Path.cwd()
    try:
        os.chdir(tmp)
        assert render.raf_dr_ev(Path("sample.dng")) is None
        raf = Path("test.RAF")
        for dr, expected in [(100,0.), (200,1.), (400,2.), (999,0.)]:
            note = b"FUJIFILM" + struct.pack("<IHHHII",12,1,0x1403,3,1,dr)
            raf.write_bytes(b"FUJIFILMCCD-RAW ".ljust(84,b"\0") + struct.pack(">II",92,len(note)) + note)
            assert render.raf_dr_ev(raf) == expected
        raf.write_bytes(raf.read_bytes()[:106])
        assert render.raf_dr_ev(raf) == 0.
        h, w = 128, 192
        values = np.random.default_rng(3).normal(18000, 1200, (h,w,3))
        values[:,96:] += 17000
        sensor = values.astype("<u2")
        def invoke(req):
            return test_transport.invoke(req, sensor).view("<u2").reshape(sensor.shape)
        np.save("sample.depth.npy", np.where(np.indices((h,w))[1]<96,2.,5.).astype("f"))
        req = dict(path="sample.dng", w=w,h=h,head=1,wb=[2,1,1.6],render=False,optional=False)
        for settings in ({"adaptive":"medium"}, {"bokeh":"clean","focus":"2","lens":"135","boost":"gentle"}):
            req["settings"] = settings
            image = invoke(req)
            print(settings, image[:,10:80].std(), image[:,110:180].std())
            if "adaptive" in settings:
                assert image[:,10:80].std() < 1150
                assert image[:,110:180].mean()-image[:,10:80].mean() > 15000
            else:
                assert image[:,110:180].std() < image[:,10:80].std()
        if not torch.cuda.is_available():
            req.update(optional=True,settings={})
            assert np.array_equal(invoke(req), sensor)
    finally:
        os.chdir(original)
        # The Windows worker inherits tmp as cwd and pins it until exit.
        test_transport.close()

# Optional end-to-end CPU check with locally supplied Android assets and source DCP.
if len(sys.argv) == 4:
    assets, source, catalog = map(Path, sys.argv[1:])
    profiles = json.loads(catalog.read_text(encoding="utf8"))["engines"]
    for engine in ("leica_m9", "leica_m240p", "leica_m10r", "fuji_x100vi",
                   "oppo_x9u_master", "hasselblad_x2d"):
        for look in profiles[engine]["looks"]:
            req.update(assets=str(assets.resolve()), src=str(source.resolve()),
                       engine=engine, look=look["id"], settings={"backend":"cpu"},
                       render=True, wide=True, bias=0)
            image = invoke(req)
            assert image.std() > 0
            if engine == "fuji_x100vi" and look["id"] == "provia":
                assert np.array_equal(image, invoke(req))
            print(engine, look["id"], image.mean(), flush=True)

# A persistent worker must notice a replacement even across camera engines.
from anycam.engines import arri, llog
with tempfile.TemporaryDirectory() as folder:
    cube = Path(folder) / "local.cube"
    def replace_cube(row):
        tmp = cube.with_suffix(".tmp")
        tmp.write_text("LUT_3D_SIZE 2\n" + (row + "\n") * 8)
        tmp.replace(cube)
    replace_cube("0 0 0")
    assert arri.cube_t(cube, "cpu").sum().item() == 0
    replace_cube("1 1 1")
    assert llog.cube_t(cube, "cpu").sum().item() == 24
    replace_cube("0 nan 0")
    with np.testing.assert_raises(ValueError):
        arri.cube_t(cube, "cpu")

from pipeline import read_lattice, save_lattice
with tempfile.TemporaryDirectory() as folder:
    path = Path(folder) / "film.npy"
    data = np.ones((2, 2, 2, 3), np.float32)
    save_lattice(path, data)
    np.testing.assert_array_equal(read_lattice(path, 2), data)
    save_lattice(path / "blocked.npy", data)
    path.write_bytes(path.read_bytes()[:-4])
    assert read_lattice(path, 2) is None
    save_lattice(path, data * np.nan)
    assert read_lattice(path, 2) is None
