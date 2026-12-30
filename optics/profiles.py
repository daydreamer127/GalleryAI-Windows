# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
"""Extract only the dual-illuminant calibration records needed at runtime."""
import struct
import zlib
from tempfile import NamedTemporaryFile
from pathlib import Path

# kind, forward matrices offset, hue/saturation table offset, saturation bins
LAYOUT = {"m9": (10, 20, 20968, 25), "m10r": (17, 28, 127288, 30),
          "m240p": (240, 63284, 63356, 30), "fuji": (13, None, 83392, 30)}


def read_profile(engine, path):
    kind, fm, offset, bins = LAYOUT[engine]
    magic = b"M240LOOK" if engine == "m240p" else b"MCOLLOOK"
    tail_size = 16 + 24 * 90 * bins
    header = struct.pack("<8sII", b"GACAL001", 1, kind)
    with path.open("rb") as stream:
        data = stream.read(offset + tail_size + 1)
    if path.suffix == ".gacal":
        if data.startswith(b"GACAL002"):
            if (len(data) < 20 or data[:16] != struct.pack("<8sII", b"GACAL002", 2, kind)
                    or zlib.crc32(data[:-4]) != struct.unpack_from("<I", data, len(data)-4)[0]):
                raise ValueError(f"Damaged calibration {path.name}")
            data = header + data[16:-4]
        if not data.startswith(header) or len(data) != 16 + (72 if fm else 0) + tail_size:
            raise ValueError(f"Invalid calibration {path.name}")
        return data
    if data[:16] == struct.pack("<8sII", magic, 2, kind) and len(data) == offset - (72 if fm else 0):
        return None
    if len(data) != offset+tail_size or data[:16] != struct.pack("<8sII", magic, 1, kind):
        raise ValueError(f"Invalid camera profile {path.name}")
    if struct.unpack_from("<II", data, offset) != (90,bins):
        raise ValueError(f"Invalid map size {path.name}")
    return header + (data[fm:fm+72] if fm else b"") + data[offset:]


def install(data, destination):
    for engine in LAYOUT:
        path = data/"film"/("x100vi_provia.bin" if engine=="fuji" else f"anycam/leica_{engine}.bin")
        packed = data/"calibration"/f"{engine}.gacal"
        if packed.is_file():
            path = packed
        if path.is_file():
            record = read_profile(engine, path)
            if record:
                (destination/"calibration").mkdir(parents=True, exist_ok=True)
                dest = destination/"calibration"/f"{engine}.gacal"
                payload = struct.pack("<8sII", b"GACAL002", 2, LAYOUT[engine][0]) + record[16:]
                with NamedTemporaryFile(dir=dest.parent, delete=False) as stream:
                    tmp = Path(stream.name)
                    try:
                        stream.write(payload + struct.pack("<I", zlib.crc32(payload)))
                        stream.close()
                        tmp.replace(dest)
                    finally:
                        tmp.unlink(missing_ok=True)


# DCP-backed local records share the version, kind and checksum envelope.
# Preserve the TIFF payload including any illuminant and encoding tags.
TARGETS = {
    "x2d": (100, "Hasselblad 100-20-Coated6 Adobe Standard.dcp", "film/anycam/hasselblad_x2d_adobe.dcp"),
    "oppo": (900, "OPPO Find X9 Ultra wide camera 23mm f1.5 Adobe Standard.dcp", "dcp/oppo_x9u_wide.dcp"),
    "nikonz8": (800, "NIKON Z 8 Adobe Standard.dcp", None),
}


def validate_target(engine, data):
    if len(data) < 10 or data[:4] not in (b"IIRC", b"MMCR", b"II*\0", b"MM\0*"):
        raise ValueError("Invalid DCP header")
    order = "<" if data[:2] == b"II" else ">"
    pos, = struct.unpack_from(order+"I", data, 4)
    if pos+2 > len(data):
        raise ValueError("Invalid DCP directory")
    count, = struct.unpack_from(order+"H", data, pos)
    if pos+2+12*count > len(data):
        raise ValueError("Truncated DCP")
    for i in range(count):
        tag, typ, n, offset = struct.unpack_from(order+"HHII", data, pos+2+12*i)
        if tag == 50708 and typ == 2 and 4 < n <= 1024 and offset+n <= len(data):
            model = data[offset:offset+n].rstrip(b"\0").decode("ascii").strip().replace("/", "")
            expected = TARGETS[engine][1].removesuffix(" Adobe Standard.dcp")
            if model.casefold() == expected.casefold():
                return data
            break
    raise ValueError("目标机身不匹配，需要 " + TARGETS[engine][1])


def target_bytes(path):
    path = Path(path)
    data = path.read_bytes()
    if path.suffix.lower() != ".gacal":
        return data
    engine = path.stem
    header = struct.pack("<8sII", b"GACAL002", 2, TARGETS[engine][0])
    if not data.startswith(header) or len(data)<20 or zlib.crc32(data[:-4]) != struct.unpack_from("<I", data, len(data)-4)[0]:
        raise ValueError("Damaged target calibration " + engine)
    return validate_target(engine, data[16:-4])


def install_targets(data, destination):
    for engine, (kind, name, alias) in TARGETS.items():
        file = engine + ".gacal"
        paths = [data/"calibration"/file, data/"calibration"/name, data/"dcp"/name]
        if alias:
            paths.append(data/alias)
        for path in paths:
            if not path.is_file():
                continue
            raw = validate_target(engine, target_bytes(path))
            payload = struct.pack("<8sII", b"GACAL002", 2, kind) + raw
            dest = destination/"calibration"/file
            dest.parent.mkdir(parents=True, exist_ok=True)
            with NamedTemporaryFile(dir=dest.parent, delete=False) as stream:
                tmp = Path(stream.name)
                try:
                    stream.write(payload + struct.pack("<I", zlib.crc32(payload)))
                    stream.close()
                    tmp.replace(dest)
                finally:
                    tmp.unlink(missing_ok=True)
            break
