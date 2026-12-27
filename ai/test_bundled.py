"""Check the packaged weights and classifier. Requires Python 3 and Pillow.
python ai/test_bundled.py GalleryAI/film photo.jpg
On Linux set GALLERY_ORT_JAR to a Linux ONNX Runtime jar and install Java 21.
"""
import base64
import hashlib
import os
from pathlib import Path
import subprocess
import sys

from PIL import Image, ImageFilter

root = Path(sys.argv[1]).resolve()
image = Image.open(sys.argv[2]).convert("RGB")
java = root / "runtime/bin/java.exe" if os.name == "nt" else "java"
cp = os.pathsep.join(["classifier.jar", os.getenv("GALLERY_ORT_JAR", "ort.jar"), "film.jar"])


def run(mode, model, sha, samples, size):
    assert hashlib.sha256((root / model).read_bytes()).hexdigest() == sha
    inp = b"".join(im.resize((size, size)).tobytes() for im in samples)
    return subprocess.check_output([java, "-Xmx512m", "-cp", cp, "ClassifierKt",
                                    model, mode], input=inp, cwd=root, timeout=90).decode()


scores = list(map(float, run("nima", "nima.onnx",
    "835255e6d567852f15a46988814617e606d013dd1e661ac44a45f50f5734a337",
    [image, image.filter(ImageFilter.GaussianBlur(55)), Image.new("RGB", (224, 224))], 224).split()))
assert len(scores) == 3 and all(1 <= v <= 10 for v in scores) and len(set(scores)) > 1
print("NIMA", scores)
subject = run("subject", "u2netp.onnx",
    "309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8", [image], 320)
assert subject.strip() != "none", "Use a photo with a clear foreground subject"
x, y, data = subject.split()
mask = base64.b64decode(data, validate=True)
assert len(mask) == 6400 and 0 <= min(mask) < max(mask) <= 16
assert 0 <= float(x) <= 1 and 0 <= float(y) <= 1
print("U2NetP", x, y, "coverage", sum(mask) / 102400)
