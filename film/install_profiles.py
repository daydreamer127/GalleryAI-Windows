"""Adapt GPL AnyCam v2 profiles for the GalleryAI v1 reader, without Adobe tables."""
from pathlib import Path
import struct
import sys

def adapt(data):
    if data[:8] not in (b'MCOLLOOK', b'M240LOOK'):
        return data
    version, kind = struct.unpack_from('<II', data, 8)
    if version != 2:
        raise ValueError('Expected AnyCam version 2')
    # v1 embeds two forward matrices and two hue/saturation maps. Use
    # D50-adapted linear sRGB and a no-op hue/saturation correction.
    data = data[:8] + struct.pack('<I', 1) + data[12:]
    if kind != 13:
        offset = {10: 20, 17: 32, 240: len(data)}[kind]
        matrix = struct.pack('<9f', .436075,.385065,.14308,.222505,.716879,.060616,.013932,.097105,.714173)
        data = data[:offset] + matrix * 2 + data[offset:]
    return data + struct.pack('<IIff', 6, 2, 2850, 6500) + struct.pack('<fff', 0, 1, 1) * 24

if __name__ == '__main__':
    source = Path(__file__).resolve().parent.parent / 'bundled'
    for path in source.rglob('*'):
        if path.is_file() and path.suffix in ('.bin', '.json'):
            dest = Path(sys.argv[1]) / path.relative_to(source)
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(adapt(path.read_bytes()))
