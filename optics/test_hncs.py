"""Check upstream HNCS and optional local X2D and X9U target migrations."""
from pathlib import Path
import hashlib
import sys
import tempfile
import zlib
import numpy as np
from profiles import TARGETS, install_targets, target_bytes, validate_target
from calibration import target, request

repo = Path(sys.argv[1]).resolve()
sys.path.insert(0, str(repo))
from anycam.core.dcp import DcpProfile

data = (repo / "assets/x2d/hasselblad_x2d.bin").read_bytes()
assert hashlib.sha256(data).hexdigest() == "037e5a72cba203581d977b6ddb8d6881d7a90e690c797a02602ef563f517777b"
assert data[:8] == b"X2DHNCS1"
raw = zlib.decompress(data[60:])
matrix = np.frombuffer(raw, "<f4", 9).reshape(3, 3)
assert np.isfinite(matrix).all() and abs(np.linalg.det(matrix)) > 1e-8
curves = np.frombuffer(raw[-524288:], "<u2").reshape(4,65536)
assert np.all(curves[:3,-1] > curves[:3,0])
print("X2D 100C upstream matrix and curves OK")

if len(sys.argv) > 2:
    local = Path(sys.argv[2])
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        install_targets(local, root)
        for engine, other in [("x2d","oppo"),("oppo","x2d")]:
            _, filename, alias = TARGETS[engine]
            original = local / alias
            packed = root/"calibration"/(engine+".gacal")
            assert target_bytes(packed) == original.read_bytes()
            token = request.set({"assets":root})
            try:
                assert target(engine, target_bytes, None, filename, None) == original.read_bytes()
            finally:
                request.reset(token)
            try:
                validate_target(other, original.read_bytes())
            except ValueError:
                pass
            else:
                raise AssertionError("Mismatched body accepted")
            profile = DcpProfile(original)
            assert np.isfinite(profile.cm).all() and np.isfinite(profile.fm).all()
            broken = bytearray(packed.read_bytes())
            broken[-5] ^= 1
            packed.write_bytes(broken)
            try:
                target_bytes(packed)
            except ValueError:
                pass
            else:
                raise AssertionError("Invalid CRC accepted")
            print(engine, "lossless DCP migration, model validation and checksum OK")
