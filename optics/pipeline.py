# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
"""Gallery desktop input, local look files, finishing and HDR output."""
import struct
from functools import lru_cache
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F
from calibration import request


def source_tags(path):
    req = request.get()
    if not req.get("srgb_input") or Path(path) != Path(req["src"]):
        return None
    from anycam.core.color import SRGB_TO_XYZ, XYZ_D65, XYZ_D50, cat_bradford
    from anycam.core.color import P3_TO_XYZ
    primaries = P3_TO_XYZ if req.get("p3_input") else SRGB_TO_XYZ
    def pairs(matrix):
        return np.column_stack([matrix.ravel(), np.ones(9)]).ravel()
    return {50721: pairs(np.linalg.inv(primaries)),
            50964: pairs(cat_bradford(XYZ_D65, XYZ_D50) @ primaries),
            50778: [17], 50779: [21]}


def read_lattice(path, n):
    try:
        with path.open("rb") as f:
            if f.read(6) != b"\x93NUMPY":
                return None
            f.seek(0)
            arr = np.load(f, allow_pickle=False)
        if arr.shape == (n, n, n, 3) and arr.dtype == np.float32 and np.isfinite(arr).all():
            return arr
    except (OSError, ValueError, EOFError):
        pass
    return None


def save_lattice(path, table):
    # Optional cache. Concurrent workers must never share a temporary file.
    from tempfile import NamedTemporaryFile
    from contextlib import suppress
    tmp = None
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        with NamedTemporaryFile(dir=path.parent, delete=False) as f:
            tmp = Path(f.name)
            np.save(f, table, allow_pickle=False)
        tmp.replace(path)
        tmp = None
    except OSError:
        pass
    finally:
        if tmp is not None:
            with suppress(OSError):
                tmp.unlink()


def load_cube(path, reader):
    path = Path(path).resolve()
    info = path.stat()
    if info.st_size > 128 << 20:
        raise ValueError("LUT 文件过大")
    return _cached_cube(path, reader, info.st_size, info.st_mtime_ns, info.st_ino)


@lru_cache(maxsize=8)
def _cached_cube(path, reader, size, modified, inode):
    table = binary_cube(path)
    if table is None:
        table = reader(path)
        n = table.shape[0]
        if not 2 <= n <= 129 or table.shape != (n, n, n, 3) or not np.isfinite(table).all():
            raise ValueError(f"无效的 LUT 数据 {path}")
    return table


def binary_cube(path):
    path = Path(path)
    if path.suffix.lower() != ".bin":
        return None
    with path.open("rb") as f:
        magic, version, n, count = struct.unpack("<8sIII", f.read(20))
        if magic != b"ARRILUT\0" or not 2 <= n <= 129 or count != 1 or version not in (1, 2):
            raise ValueError("无效的本地 Look")
        dtype = np.dtype("<f2" if version == 1 else "<f4")
        expected = n**3 * 3 * dtype.itemsize
        data = f.read(expected + 1)
        if len(data) != expected:
            raise ValueError("Look 数据长度异常")
    table = np.frombuffer(data, dtype).astype("f").reshape(n, n, n, 3)
    if not np.isfinite(table).all():
        raise ValueError("Look 数值无效")
    return table


def pool(padded, size):
    if request.get().get("settings", {}).get("kernel") != "1":
        return F.avg_pool2d(padded, size, stride=1)
    channels = padded.shape[1]
    weights = torch.arange(size, device=padded.device, dtype=torch.float32) - (size-1)/2
    weights = torch.softmax(-0.5*(weights/(0.15*size+0.35))**2, dim=0)
    kernel = weights.to(padded.dtype).reshape(1,1,1,size).expand(channels,1,1,size)
    row = F.conv2d(padded, kernel, groups=channels)
    return F.conv2d(row, kernel.transpose(-1,-2), groups=channels)


def finish(rgb, settings, dev):
    radius = int(settings.get("noise", 0))
    if not radius:
        return rgb
    if not 1 <= radius <= 3:
        raise ValueError("色度降噪半径无效")
    guided = settings.get("edge") == "true"
    # Overlap strips by the filter radius. Preserve luminance and smooth
    # only the red/blue differences, optionally guided by local luminance.
    out = np.empty_like(rgb)
    height = len(rgb)
    for top in range(0, height, 256):
        start = max(top-radius, 0)
        stop = min(top+256, height)
        block = torch.as_tensor(rgb[start:stop+radius], device=dev, dtype=torch.float32)
        lum = block @ block.new_tensor([0.2126, 0.7152, 0.0722])
        chroma = block[..., ::2] - lum[..., None]
        data = torch.cat((lum[...,None], chroma), -1).permute(2,0,1)[None]
        padded = F.pad(data, (radius,)*4, mode="replicate")
        if guided:
            h,w = lum.shape
            acc = torch.zeros_like(chroma)
            norm = torch.zeros_like(lum)
            for j in range(2*radius+1):
                for i in range(2*radius+1):
                    sample = padded[0,:,j:j+h,i:i+w]
                    weight = torch.exp(-128*(sample[0]-lum).square())
                    acc += weight[...,None]*sample[1:].permute(1,2,0)
                    norm += weight
            diff = acc/norm[...,None]
        else:
            diff = F.avg_pool2d(padded[:,1:], 2*radius+1, stride=1)[0].permute(1,2,0)
        red, blue = diff.unbind(-1)
        green = -(0.2126*red + 0.0722*blue)/0.7152
        filtered = lum[...,None] + torch.stack((red,green,blue),-1)
        out[top:stop] = filtered[top-start:stop-start].cpu().numpy()
    return out


