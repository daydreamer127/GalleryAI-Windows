"""Select only approved Adobe Standard target profiles, never source-camera profiles."""
import hashlib
import json
from pathlib import Path
import sys
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
TARGETS = json.loads((HERE/'targets.json').read_text())


def prepare(archive, dest):
    records = {}
    with ZipFile(archive) as z:
        for engine, (name, digest) in TARGETS.items():
            for item in z.infolist():
                if Path(item.filename).name != name or not 8 < item.file_size < 2000000:
                    continue
                data = z.read(item)
                if hashlib.sha256(data).hexdigest() == digest:
                    records[engine] = data
                    break
            else:
                raise ValueError(f'Missing or changed target: {name}')
    dest.mkdir(parents=True, exist_ok=True)
    for engine, data in records.items():
        (dest/(engine+'.dcp')).write_bytes(data)
        print(engine, len(data))


if __name__ == '__main__':
    prepare(sys.argv[1], Path(sys.argv[2]) if len(sys.argv)>2 else HERE.parent/'native/targets')
