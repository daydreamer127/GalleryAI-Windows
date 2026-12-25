"""Package the pinned ONNX Runtime Java bindings and Windows x64 natives."""
import hashlib
from pathlib import Path
import sys
import tempfile
import urllib.request
import zipfile

url = "https://repo.maven.apache.org/maven2/com/microsoft/onnxruntime/onnxruntime/1.20.0/onnxruntime-1.20.0.jar"
digest = "c46608681692b3693914defb42fa3119ad7cb6146870581ece247e0ed5793fe8"
with tempfile.TemporaryDirectory() as directory:
    source = Path(directory) / "full.jar"
    urllib.request.urlretrieve(url, source)
    with source.open("rb") as f:
        if hashlib.file_digest(f, "sha256").hexdigest() != digest:
            raise ValueError("ONNX Runtime digest mismatch")
    with zipfile.ZipFile(source) as jar, zipfile.ZipFile(sys.argv[1], "w", zipfile.ZIP_DEFLATED) as dest:
        for name in jar.namelist():
            if "/native/" not in name or ("/win-x64/" in name and name.endswith(".dll")):
                dest.writestr(name, jar.read(name))
