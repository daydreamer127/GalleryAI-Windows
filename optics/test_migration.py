# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
"""Exercise the actual RGB16 subprocess with local camera profiles. Run with assets, source DCP."""
import test_transport
from vendor_assets import leica
import json
import sys
from pathlib import Path

import numpy as np

root, source = map(Path, sys.argv[1:3])
w,h = 160,120
pixels = np.random.default_rng(42).integers(200,40000,(h,w,3),dtype="<u2")


def run(engine, look, hdr=False, srgb=False, custom=None, **settings):
    req = dict(path="sample.jpg" if srgb else "sample.dng", src=str(source), assets=str(root),
               w=w,h=h,wb=[1,1,1] if srgb else [2,1,1.6], head=1, bias=-.935 if srgb else 0,
               wide=True, hdr=hdr, srgb_input=srgb, engine=engine, look=look, custom=custom,
               settings=dict(backend="cpu", **settings))
    output = test_transport.invoke(req, pixels)
    assert output[:pixels.nbytes].view("<u2").std() > 0
    if hdr:
        assert output[pixels.nbytes:].max() > 0
    print(engine,look,hdr,srgb,output.mean(),flush=True)
    return output


if __name__ == "__main__":
    run("arri_logc3","standard")
    run("arri_logc3","3110",srgb=True)
    for style in ("pure", "cine", "classic"):
        run("leica_llog", style)
    run("leica_llog","cine",srgb=True,custom=str(leica(root/"film/llog","classic")))
    run("leica_m9","standard",hdr=True,enh="range")
    run("hasselblad_x2d","standard",hdr=True)
    run("oppo_x9u_master","x9u",hdr=True,kernel="1")
    run("fuji_x100vi","provia",srgb=True,noise="2",edge="true")
    run("fotufilm","portra400",f_grn="false",f_hal="false",f_sty="1")
    run("fotufilm","pro400h",f_hal="true")
    if "--catalog" in sys.argv:
        catalog_path = Path(__file__).resolve().parents[1]/"native/data/film.json"
        models = json.loads(catalog_path.read_text(encoding="utf8"))["engines"]
        for engine in ("arri_logc3", "fotufilm", "leica_llog"):
            for style in models[engine]["looks"]:
                look = style["id"]
                if engine == "leica_llog":
                    try:
                        leica(root/"film/llog",look)
                    except ValueError:
                        print("Missing local L-Log", look)
                        continue
                run(engine, look)
