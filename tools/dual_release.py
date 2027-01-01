"""Build full archives from the pinned runtime and freshly linked Windows binaries."""
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
import hashlib
import json
import sys

base = Path("GuangyuPhoto-1.5.0-Windows-x64.zip")
with base.open("rb") as stream:
    if hashlib.file_digest(stream, "sha256").hexdigest() != "78d0facfcca005428282ae7eb72d2793584c92dcba7967bf8a50ece20a68039b":
        raise ValueError("Unexpected runtime archive")

with ZipFile(base) as source:
    main, = [n for n in source.namelist() if n.endswith("GuangyuPhoto.exe")]
    prefix = main[:-len("GuangyuPhoto.exe")]
    edition = sys.argv[1]
    if edition == "prepare":
        # Reuse only the authorized profiles present in the pinned public binary.
        exe = source.read(main)
        folder = Path("native/targets")
        folder.mkdir(exist_ok=True)
        for ident, (_, digest) in json.loads(Path("tools/targets.json").read_text()).items():
            for header in (b"IIRC",):
                pos = exe.find(header)
                while pos >= 0:
                    for length in (120694, 120702, 120688, 54562, 120686, 120670):
                        data = exe[pos:pos+length]
                        if hashlib.sha256(data).hexdigest() == digest:
                            (folder / (ident+".dcp")).write_bytes(data)
                            break
                    else:
                        pos = exe.find(header, pos+1)
                        continue
                    break
                if pos >= 0:
                    break
            else:
                raise ValueError(ident)
        sys.exit()
    if edition not in ("Flat", "Metal"):
        raise ValueError(edition)
    root = "GuangyuPhoto-1.5.1-"+edition+"-Windows-x64"
    docs = ["README.md", "NOTICE.md", "MIXED-LICENSES.md", "RELEASE-1.5.1.md"]
    with ZipFile(root+".zip", "x", ZIP_DEFLATED, compresslevel=4) as out:
        for entry in source.infolist():
            if entry.is_dir():
                continue
            name = entry.filename.removeprefix(prefix)
            if name in docs or name in ("GuangyuPhoto.exe", "RELEASE-1.5.0.md"):
                continue
            out.writestr(root+"/"+name, source.read(entry))
        for name in docs:
            out.write(name, root+"/"+name)
        out.write("native/target/release/gallery-ai.exe", root+"/GuangyuPhoto.exe")
