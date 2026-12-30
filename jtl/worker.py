"""GalleryAI file adapter to Jiangtherapee-to-Leica. No GUI or network imports."""
import json
import os
from dataclasses import replace
from pathlib import Path
import sys

if __name__ == "__main__" and sys.argv[1:] == ["--serve"]:
    # Native libraries may print during import. Keep stdout exclusively binary.
    channel = os.fdopen(os.dup(sys.stdout.fileno()), "wb")
    os.dup2(sys.stderr.fileno(), sys.stdout.fileno())

ROOT = Path(__file__).resolve().parent
sys.path[:0] = [str(ROOT / "core"), str(ROOT / "packages")]
import imagecodecs
import numpy as np
import onnxruntime as ort
import tifffile
import darkroom
import engine
import m9_grain


def profile16(rgb, profile):
    # Keep the full 16 bits when converting tagged PNG/TIFF without Qt.
    if not profile:
        return rgb
    return imagecodecs.cms_transform(
        np.ascontiguousarray(rgb), profile, imagecodecs.cms_profile("srgb"),
        colorspace="rgb", outcolorspace="rgb", outdtype=np.uint16,
    )


engine.profile16 = profile16


def parameters(mode, values):
    if mode not in ("vivid", "m9", "m10r"):
        raise ValueError("未知 JTL 模式")
    fields = {}
    for key, low, high in [
        ("shoulder", 0, 100), ("strength", 0, 100), ("chroma", 0, 100),
        ("contrast", -95, 200), ("brightness", -100, 100),
        ("saturation", -100, 100), ("vibrance", -100, 100),
    ]:
        if key in values:
            value = float(values[key])
            if not low <= value <= high:
                raise ValueError(key)
            fields[key] = round(value)
    grain = values.get("grain", "default")
    iso = int(values.get("grain_iso", 0))
    if iso and iso not in m9_grain.ANCHORS[:, 0]:
        raise ValueError("颗粒 ISO 超出范围")
    amount = (100 if mode == "vivid" else 0) if grain == "default" else int(grain)
    if not 0 <= amount <= 140:
        raise ValueError("颗粒浓度超出范围")
    delta = float(values.get("ev", 0))
    if not -3 <= delta <= 3:
        raise ValueError("曝光补偿超出范围")
    return darkroom.Grade(target=mode, grain=amount, grain_iso=iso, **fields), round(delta*100)


def develop(mode, operation, path, output, values):
    grade, ev = parameters(mode, values)
    if operation not in ("preview", "export"):
        raise ValueError("未知显影任务")
    model = engine.Engine()
    photo = engine.load(path, spectral=grade.spectral, retain_camera=operation == "export")
    if values.get("auto_ev", "true") == "true":
        ev += model.auto_exposure(photo, grade=grade).ev
    grade = replace(grade, ev=max(-300, min(300, ev)))
    if operation == "preview":
        model.preview_16bit = True
        # Non-null options enable the same accelerated paths as the upstream UI.
        options = ort.RunOptions()
        scan = model.analyze_preview(photo, grade, options)
        view = model.render_preview(photo, scan, 1600, lambda: False, options)[2]
        if view.dtype != np.uint16:
            raise ValueError("JTL 预览精度错误")
        profile = imagecodecs.cms_profile("srgb")
        tifffile.imwrite(output, view, photometric="rgb", metadata=None,
                         extratags=[(34675, 7, len(profile), profile, False)])
    else:
        # Same full resolution path as upstream export, without its companion JPEG.
        engine.render_full(model, photo, grade, None, output, lambda *_: None, lambda: False)



