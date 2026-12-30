# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
"""Transport-only checks, no installed inference dependencies required."""
from io import BytesIO
import json
import struct
from filter import serve


def packet(w, h, size):
    meta = json.dumps({"w":w, "h":h}).encode()
    return struct.pack("<4sIQ", b"RGB1", len(meta),size)+meta+bytes(size)


def run(data, fn):
    source, sink = BytesIO(data), BytesIO()
    serve(source, sink, fn)
    return sink.getvalue()


good = packet(2,2,24)
echo = lambda req, image: image
assert run(good*2,echo)==(struct.pack("<4sQ",b"RGB1",24)+bytes(24))*2
assert run(packet(2,1,24),echo).startswith(b"ERR1")
assert run(good,lambda *_: bytes(23)).startswith(b"ERR1")
for bad in (good[:-1],good[:6],struct.pack("<4sIQ",b"RGB1",3,660000001)):
    try:
        run(bad,echo)
    except (ValueError,EOFError):
        continue
    raise AssertionError("bad frame accepted")
print("RGB1 framing, invalid dimensions, lengths and truncation OK")
