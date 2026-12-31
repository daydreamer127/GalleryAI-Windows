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


def draft(token, pixels=b"", **changes):
    req = dict(w=2, h=2, path="A.dng", engine="fuji", draft_id=token)
    req.update(changes)
    meta = json.dumps(req).encode()
    return struct.pack("<4sIQ", b"RGB1", len(meta), len(pixels))+meta+pixels


plane = bytes(range(24))
first = draft(1, plane)
reuse = draft(1, look="another")
response = struct.pack("<4sQ", b"RGB1", 24)
assert run(first+good+reuse, echo) == (response+plane+response+bytes(24)+response+plane)
for stale in (draft(2), draft(1, path="B.dng"), draft(1, engine="arri"),
              draft(1, w=1, h=4), draft(1, hdr=True), draft(1, w=385)):
    assert run(first+stale, echo)[36:].startswith(b"ERR1")
assert run(reuse, echo).startswith(b"ERR1")
def mutate(req, img):
    img[0] += 1
    return img
assert run(first+reuse, mutate) == (response+bytes([1])+plane[1:])*2
print("Draft reuse, isolation, restart and stale frame rejection OK")


def missing_style(req, image):
    if req.get("look") == "missing":
        raise FileNotFoundError("missing LUT")
    return image


# A failed card must not force the remaining styles to reload the worker.
failed = run(first + draft(1, look="missing") + reuse, missing_style)
assert failed.endswith(response+plane) and failed[36:40] == b"DRF1"
assert run(good*2, lambda *_: bytes(0)).startswith(b"ERR1")
print("Recoverable draft failure and strict full-frame error OK")