def gain_map(base, hlg, dev):
    # Both images are in Display P3. Match the upstream Ultra HDR gain scale.
    from anycam.engines.oppo import _hlg_to_hdr_linear_t, _srgb_eotf_hdrt, GAIN_MAP_FACTOR
    h, w = base.shape[:2]
    gain = np.empty((h//2, w//2, 3), dtype="f")
    for y in range(0, h-h%2, 256):
        end = min(y+256, h-h%2)
        def average(image, decode):
            t = torch.as_tensor(image[y:end,:w-w%2], device=dev, dtype=torch.float32)
            return F.avg_pool2d(decode(t.permute(2,0,1)[None]), 2)
        ratio = average(hlg, _hlg_to_hdr_linear_t) / average(base, _srgb_eotf_hdrt).clamp_min(1e-6)
        gain[y//2:end//2] = (ratio.clamp_min(1).log()/GAIN_MAP_FACTOR)[0].permute(1,2,0).cpu().numpy()
    return gain


def film_options(s):
    argv = []
    if s.get("f_sty") == "1":
        argv.extend(["--style", "graded"])
    if s.get("f_pf") == "true":
        argv.extend(["--head-m", str(float(s.get("f_mg", .4))-.4),
                     "--head-y", str(float(s.get("f_yl", .5))-.5)])
    argv.extend(["--printer-lights", ",".join(s.get("f_pl"+c, "25") for c in "rgb")])
    for key, val, flag in (("f_scn","true","--scanner"), ("f_grn","false","--no-grain"),
                           ("f_hal","false","--no-halation")):
        if s.get(key) == val:
            argv.append(flag)
    return argv


def integrate(repo):
    # Keep adapters local to the pinned runtime. Reject unexpected upstream code.
    def change(file, anchor, replacement):
        path = repo / "anycam" / file
        src = path.read_text(encoding="utf8")
        if src.count(anchor) != 1:
            raise RuntimeError(f"AnyCam version mismatch in {file}: {anchor}")
        path.write_text(src.replace(anchor, replacement), encoding="utf8")
    change("core/dcp.py", "    b = Path(path).read_bytes()", """    from pipeline import source_tags
    source = source_tags(path)
    if source is not None:
        return source
    from profiles import target_bytes
    b = target_bytes(path)""")
    change("engines/oppo.py", "    return F.avg_pool2d(v.index_select(-2, y).index_select(-1, x), size, stride=1)",
           "    from pipeline import pool\n    return pool(v.index_select(-2, y).index_select(-1, x), size)")
    file = "engines/arri.py"
    # The GUI immediately decodes PQ in strips. Avoid the CLI-only statistics
    # pass which otherwise expands the entire frame to nits on the CPU.
    change(file, "    if display == \"hdr\":\n        nits =", """    from calibration import request
    if display == "hdr" and not request.get():
        nits =""")
    change("cli.py", '    if args.display == "hdr":\n        desc += f" peak={info', '    if "peak_nits" in info:\n        desc += f" peak={info')
    change("cli.py", "    root = arri.arri_dir(args.arri_dir)",
           "    root = Path(args.arri_dir) if args.arri_dir else arri.arri_dir(None)")
    change("cli.py", "    look = arri.find_look(root, args.look) if args.look else None",
           "    from arri_assets import look_file\n    look = look_file(root, args.look) if args.look else None")
    change(file, '    disp_t = cube_t(root / "LUTs" / DISPLAYS[display], dev)',
           "    from arri_assets import display_file\n    disp_t = cube_t(display_file(root, display), dev)")
    change(file, "    for line in Path(path).read_text().splitlines():",
           "    for line in Path(path).read_text(encoding='utf-8-sig').splitlines():")
    change(file, "@lru_cache(maxsize=8)\ndef read_cube", "def read_cube")
    change(file, "    return as_t(read_cube(path), dev)", """    from pipeline import load_cube
    return as_t(load_cube(path, read_cube), dev)""")
    change("engines/film.py", """    if cache and cpath.is_file():
        arr = np.load(cpath)
        if arr.shape == (LATTICE_N, LATTICE_N, LATTICE_N, 3):""", """    if cache:
        from pipeline import read_lattice
        arr = read_lattice(cpath, LATTICE_N)
        if arr is not None:""")
    change("engines/film.py", """        cdir.mkdir(parents=True, exist_ok=True)
        tmp = cpath.with_suffix(".tmp.npy")
        np.save(tmp, lat)
        os.replace(tmp, cpath)""", """        from pipeline import save_lattice
        save_lattice(cpath, lat)""")
    # The fourth (donor) layer modulates development, not RGB light scatter.
    # Keep it in PreparedFilm.develop and restrict only the optical grid.
    change("engines/film_spatial.py", "exp_grid = prepared.exposure(pts).reshape(",
           "exp_grid = prepared.exposure(pts)[:, :3].reshape(")
    # Preserve the existing GalleryAI SDR highlight roll-off before gamut conversion.
    change(file, "        return encode_from_srgb_t(srgb_oetf_t(lin709), out_space, dev)",
           """        encoded = srgb_oetf_t(lin709)
        peak = encoded.amax(dim=-1, keepdim=True)
        strength = ((torch.maximum(peak, c.amax(dim=-1, keepdim=True)) - 0.9) * 10).clamp(0,1)
        blend = strength.square() * (3 - 2 * strength)
        return encode_from_srgb_t(torch.lerp(encoded, peak.expand_as(encoded), blend), out_space, dev)""")
