# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
import atexit
import json
from pathlib import Path
import struct
import subprocess
import sys
import numpy as np
from filter import exact

child = None


def close():
    global child
    proc, child = child, None
    if proc:
        proc.stdin.close()
        try:
            proc.wait(timeout=30)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
            raise
        finally:
            proc.stdout.close()


atexit.register(close)


def invoke(req, sensor):
    global child
    if child is None:
        child = subprocess.Popen([sys.executable, "-B", "-u", str(Path(__file__).with_name("filter.py"))],
                                 stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    meta = json.dumps(req).encode()
    child.stdin.write(struct.pack("<4sIQ", b"RGB1", len(meta),sensor.nbytes))
    child.stdin.write(meta)
    child.stdin.write(sensor.tobytes())
    child.stdin.flush()
    tag, n = struct.unpack("<4sQ", exact(child.stdout,12))
    if tag in (b"ERR1",b"DRF1") and n<=4096:
        raise ValueError(exact(child.stdout,n).decode(errors="replace"))
    assert tag==b"RGB1" and n==req["w"]*req["h"]*6+((req["w"]//2)*(req["h"]//2)*3 if req.get("hdr") else 0)
    return np.frombuffer(exact(child.stdout,n),dtype=np.uint8)
