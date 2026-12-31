"""Exercise the staged worker from a clean working directory. Run with media/python.exe."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(sys.argv[1]).resolve()
sys.path.insert(0, str(root / "packages"))
import imagecodecs
import numpy as np
import tifffile

cmd = [sys.executable, "-I", "-B", "-X", "utf8", str(root / "worker.py")]
if os.name == "nt":
    subprocess.run(cmd + ["--check"], check=True)
with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    photo = work / "测试 图.tif"
    y, x = np.indices((180, 320))
    rgb = np.stack((x*200, y*350, (x+y)*120), axis=2).astype(np.uint16)
    icc = imagecodecs.cms_profile("srgb")
    tifffile.imwrite(photo, rgb, metadata=None, photometric="rgb",
                     extratags=[(34675, 7, len(icc), icc, False)])
    outputs = set()
    for mode in (["vivid", "m9", "m10r"] if os.name == "nt" else ["vivid", "m9"]):
        for task in ("preview", "export"):
            target = work / f"{mode}-{task}.tif"
            args = cmd + [mode, task, str(photo), str(target)]
            subprocess.run(args, cwd=work, input=json.dumps({}).encode(), check=True, timeout=180)
            with tifffile.TiffFile(target) as tif:
                page = tif.pages[0]
                assert 34675 in page.tags
                result = page.asarray()
                assert result.shape == rgb.shape and result.dtype == np.uint16
                assert np.ptp(result) > 1024
                if task == "export":
                    outputs.add(result.tobytes())
            print(mode, task, "OK", flush=True)
    assert len(outputs) == (3 if os.name == "nt" else 2)
    tuned = work / "manual.tif"
    params = {"auto_ev": "false", "ev": "-0.50", "strength": "0",
              "grain": "0", "chroma": "0", "grain_iso": "160"}
    subprocess.run(cmd + ["vivid", "preview", str(photo), str(tuned)], cwd=work,
                   input=json.dumps(params).encode(), check=True, timeout=180)
    assert not np.array_equal(tifffile.imread(tuned), tifffile.imread(work / "vivid-preview.tif"))
    assert not list(work.glob("*.jpg"))
    print("Manual settings OK")

    # Compare the resident engine with the original TIFF interface, including
    # independent source loads and automatic exposure for each operation.
    import struct
    import time
    import threading
    worker = subprocess.Popen(cmd + ["--serve"], cwd=work, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE)

    def request(mode, operation, settings=None):
        watchdog = threading.Timer(180, worker.kill)
        watchdog.start()
        try:
            return exchange(mode, operation, settings)
        finally:
            watchdog.cancel()

    def exchange(mode, operation, settings):
        start = time.monotonic()
        req = dict(path=str(photo), mode=mode, operation=operation, settings=settings or {})
        worker.stdin.write(json.dumps(req).encode() + b"\n")
        worker.stdin.flush()
        tag, w, h = struct.unpack("<4sII", worker.stdout.read(12))
        if tag == b"ERR2":
            raise ValueError(worker.stdout.read(w).decode())
        small = operation == "preview" and (settings or {}).get("preview_edge") == "256"
        assert tag == b"RGB2" and (w, h) == ((256, 144) if small else (320, 180))
        out = np.frombuffer(worker.stdout.read(w*h*6), dtype="<u2").reshape(h,w,3)
        print("session", mode, operation, round(time.monotonic()-start, 3), flush=True)
        return out

    try:
        for mode in (["vivid","m9","m10r"] if os.name=="nt" else ["vivid","m9"]):
            for task in ("preview","export"):
                pixels = request(mode,task)
                expected = tifffile.imread(work / f"{mode}-{task}.tif")
                diff = np.abs(expected.astype("i") - pixels)
                print("max / mean RGB16 delta", diff.max(),diff.mean(),flush=True)
                assert diff.max() <= 8 and diff.mean() <= 1
                if task == "preview":
                    np.testing.assert_array_equal(request(mode, task),pixels)
                    for edge in ("256", "512"):
                        card = request(mode, task, {"preview_edge": edge})
                        assert card.dtype == np.uint16 and np.ptp(card) > 0
                    np.testing.assert_array_equal(request(mode, task), pixels)
        manual = request("vivid","preview",params)
        np.testing.assert_array_equal(manual,tifffile.imread(tuned))
        adjusted = request("vivid", "preview", dict(params, grain="35", preview_edge="512"))
        assert not np.array_equal(adjusted, manual)
        tifffile.imwrite(photo, rgb[::-1], photometric="rgb", metadata=None)
        os.utime(photo, (time.time()+1,time.time()+1))
        assert not np.array_equal(request("vivid","preview",params),manual)
    finally:
        worker.stdin.close()
        try:
            worker.wait(timeout=30)
        except subprocess.TimeoutExpired:
            worker.kill()
            worker.wait()
            raise
    assert worker.returncode == 0