class Session:
    """One active photo. Never reuse spectral input for vivid processing."""

    def __init__(self):
        self.model = engine.Engine()
        self.model.preview_16bit = True
        self.key = self.photo = self.exposure = None

    def render(self, mode, operation, path, values, edge=1600):
        grade, delta = parameters(mode, values)
        if operation not in ("preview", "export") or edge not in engine.PREVIEW_EDGES:
            raise ValueError("无效的 JTL 任务或预览尺寸")
        stat = path.stat()
        key = (path, stat.st_dev, stat.st_ino, stat.st_size, stat.st_mtime_ns, mode)
        if key != self.key:
            self.key = self.photo = self.exposure = None
            self.model._analysis_cache = self.model._detail_cache = None
            self.photo = engine.load(path, spectral=grade.spectral, retain_camera=True)
            self.key = key
        photo = self.photo
        self.model.check_export_source(photo, grade)
        if values.get("auto_ev", "true") == "true":
            # auto_exposure.match meters the unmodified look for vivid. Spectral
            # metering also depends on strength, chroma and shoulder.
            meter = (grade.strength, grade.chroma, grade.shoulder) if grade.spectral else ()
            if self.exposure is None or self.exposure[0] != meter:
                self.exposure = meter, self.model.auto_exposure(photo, grade=grade).ev
            delta += self.exposure[1]
        grade = replace(grade, ev=max(-300, min(300, delta)))
        if operation == "preview":
            options = ort.RunOptions()
            scan = self.model.analyze_preview(photo, grade, options)
            view = self.model.render_preview(photo, scan, edge, lambda: False, options)[2]
        else:
            view = render_rgb(self.model, photo, grade)
        self.model.check_export_source(photo, grade)
        if view.dtype != np.uint16 or view.ndim != 3 or view.shape[2] != 3:
            raise ValueError("JTL 输出必须是 sRGB RGB16")
        return np.ascontiguousarray(view, dtype="<u2")


def render_rgb(model, photo, grade):
    # Adapted from Jiangtherapee-to-Leica 1.3.4 engine.render_full.
    # Copyright (c) 2026 姜尧耕. See LICENSE.md and notices.
    speed = engine.FullSpeed()
    if photo.camera is None:
        image, already = engine.pixels(photo.path, False, progress=lambda *_: None, speed=speed, spectral=grade.spectral)
    else:
        image = engine.sensor.to_working(*photo.camera, None, lambda: False)
        already = True
    speed.sessions.clear()
    h, w = image.shape[:2]
    if not 0 < h*w <= 110_000_000:
        raise ValueError("JTL 图像尺寸超限")
    dest = np.empty((h, w, 3), dtype=np.uint16)
    model.tiles(photo, grade, None, image, already, dest, lambda *_: None, lambda: False,
                speed=speed, scratch=Path.cwd())
    del image
    if grade.grain:
        top = 0
        for strip in engine.texture.grain_strips(dest, grade, photo.iso):
            dest[top:top+len(strip)] = strip
            top += len(strip)
        if top != h:
            raise ValueError("颗粒输出不完整")
    return dest


def serve(source, out):
    import struct
    session = Session()
    while line := source.readline(65537):
        if len(line) > 65536 or not line.endswith(b"\n"):
            raise ValueError("JTL 请求过大")
        try:
            req = json.loads(line)
            rgb = session.render(req["mode"], req["operation"], Path(req["path"]),
                                 req["settings"], int(req["settings"].get("preview_edge", 1600)))
            h, w = rgb.shape[:2]
        except Exception as exc:
            msg = (str(exc) or type(exc).__name__).encode("utf8")[:4096]
            out.write(struct.pack("<4sII", b"ERR2", len(msg), 0) + msg)
            out.flush()
            return
        out.write(struct.pack("<4sII", b"RGB2", w, h))
        out.write(memoryview(rgb).cast("B"))
        out.flush()
        del rgb


if __name__ == "__main__":
    if sys.argv[1:] == ["--serve"]:
        serve(sys.stdin.buffer, channel)
    elif sys.argv[1:] == ["--check"]:
        import m10r
        import raw_core
        import highlights
        from sensor import network
        darkroom.native()
        highlights.library()
        network()
        raw_core.library()
        raw_core.library(True)
        engine.Engine()
        assert imagecodecs.CMS.available
    else:
        mode, operation, source, dest = sys.argv[1:]
        develop(mode, operation, Path(source), Path(dest), json.load(sys.stdin))
