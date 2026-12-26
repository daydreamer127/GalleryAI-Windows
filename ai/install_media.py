"""Build-time only. Unpack the isolated x64 runtime and retain wheel licenses."""
from pathlib import Path
import hashlib, io, json, shutil, sys, urllib.request, zipfile

here = Path(__file__).resolve().parent
root = Path(sys.argv[1])
root.mkdir(parents=True, exist_ok=True)
for key, (url, digest) in json.loads((here / "media-lock.json").read_text()).items():
    data = urllib.request.urlopen(url, timeout=120).read()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(key)
    if key.endswith(".traineddata") or key == "LICENSE":
        (root / "tessdata").mkdir(exist_ok=True)
        (root / "tessdata" / key).write_bytes(data)
        continue
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        for name in archive.namelist():
            if name.endswith("/"):
                continue
            dest = root / name.split(".data/platlib/")[-1]
            if not dest.resolve().is_relative_to(root.resolve()):
                raise ValueError(name)
            dest.parent.mkdir(exist_ok=True, parents=True)
            dest.write_bytes(archive.read(name))
shutil.copy2(here / "media.py", root)
