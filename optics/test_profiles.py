# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
"""Validate the packed records against original local calibration files."""
import sys
import tempfile
from pathlib import Path
import numpy as np
from calibration import target, request
from profiles import install, LAYOUT, read_profile

original = Path(sys.argv[1])


def profile(engine, asset_root):
    context = request.set({"assets": str(asset_root)})
    try:
        value = target(engine, None, None, "", None)
        if engine == "fuji":
            return [value[k] for k in ("table1", "table2", "t1", "t2")]
        return [value.fm, value.cm, value.hsm, value.t1, value.t2]
    finally:
        request.reset(context)


with tempfile.TemporaryDirectory() as tmp:
    dest = Path(tmp)
    install(original, dest)
    for engine in LAYOUT:
        unpacked, packed = profile(engine, original), profile(engine, dest)
        assert all(np.array_equal(a, b) for a,b in zip(unpacked, packed, strict=True))
        path = dest/"calibration"/f"{engine}.gacal"
        encoded = path.read_bytes()
        legacy = read_profile(engine, path)
        path.write_bytes(legacy)
        assert read_profile(engine,path) == legacy
        damaged = bytearray(encoded)
        damaged[-10] ^= 1
        path.write_bytes(damaged)
        try:
            profile(engine, dest)
        except ValueError:
            pass
        else:
            raise AssertionError("Silent corruption accepted")
        path.write_bytes(encoded[:-1])
        try:
            profile(engine, dest)
        except ValueError:
            print(engine, "verified, damaged record rejected")
        else:
            raise AssertionError("Truncated calibration accepted")
