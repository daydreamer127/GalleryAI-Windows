# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
# No Claude. See LICENSE and NOTICE.
import json
import struct
import calibration
import pipeline
from pathlib import Path

import numpy as np
import torch
from anycam import cli
from anycam.core import bokeh, depth
from anycam.core.raw import RawFrame

PARAMETERS = json.loads(Path(__file__).with_name("parameters.json").read_text(encoding="utf8"))


def camera_options(engine, settings):
    options = []
    for key, flag in PARAMETERS.get(engine, {}).items():
        value = settings.get(key, "camera" if key == "wb" else None)
        if value is None:
            continue
        if key == "mono":
            if value == "true":
                options.append("--mono")
            continue
        if key == "o_lmt" and value == "-1":
            value = "auto"
        options.extend(["--" + flag, value])
    return options


ENGINES = {
    "nikonz8": ("nikonz8", "--pc"), "fuji_x100vi": ("fuji", "--film"),
    "fotufilm": ("film", "--film"), "leica_m240p": ("m240p", "--mode"),
    "leica_m9": ("m9", None), "leica_m10r": ("m10r", None),
    "oppo_x9u_master": ("oppo", "--look"), "hasselblad_x2d": ("x2d", "--look"),
    "arri_logc3": ("arri", "--look"), "leica_llog": ("llog", "--look"),
}


