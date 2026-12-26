"""Smoke-test the native-gamut worker ABI against an extracted Windows film directory."""
from pathlib import Path
import json
import math
import struct
import subprocess
import sys

def field(data):
    return struct.pack(">I", len(data)) + data

def test(folder, jar):
    catalog = Path(__file__).resolve().parents[2] / "src/film.json"
    engine = "hasselblad_x2d"
    style = json.loads(catalog.read_text(encoding="utf-8"))["engines"][engine]["looks"][0]["id"]
    pixels = b"".join(struct.pack("<HHH", x*1000, y*1300, 580*(x+y)) for y in range(48) for x in range(64))
    with subprocess.Popen(["java", "-jar", str(jar), "worker"], cwd=folder,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        for hdr in (1, 0):
            for wide in (1, 0):
                head = f"{engine}\n{style}\nev=0.3\n64,48,1,1,1,-0.935,1,0,1,0,{hdr},0,1,1,{wide}".encode()
                proc.stdin.write(field(field(head) + field(b"") + field(b"") + pixels))
                proc.stdin.flush()
                n, = struct.unpack(">i", proc.stdout.read(4))
                data = proc.stdout.read(abs(n))
                rgb = 64*48*12
                assert n == len(data) == rgb + 32*24*3*hdr + wide, data[:180]
                if wide:
                    assert data[rgb] == 1
                assert all(math.isfinite(v) for v, in struct.iter_unpack("<f", data[:rgb]))
                print(engine, "HDR", hdr, "native", wide, n)
        proc.stdin.close()
        assert proc.wait() == 0

if __name__ == "__main__":
    folder = Path(sys.argv[1]).resolve()
    test(folder, Path(sys.argv[2]).resolve() if len(sys.argv)>2 else folder/"film.jar")
