# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
"""Bind the target only. The source remains the user's actual camera DCP."""
from contextvars import ContextVar
from pathlib import Path
import struct

request = ContextVar("camera_request", default={})
from profiles import LAYOUT, read_profile, TARGETS, validate_target

# Dual-illuminant ColorMatrix values from LeicaMColor and LeicaM240WhiteBalance.
CM = {
    "m9": [6433,-2244,626,-2873,9694,3728,-204,1456,8029,
           6687,-1751,-291,-3556,11373,2492,-548,2204,7146],
    "m10r": [6341,-3301,255,-4841,12726,2354,-687,1987,6538,
             5296,-1881,-423,-5483,13367,2327,-1226,2594,5550],
    "m240p": [7943,-2597,-716,-4639,14357,141,-587,2188,7608,
              7199,-2140,-712,-4005,13327,649,-810,2521,6673],
}


def embedded(engine, path):
    import numpy as np
    from anycam.core.dcp import DcpProfile
    _, has_forward, _, bins = LAYOUT[engine]
    data = read_profile(engine, path)
    if data is None:
        return None
    fm = 16
    offset = fm + (72 if has_forward else 0)
    h, s, t1, t2 = struct.unpack_from("<IIff", data, offset)
    tables = np.frombuffer(data, "<f4", offset=offset+16).astype(float).reshape(2,90,bins,3)
    if (h,s) != (90,bins) or not 1000 <= t1 < t2 <= 30000 or not np.isfinite(tables).all():
        raise ValueError("目标机身色表无效")
    if engine == "fuji":
        return dict(dims=(h,s,1), t1=t1, t2=t2, table1=tables[:1],
                    table2=tables[1:], srgb_encoded=False)
    matrices = np.frombuffer(data, "<f4", 18, fm).astype(float).reshape(2,3,3)
    if not np.isfinite(matrices).all() or min(abs(np.linalg.det(matrices))) < 1e-8:
        raise ValueError("目标机身前向矩阵无效")
    return DcpProfile(name=engine, cm=np.array(CM[engine]).reshape(2,3,3)/10000,
                      fm=matrices, hsm=tables, t1=t1, t2=t2)


def target(engine, reader, lookup, filename, hint):
    req = request.get()
    def read(path):
        if engine in TARGETS and Path(path).suffix.lower() != ".gacal":
            validate_target(engine, Path(path).read_bytes())
        profile = reader(path)
        return profile.hsm if engine == "fuji" else profile
    if req.get("dst"):
        if engine == "nikonz8" and Path(req["dst"]).name.lower() != filename.lower():
            raise ValueError("Z8 目标必须为 " + filename)
        return read(Path(req["dst"]))
    if req.get("assets"):
        root = Path(req["assets"])
        if engine in TARGETS:
            packed = root/"calibration"/f"{engine}.gacal"
            if packed.is_file():
                return read(packed)
        canonical = root / "calibration" / filename
        if filename and canonical.is_file():
            return read(canonical)
        if engine in LAYOUT:
            path = root / "calibration" / f"{engine}.gacal"
            if not path.is_file():
                path = root / "film" / ("x100vi_provia.bin" if engine == "fuji"
                                         else f"anycam/leica_{engine}.bin")
            if path.is_file():
                value = embedded(engine, path)
                if value is not None:
                    return value
        path = root / "dcp" / ("oppo_x9u_wide.dcp" if engine == "oppo" else filename)
        if path.is_file():
            return read(path)
        if engine == "x2d":
            legacy = root / TARGETS[engine][2]
            if legacy.is_file():
                return read(legacy)
    return read(lookup(filename, hint))





_inverse = None


def clear_inverse():
    global _inverse
    _inverse = None


def inverse_table(build, table):
    # One immutable pair per serialized interpreter. A change of CCT, calibration
    # or device must invalidate it, while changing the film alone need not.
    global _inverse
    key = (table.device, table.dtype, tuple(table.shape), table.detach().cpu().numpy().tobytes())
    if _inverse is None or _inverse[0] != key:
        clear_inverse()
        _inverse = key, build(table)
    return _inverse[1]


def integrate(repo):
    # Only modify the pinned private runtime copy. Fail closed on upstream drift.
    for engine, key in zip((*LAYOUT, "oppo", "nikonz8", "x2d"), ("M9","M10R","M240","X100VI","X9U","Z8","X2D")):
        path = repo / "anycam" / "engines" / (engine + ".py")
        src = path.read_text(encoding="utf8")
        reader = "FujiDcpProfile" if engine == "fuji" else "DcpProfile"
        old = f"{reader}(find_adobe_standard({key}_DCP, dcp_hint))"
        if engine == "fuji":
            old += ".hsm"
        if src.count(old) != 1:
            raise RuntimeError(f"Unexpected upstream loader {engine}")
        new = f"gallery_target('{engine}', {reader}, find_adobe_standard, {key}_DCP, dcp_hint)"
        if engine == "fuji":
            call = "inv_t = build_fuji_inv_table(dst_hsm_t)"
            if src.count(call) != 1:
                raise RuntimeError("Unexpected Fuji inverse table builder")
            src = src.replace(call, "inv_t = inverse_table(build_fuji_inv_table, dst_hsm_t)")
            src += "\nfrom calibration import inverse_table\n"
        path.write_text(src.replace(old, new) + "\nfrom calibration import target as gallery_target\n", encoding="utf8")


if __name__ == "__main__":
    import sys
    integrate(Path(sys.argv[1]))
    import pipeline
    pipeline.integrate(Path(sys.argv[1]))
