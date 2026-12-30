"""Stage only the approved contents of two local ARRI LogC3 ZIP archives."""
from pathlib import Path
import hashlib
import json
import sys
from zipfile import ZipFile

def stage(destination, looks, displays):
    manifest = json.loads(Path(__file__).with_name('arri-files.json').read_text())
    records = {}
    for archive, folder in [(looks,'LookLibrary'),(displays,'LUTs')]:
        with ZipFile(archive) as z:
            for entry in z.infolist():
                key = folder + '/' + Path(entry.filename).name
                if key not in manifest:
                    continue
                if key in records or entry.file_size > 16_000_000:
                    raise ValueError(key)
                data = z.read(entry)
                if hashlib.sha256(data).hexdigest() != manifest[key]:
                    raise ValueError('ARRI checksum mismatch: ' + key)
                records[key] = data
    if records.keys() != manifest.keys():
        raise ValueError('Missing ARRI assets: ' + str(sorted(manifest.keys()-records.keys())))
    root = Path(destination)/'film/data/film/arri'
    for key,data in records.items():
        path = root/key
        if path.is_file() and path.read_bytes()!=data:
            raise FileExistsError(path)
    for key,data in records.items():
        path = root/key
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    print('Verified ARRI files:',len(records))

if __name__ == '__main__':
    stage(*sys.argv[1:])
