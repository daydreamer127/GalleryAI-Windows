"""Stage a separate, pinned, noncommercial JTL worker. Never install the JTL GUI."""
import argparse
import hashlib
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent


def manifest(name):
    for line in (HERE / name).read_text().splitlines():
        digest, filename = line.split("  ", 1)
        yield filename, digest


def verify(path, expected):
    with path.open("rb") as src:
        actual = hashlib.file_digest(src, "sha256").hexdigest()
    if actual != expected:
        raise ValueError(f"SHA-256 mismatch: {path}")


def dependencies(wheels, dest):
    # Fetch wheels for the app's embedded CPython, never install into system Python.
    locked = list(manifest("wheels.sha256"))
    if not wheels:
        wheels = dest / "download"
        names = [name.split("-") for name, _ in locked]
        subprocess.run([sys.executable, "-m", "pip", "download", "--no-deps",
                        "--only-binary=:all:", "--platform", "win_amd64", "--implementation",
                        "cp", "--python-version", "3.12", "--abi", "cp312", "-d", str(wheels),
                        *(f"{pkg}=={version}" for pkg, version, *_ in names)], check=True)
    for name, digest in locked:
        verify(wheels / name, digest)
        with zipfile.ZipFile(wheels / name) as z:
            for item in z.infolist():
                if item.is_dir():
                    continue
                relative = item.filename.split(".data/platlib/")[-1]
                # The still-photo worker never opens video streams.
                if relative.startswith("cv2/opencv_videoio_ffmpeg") and relative.endswith(".dll"):
                    continue
                path = dest / "packages" / relative
                if not path.resolve().is_relative_to((dest / "packages").resolve()):
                    raise ValueError(item.filename)
                path.parent.mkdir(parents=True, exist_ok=True)
                with z.open(item) as src, path.open("wb") as out:
                    shutil.copyfileobj(src, out)
    if wheels == dest / "download":
        shutil.rmtree(wheels)


def stage(source, assets, dest, wheels):
    for name, digest in manifest("upstream.sha256"):
        path = source / name
        if name.endswith(".onnx") or name == "assets/vivid/paired.bin":
            path = assets / Path(name).relative_to("assets")
        target = dest / name if name.startswith("notices/") or name == "LICENSE.md" else dest / "core" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, target)
        verify(target, digest)
    dependencies(wheels, dest)
    for name in ("worker.py", "upstream.sha256", "wheels.sha256", "README.md"):
        shutil.copyfile(HERE / name, dest / name)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("source", type=Path, help="JTL source checkout, 1f1541d, LF line endings")
    p.add_argument("assets", type=Path, help="Prepared JTL 1.3.4 assets directory")
    p.add_argument("destination", type=Path, help="New directory next to GuangyuPhoto.exe, named jtl-core")
    p.add_argument("--wheels", type=Path, help="Optional local directory of verified Windows wheels")
    args = p.parse_args()
    if args.destination.exists():
        p.error("Choose a fresh destination to avoid mixing runtime versions")
    args.destination.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=args.destination.parent) as temp:
        root = Path(temp) / "jtl-core"
        stage(args.source, args.assets, root, args.wheels)
        root.rename(args.destination)
