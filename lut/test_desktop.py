"""Run with python lut/test_desktop.py CLASSPATH [path-to-nima.onnx]."""
from pathlib import Path
import sys, struct, subprocess, tempfile

def field(text):
    encoded = str(text).encode()
    return struct.pack('>I', len(encoded)) + encoded

def run(files, portrait=False, amount=None, model=None):
    rgb = bytes(c for y in range(128) for x in range(128) for c in (x+60,y+40,x//2+y//2+55))
    packet = struct.pack('>IIIf',128,128,int(portrait),0.08 if portrait else 0.)+rgb
    packet += struct.pack('>I',len(files))+b''.join(map(field, files))
    packet += struct.pack('>I',0 if amount is None else 10)
    if amount is not None:
        for i in range(10):
            packet += bytes(4)+field('PORTRAIT')+field(i)+struct.pack('>i',amount)
    cmd=['java','-Djava.io.tmpdir='+str(files[0].parent),'-Dfile.encoding=UTF-8','-cp',sys.argv[1],'com.galleryai.composition.engine.lut.DesktopKt']
    if model: cmd.append(model)
    output=subprocess.check_output(cmd,input=packet,timeout=50).decode()
    print(output)
    return [line.split('\t') for line in output.splitlines()]

with tempfile.TemporaryDirectory() as tmp:
    files=[Path(tmp)/s for s in ['自然.cube','warm.cube','invalid.cube']]
    for f, shift in zip(files,[0,.05]):
        f.write_text('LUT_3D_SIZE 2\n'+''.join(f'{r*(1-shift)+shift} {g} {b*(1-shift)}\n' for b in range(2) for g in range(2) for r in range(2)))
    files[2].write_text('bad')
    plain=run(files,True)
    assert plain[0]==['PORTRAIT','人像','false','2']
    assert len(plain)>1 and all(row[0]!='2' and row[2] for row in plain[1:])
    low=run(files[:1],True,15)
    high=run(files[:1],True,75)
    assert int(low[1][1])<int(high[1][1])
    assert len(run(files[2:]))==1
    assert run(files,model=str(Path(tmp)/"missing.onnx"))[0][2]=="false"
    for bad in ["LUT_1D_SIZE 2", "LUT_3D_SIZE 2\n0 NaN 0", "LUT_3D_SIZE 2\n" + "0 0 0\n"*9]:
        files[2].write_text(bad)
        assert len(run(files[2:]))==1
    if len(sys.argv)>2:
        assert run(files,model=sys.argv[2])[0][2]=='true'
