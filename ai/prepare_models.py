"""Build-time installation only. The packaged app works offline."""
from hashlib import sha256
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from urllib.request import urlopen


def verify(path, expected):
    if sha256(path.read_bytes()).hexdigest() != expected:
        raise ValueError(f"Unexpected SHA256 for {path.name}")


def fetch(url, path, expected):
    with urlopen(url, timeout=120) as response, path.open("wb") as dest:
        shutil.copyfileobj(response, dest)
    verify(path, expected)


out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp) / "mobilenet_weights.h5"
    nima = Path(tmp) / "nima.onnx"
    mask = Path(tmp) / "u2netp.onnx"
    fetch("https://github.com/titu1994/neural-image-assessment/releases/download/v0.3/mobilenet_weights.h5",
          src, "feff35c54daed3fcd2534c310ebe82257bfdd488b8d227d25c736bce95aef9e2")
    fetch("https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx",
          mask, "309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8")
    subprocess.run([sys.executable, Path(__file__).with_name("convert_nima.py"), src, nima], check=True)
    verify(nima, "835255e6d567852f15a46988814617e606d013dd1e661ac44a45f50f5734a337")
    subprocess.run([sys.executable, Path(__file__).with_name("convert_gaic.py"),
                    out / "gaic_mobilenetv2.onnx"], check=True)
    for file in (nima, mask):
        shutil.copyfile(file, out / file.name)
