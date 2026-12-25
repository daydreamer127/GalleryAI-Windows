from pathlib import Path
import subprocess,struct,hashlib,sys,concurrent.futures
def jar(*args,packet=None):
 return subprocess.run(['java','-jar','film.jar',*args],input=packet,capture_output=True,timeout=90)
rows=[r.split('\t')[:3] for r in jar('catalog').stdout.decode().splitlines() if r.count('\t')==4]
rows=[r for r in rows if r[0]!="leica_llog" or __import__("pathlib").Path("data/film/llog/"+r[2]+".bin").is_file()]
assert len(rows)>=166
def test(r):
 e,_,s=r
 hdr=f'{e}\n{s}\n\n64,48,1,1,1,-0.935,1,0,0,0'.encode()
 pixels=b''.join(struct.pack('<HHH',x*1024,y*1350,(x+y)*560) for y in range(48) for x in range(64))
 target=Path("data/dcp/xiaomi14u_wide.dcp").read_bytes() if e.startswith(("fuji_","leica_m")) else b""
 res=jar(packet=struct.pack('>I',len(hdr))+hdr+bytes(4)+struct.pack('>I',len(target))+target+pixels)
 ok=len(res.stdout)==64*48*4 and len(set(res.stdout))>20
 print(e,s,hashlib.sha256(res.stdout).hexdigest()[:12] if ok else 'ERROR '+res.stderr.decode()[:350],flush=True)
 return ok
with concurrent.futures.ThreadPoolExecutor(3) as pool:
 assert all(list(pool.map(test,rows)))