def raf_dr_ev(photo):
    """Read DR100/200/400 from the embedded JPEG, without decoding RAW twice."""
    if photo.suffix.lower() != ".raf":
        return None
    with photo.open("rb") as stream:
        header = stream.read(92)
        if len(header) != 92 or not header.startswith(b"FUJIFILMCCD-RAW "):
            return 0.
        start, length = struct.unpack_from(">II", header, 84)
        if start < 92:
            return 0.
        stream.seek(start)
        jpeg = stream.read(min(length, 256 * 1024))
    # Fuji MakerNote entries are little-endian even in a big-endian EXIF block.
    base = jpeg.find(b"FUJIFILM" + struct.pack("<I", 12))
    if base < 0 or base + 14 > len(jpeg):
        return 0.
    count = struct.unpack_from("<H", jpeg, base + 12)[0]
    for i in range(min(count, (len(jpeg) - base - 14) // 12)):
        tag, kind, n, val = struct.unpack_from("<HHII", jpeg, base + 14 + i * 12)
        if tag == 0x1403 and kind in (3, 4) and n == 1:
            return {100: 0., 200: 1., 400: 2.}.get(val, 0.)
    return 0.


def process(req, dev, sensor):
    s = req["settings"]
    photo = Path(req["path"])
    w, h = req["w"], req["h"]
    head = req["head"]
    wb = np.array(req["wb"], dtype=np.float32)
    if not (wb.shape == (3,) and np.isfinite(head) and np.isfinite(wb).all() and wb.min() > 0 and head > 0):
        raise ValueError("无效的 RAW 白平衡或高光余量")
    pixels = np.frombuffer(sensor, "<u2").reshape(h, w, 3).astype("f")
    pixels *= head / 65535
    pixels = cli.denoise_np(pixels, s.get("adaptive", "off"), dev)
    look = s.get("bokeh", "off")
    if look != "off":
        focal = depth.read_focal_35mm(photo)
        sidecar = photo.with_suffix(".depth.npy")
        if sidecar.is_file():
            meters = np.load(sidecar, allow_pickle=False)
            if meters.ndim != 2 or not np.isfinite(meters).all() or meters.min() <= 0:
                raise ValueError("深度图应为正值二维米制数组")
            meters = meters.astype("f")
        else:
            meters = depth.estimate_depth(pixels, wb, focal or 50., s.get("depth", "s"), dev)
        focus = float(s.get("focus", 0)) or None
        pixels, _ = bokeh.apply(pixels, 0, wb, meters, look, s.get("lens", "50"),
                                focus, dev, float(s.get("fnum", 2.8)) or None,
                                focal, boost=s.get("boost", "off"), photo_fnum=depth.read_fnum_35mm(photo))
    if not req.get("render", True):
        return pixels / head
    name, option = ENGINES[req["engine"]]
    style = req["look"]
    argv = [name, "--raw", str(photo), "--dcp", req["src"], "--device", dev.type,
            "--out-space", "p3" if req["wide"] else "srgb", "--ev", s.get("ev", "0")]
    if option and not (name == "arri" and style == "standard"):
        argv.extend([option, style])
    if name == "nikonz8":
        if s.get("np3") == "true":
            argv.extend(["--np3", str(photo.with_suffix(".NP3"))])
    hdr = req.get("hdr", False)
    p3 = name == "arri" and s.get("arri_display") in ("natural","hdr")
    if p3 and not req["wide"]:
        raise ValueError("ARRI P3 需要 Display P3 输出")
    if hdr and ((name == "arri" and s.get("arri_display") != "hdr")
                or name not in ("m9","oppo","x2d","arri") or not req["wide"] or
                min(w,h) < 2 or (name == "m9" and s.get("enh") != "range")):
        raise ValueError("当前机身或参数不支持 HDR")
    if name == "oppo":
        argv.extend(["--display", "uhdr" if hdr else "sdr"])
    if name == "film":
        argv.extend(pipeline.film_options(s))
    if name in ("arri", "llog"):
        root = Path(req["assets"]) / "film" / name
        if name == "arri":
            if p3:
                from anycam.engines.arri import DISPLAYS
                import os
                relative = Path("LUTs") / DISPLAYS["hdr"]
                external = os.environ.get("ANYCAM_ARRI_DIR")
                if not (root/relative).is_file() and not (external and (Path(external)/relative).is_file()):
                    raise ValueError("缺少 ARRI 官方 65³ P3-D65 PQ LUT，请导入 LogC3 资源或选择 Classic")
                argv.extend(["--display","hdr"])
            if (root/"display_sdr.bin").is_file() or (p3 and (root/"LUTs").is_dir()):
                argv.extend(["--arri-dir",str(root)])
        if name == "llog":
            lut = Path(req["custom"]) if req.get("custom") else root / (style + ".bin")
            if req.get("custom") or lut.is_file():
                argv.extend(["--lut", str(lut)])

    argv.extend(camera_options(req["engine"], s))
    args = cli.build_parser().parse_args(argv)
    frame = RawFrame(pixels, wb, wb[1]/wb, 0, raf_dr_ev(photo), req["bias"], req.get("ev100"), None)
    token = calibration.request.set(req)
    try:
        try:
            result = cli.RUNNERS[name](args, frame, dev)[0]
        except SystemExit as exc:
            raise ValueError(str(exc)) from exc
        if p3:
            from arri_p3 import p3_master
            base, gain = p3_master(result, hdr, dev)
            del result
        else:
            base, gain = result if name == "oppo" else (result, None)
        if hdr and gain is None:
            args.display = "hdr"
            high = cli.RUNNERS[name](args, frame, dev)[0]
            gain = pipeline.gain_map(base, high, dev)
        base = pipeline.finish(base, s, dev)
        return (base, gain) if hdr else base
    finally:
        calibration.request.reset(token)


def quantize(plane, shape, dtype):
    """Bound temporary arrays by rows. Input can share storage with Torch."""
    if plane.shape != shape or plane.dtype.kind != "f":
        raise ValueError("显影平面尺寸或类型异常")
    output = np.empty(shape, dtype=dtype)
    max_value = np.iinfo(output.dtype).max
    step = max(1, (4 << 20) // (shape[1] * 3 * plane.itemsize))
    scratch = np.empty((min(step, shape[0]), shape[1], 3), dtype=plane.dtype)
    for start in range(0, shape[0], step):
        rows = plane[start:start+step]
        if not np.isfinite(rows).all():
            raise ValueError("显影结果含非有限值")
        block = scratch[:len(rows)]
        np.clip(rows, 0, 1, out=block)
        np.multiply(block, max_value, out=block)
        np.rint(block, out=block)
        output[start:start+step] = block
    return output


def develop(req, sensor):
    backend = req["settings"].get("backend", "auto")
    dev = cli.resolve_device("auto" if backend == "classic" else backend)
    try:
        image = process(req, dev, sensor)
    except torch.cuda.OutOfMemoryError:
        if backend == "cuda":
            raise
        image = None
    if image is None:
        # Leave the exception scope first so its traceback releases CUDA tensors.
        calibration.clear_inverse()
        torch.cuda.empty_cache()
        image = process(req, torch.device("cpu"), sensor)
    if req.get("hdr"):
        image, gain = image
        gain = quantize(gain, (req["h"]//2, req["w"]//2, 3), "u1")
    base = quantize(image, (req["h"], req["w"], 3), "<u2")
    return (base, gain) if req.get("hdr") else base
