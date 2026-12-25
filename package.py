from pathlib import Path
import sys,zipfile,hashlib
root,apk,out=map(Path,sys.argv[1:4])
adobe='--adobe' in sys.argv
full='--jtl' in sys.argv
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
assert sha(apk)=='25887e4526119cea0bec8d0c80c0b7c5f9ccea4d0c21532d553878c2eeb11534'
z=zipfile.ZipFile(apk)
assets=[n for n in z.namelist() if n.startswith('assets/film/arri/')]
assert len(assets)==89 and sum('/look_' in n for n in assets)==87
if adobe:assets.append('assets/film/anycam/hasselblad_x2d_adobe.dcp')
files={'film/data/'+n[7:]:z.read(n) for n in assets}
desc='本包已含 GalleryAI 6.0 vc302 的 ARRI SDR 显示 LUT、87 个 Look 和索引。见 film/GalleryAI-NOTICE 第五节。'
desc+=('已含哈苏 X2D Adobe Standard 目标 DCP，版权归 Adobe，见第六节。' if adobe else '不含 Adobe DCP，哈苏需自行导入目标配置。')
desc+='不含 Leica L-Log LUT。'
with zipfile.ZipFile(out,'w',zipfile.ZIP_DEFLATED,compresslevel=6) as dst:
 def put(n,b):
  i=zipfile.ZipInfo('GalleryAI/'+n,(2026,12,25,0,0,0))
  dst.writestr(i,b,compress_type=zipfile.ZIP_DEFLATED,compresslevel=6)
 for p in sorted(root.rglob('*')):
  n=p.relative_to(root).as_posix()
  if n.startswith('.git/') or not p.is_file() or (not full and n.startswith('JTL-1.3.4/')):continue
  b=p.read_bytes()
  if n in ('NOTICE.md','film/NOTICE.md','README.md','发行说明.txt'):
   s=b.decode('utf-8-sig')
   if n=='发行说明.txt':
    s=s.replace('哈苏和 OPPO 需目标 DCP，ARRI 和 L-Log 需相应 LUT。',desc).replace('已获授权的 GalleryAI 6.0 vc302 APK 可用 Python 3.11+ 导入 ARRI、哈苏及 OPPO 文件。','可使用获授权的 Android 6.0 vc302 APK 和 Python 3.11+ 补充缺失配置。')
    if not full:s=s.replace('、JTL 1.3.4 和','和').replace('仅 JTL 可在未导入 DCP 时显影。','基础版未附带 JTL。仅单独安装的 JTL 可在未导入 DCP 时显影。').replace('详见 JTL-1.3.4/LICENSE.md','详见 JTL 上游 LICENSE.md')
   elif n=='README.md':s=desc+'\n\n'+s.replace('哈苏及 OPPO 需要匹配的目标 DCP，ARRI 与 L-Log 需要自备 LUT。','哈苏及 OPPO 需要匹配的目标 DCP，L-Log 需要自备 LUT。')
   else:s=s.replace('不含 Adobe DCP、GalleryAI APK、ARRI 或 Leica 厂商 LUT。',desc)
   b=s.encode('utf-8-sig' if n=='发行说明.txt' else 'utf-8')
  put(n,b)
 for n,b in sorted(files.items()):put(n,b)
 put('CAMERA-SHA256SUMS.txt',''.join(hashlib.sha256(b).hexdigest()+'  '+n+'\n' for n,b in sorted(files.items())).encode())
with zipfile.ZipFile(out) as q:
 assert q.testzip() is None
 for n,b in files.items():assert q.read('GalleryAI/'+n)==b
 assert any('JTL-1.3.4/' in n for n in q.namelist())==full
 assert sum(n.endswith('.dcp') for n in q.namelist())==int(adobe)
 assert 'GalleryAI/GalleryAI.exe' in q.namelist() and 'GalleryAI/film/film.jar' in q.namelist()
print(sha(out),out.name)
