# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
"""Local RGB16 stream filter. See PROTOCOL.md. No network or file spool."""
import json
import os
import struct
import sys


def exact(stream, size):
    data = bytearray(size)
    view = memoryview(data)
    while view:
        n = stream.readinto(view)
        if not n:
            raise EOFError("truncated frame")
        view = view[n:]
    return data


def serve(source, sink, process):
    draft = None
    while True:
        prefix = source.read(1)
        if not prefix:
            return
        magic, count, size = struct.unpack("<4sIQ", prefix + exact(source, 15))
        if magic != b"RGB1" or count > 1048576 or size > 660000000:
            raise ValueError("invalid frame header")
        meta = exact(source, count)
        pixels = exact(source, size)
        try:
            req = json.loads(meta)
            w, h = req["w"], req["h"]
            if type(w) is not int or type(h) is not int or min(w,h)<1:
                raise ValueError("invalid dimensions")
            if "draft_id" in req:
                token = req["draft_id"]
                if type(token) is not int or token <= 0 or max(w, h) > 384 or req.get("hdr"):
                    raise ValueError("invalid draft")
                key = token, w, h, req["path"], req["engine"]
                if size:
                    if size != w*h*6:
                        raise ValueError("invalid draft plane")
                    draft = key, bytes(pixels)
                elif draft is None or key != draft[0]:
                    raise ValueError("unknown draft")
                pixels = bytearray(draft[1])
                size = len(pixels)
            if w*h*6 != size:
                raise ValueError("invalid RGB16 dimensions")
            lengths = [size]
            if req.get("hdr"):
                lengths.append((w//2)*(h//2)*3)
            try:
                output = process(req, pixels)
            except (ValueError, FileNotFoundError, KeyError) as exc:
                # Only a validated draft may fail without closing the stream.
                if "draft_id" not in req:
                    raise
                msg = (str(exc) or type(exc).__name__).encode("utf8")[:4096]
                sink.write(struct.pack("<4sQ", b"DRF1", len(msg)) + msg)
                sink.flush()
                continue
            parts = [memoryview(p).cast("B") for p in
                     (output if isinstance(output, tuple) else (output,))]
            if [len(p) for p in parts] != lengths:
                raise ValueError("invalid render planes")
        except Exception as exc:
            msg = (str(exc) or type(exc).__name__).encode("utf8")[:4096]
            sink.write(struct.pack("<4sQ", b"ERR1", len(msg)) + msg)
            sink.flush()
            return
        sink.write(struct.pack("<4sQ", b"RGB1", sum(lengths)))
        for plane in parts:
            sink.write(plane)
        sink.flush()
        del plane, parts, output, pixels


if __name__ == "__main__":
    # Isolate even native library diagnostics from the binary response channel.
    with os.fdopen(os.dup(sys.stdout.fileno()), "wb") as out:
        os.dup2(sys.stderr.fileno(), sys.stdout.fileno())
        import torch
        from render import develop
        with torch.inference_mode():
            serve(sys.stdin.buffer, out, develop)
