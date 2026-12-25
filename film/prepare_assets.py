"""Copy only the stock film and DCP files from the pinned official release."""
import hashlib, zipfile, sys, urllib.request
from pathlib import Path
base=Path(__file__).resolve().parent
url="https://github.com/wuchuzuoyou/GalleryAi---Intelligent-Photo-Album/releases/download/6.0.0/GalleryAI-v6.0-vc302.apk"
apk=Path(sys.argv[1] if len(sys.argv)>1 else base/'GalleryAI-v6.apk')
if not apk.exists():urllib.request.urlretrieve(url,apk)
with apk.open('rb') as stream:
 if hashlib.file_digest(stream,'sha256').hexdigest()!='25887e4526119cea0bec8d0c80c0b7c5f9ccea4d0c21532d553878c2eeb11534':
  raise SystemExit("Expected official GalleryAI 6.0 vc302 APK")
with zipfile.ZipFile(apk) as z:
 for n in z.namelist():
  if n.startswith(('assets/film/','assets/dcp/')) and not n.endswith('/'):
   p=base/'data'/n[7:]
   p.parent.mkdir(parents=True,exist_ok=True)
   p.write_bytes(z.read(n))
