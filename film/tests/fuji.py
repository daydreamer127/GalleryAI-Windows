"""Run in a film directory with Android X100VI assets and two DCP fixtures."""
import json,struct,subprocess,sys
from pathlib import Path
def field(b):return struct.pack('>I',len(b))+b
def render(p,style,target=b''):
    header=f'fuji_x100vi\n{style}\n\n64,48,2,1,1.45,0,1,0,0,0,0,0,1'.encode()
    source=Path('data/dcp/xiaomi14u_wide.dcp').read_bytes()
    pixels=b''.join(struct.pack('<HHH',x*930,y*1200,500*(x+y)) for y in range(48) for x in range(64))
    p.stdin.write(field(field(header)+field(source)+field(target)+pixels))
    p.stdin.flush()
    n,=struct.unpack('>i',p.stdout.read(4))
    data=p.stdout.read(abs(n))
    assert n==64*48*12 and len(data)==n,data[:160]
    return data
def worker(path):
    return subprocess.Popen(['java','-jar',path,'worker'],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
p=worker(sys.argv[1])
ref=worker(sys.argv[2]) if len(sys.argv)>2 else None
try:
    looks=json.loads((Path(__file__).resolve().parents[2]/'src/film.json').read_text())['engines']['fuji_x100vi']['looks']
    assert len(looks)==20
    for row in looks:
        style=row['id']
        a=render(p,style)
        if ref:assert a==render(ref,style),style
        if style=='provia':
            b=render(p,style,Path('data/dcp/oppo_x9u_wide.dcp').read_bytes())
            assert a!=b and render(p,style)==a
        print(style,'OK')
finally:
    for w in [p,ref]:
        if w:w.stdin.close();w.wait(timeout=10)
