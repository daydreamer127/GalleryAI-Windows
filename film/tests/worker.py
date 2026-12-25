"""Exercise the same JVM across real look changes and a recoverable error."""
import subprocess,struct,time,statistics,array,math
from pathlib import Path
p=subprocess.Popen(['java','-Xmx4g','-jar','film.jar','worker'],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
def field(b):return struct.pack('>I',len(b))+b
def job(e,s,w=64,h=48,target=b'',fp=True):
 hdr=f'{e}\n{s}\n\n{w},{h},1,1,1,-0.935,1,1,0,0,0,0,{int(fp)}'.encode()
 row=b''.join(struct.pack('<HHH',x*65535//w,x*50500//w,x*45000//w)for x in range(w))
 payload=field(hdr)+field(b'')+field(target)+row*h
 start=time.perf_counter()
 p.stdin.write(field(payload));p.stdin.flush()
 n,=struct.unpack('>i',p.stdout.read(4))
 data=p.stdout.read(abs(n))
 if n<0:raise ValueError(data.decode())
 assert n==len(data)==w*h*(12 if fp else 4)
 if fp:
  rgb=array.array('f',data)
  assert all(map(math.isfinite,rgb[:w*3])) and max(rgb)>0
 return data,round(1000*(time.perf_counter()-start))
try:
 print("Cold",job('arri_logc3','standard')[1])
 try:job('bad','bad');raise AssertionError('missing error')
 except ValueError:pass
 for w,h in [(64,48),(640,480)]:
  print('Median',w,statistics.median(job('arri_logc3','standard',w,h,fp=False)[1] for i in range(5)))
 a=job('hasselblad_x2d','standard')[0]
 b=job('hasselblad_x2d','standard',target=Path('data/dcp/xiaomi14u_wide.dcp').read_bytes())[0]
 assert a!=b and a==job('hasselblad_x2d','standard')[0]
 print('profile isolation OK')
 rows=subprocess.check_output(['java','-jar','film.jar','catalog']).decode().splitlines()
 counts={}
 for line in rows:
  if line.count('\t')!=4:continue
  e,_,s,*_=line.split('\t')
  if e=='leica_llog' and not Path('data/film/llog/'+s+'.bin').exists():continue
  if e.startswith(('leica_m','fuji_')):
   # Calibration fixtures exercise the mapping, not a camera color match.
   first=Path('data/dcp/xiaomi14u_wide.dcp').read_bytes()
   second=Path('data/dcp/oppo_x9u_wide.dcp').read_bytes()
   if e.startswith('fuji_') and Path('data/film/x100vi_'+s+'.bin').read_bytes()[8:12]==bytes([1,0,0,0]):
    job(e,s)
   else:
    try:job(e,s);raise AssertionError('missing DCP accepted')
    except ValueError as err:assert 'DCP' in str(err)
   data,ms=job(e,s,target=first)
   if s in ('standard','provia'):
    assert data!=job(e,s,target=second)[0]
    assert data==job(e,s,target=first)[0]
  else:data,ms=job(e,s)
  counts[e]=counts.get(e,0)+1
  print(e,s,ms)
 print(sum(counts.values()),'float outputs')
 # JTL runs separately. L-Log depends on optional local files.
 assert counts.pop('leica_llog',0)==sum(Path('data/film/llog/'+line.split('\t')[2]+'.bin').is_file()
                                         for line in rows if line.startswith('leica_llog\t'))
 assert counts==dict(arri_logc3=88,fotufilm=44,fuji_x100vi=20,hasselblad_x2d=6,
                     leica_m10r=1,leica_m240p=3,leica_m9=1,oppo_x9u_master=3),counts
finally:
 p.stdin.close()
 p.wait(timeout=10)
