"""Fetch Leica public Rec.709 conversions and call GalleryAI's original converter."""
import tempfile,hashlib,sys,subprocess,zipfile,urllib.request
from pathlib import Path
base=Path(__file__).resolve().parent
files=[
 ('pm-28364-Leica-Pure','pure','Leica Pure/Leica_Pure_Rec2020_LLog_to_Rec709_Gamma24_65.cube','c989359a6e0d04de81371a844856329581516ff6d8a0fd96ba85242efbe592d8'),
 ('pm-28363-Leica-Cine','cine','Leica Cine/Leica_Cine_Rec2020_LLog_to_Rec709_Gamma24_65_.cube','7b92706701c5f25e5d23049f6c07aa264e691fd715942d4ef2d7499ecbbc64a6'),
 ('pm-14626-Leica-Look-Up-Tables--Legacy-','classic','Leica SL2-S - Leica Look Up Tables (LUT)/Classic/Classic_Rec709.cube','d1b51f98d45cce403b26888b586af42c7ae421840ce9c768ed841228678b5863')]
with tempfile.TemporaryDirectory() as tmp:
 for name,style,entry,digest in files:
  archive=Path(sys.argv[1] if len(sys.argv)>1 else tmp)/(name+'.zip')
  if not archive.exists():urllib.request.urlretrieve('https://leica-camera.com/sites/default/files/'+archive.name,archive)
  if hashlib.sha256(archive.read_bytes()).hexdigest()!=digest:raise ValueError(name)
  with zipfile.ZipFile(archive) as z:(Path(tmp)/(style+'.cube')).write_bytes(z.read(entry))
 subprocess.run([sys.executable,str(base/'tools/llog/convert_luts.py'),'--src',tmp,'--out',str(base/'data/film/llog'),'--dtype','float32'],check=True)
