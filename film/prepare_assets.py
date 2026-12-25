"""Copy only the stock film and DCP files from the pinned official release."""
import hashlib, zipfile, sys, urllib.request
from pathlib import Path
base=Path(__file__).resolve().parent
url="https://github.com/wuchuzuoyou/GalleryAi---Intelligent-Photo-Album/releases/download/6.0.0/GalleryAI-v6.0-vc302.apk"
import argparse
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument("apk", type=Path, nargs="?", default=base/"GalleryAI-v6.apk")
parser.add_argument("--camera-only", action="store_true", help="Add ARRI and two target DCPs without replacing local files")
args=parser.parse_args()
apk=args.apk
if args.camera_only and not apk.is_file():
 parser.error("Provide the path to GalleryAI 6.0 vc302 APK")
if not apk.exists():urllib.request.urlretrieve(url,apk)
with apk.open('rb') as stream:
 if hashlib.file_digest(stream,'sha256').hexdigest()!='25887e4526119cea0bec8d0c80c0b7c5f9ccea4d0c21532d553878c2eeb11534':
  raise SystemExit("Expected official GalleryAI 6.0 vc302 APK")
with zipfile.ZipFile(apk) as z:
 for n in z.namelist():
  if n.startswith(('assets/film/','assets/dcp/')) and not n.endswith('/'):
   if args.camera_only and not (n.startswith("assets/film/arri/") or n in (
       "assets/film/anycam/hasselblad_x2d_adobe.dcp","assets/dcp/oppo_x9u_wide.dcp")):
    continue
   p=base/'data'/n[7:]
   p.parent.mkdir(parents=True,exist_ok=True)
   if args.camera_only and p.exists():
    print("Keeping",p)
    continue
   p.write_bytes(z.read(n))
print("Finished:",base/"data")
