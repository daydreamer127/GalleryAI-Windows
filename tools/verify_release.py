"""Check the actual v1.2 x64 portable ZIP, including embedded DCP bytes."""
import hashlib
import json
from pathlib import Path
import sys
from zipfile import ZipFile
import struct

repo = Path(__file__).resolve().parents[1]
with ZipFile(sys.argv[1]) as z:
    bad = z.testzip()
    if bad:
        raise ValueError(bad)
    names = z.namelist()
    if len(names) != len(set(n.casefold() for n in names)):
        raise ValueError("Duplicate Windows path")
    for n in names:
        if n.lower().endswith(".dcp"):
            raise ValueError("Unexpected loose DCP: "+n)
        if n.startswith('/') or '..' in n.split('/') or '\\' in n or ':' in n:
            raise ValueError(n)
    prefix, = [n[:-len('GalleryAI.exe')] for n in names if n.endswith("GalleryAI.exe")]
    def read(name):
        b = z.read(prefix+name)
        if not b:
            raise ValueError(name)
        return b
    for name in ('GalleryAI.exe','film/raw.exe','media/onnxruntime/capi/onnxruntime.dll'):
        data = read(name)
        offset, = struct.unpack_from('<I',data,60)
        if data[:2]!=b'MZ' or data[offset:offset+6]!=b'PE\0\0\x64\x86':
            raise ValueError(name)
    for name in ('mobilenet','nima','u2netp','gaic_mobilenetv2'):
        print(name,hashlib.sha256(read('film/'+name+'.onnx')).hexdigest())
    for name in ['NOTICE.md','LICENSE','RELEASE-1.2.0.md','film/raw-source.zip','Install-AnyCam.ps1',
                 'anycam-setup/install.ps1','media/python312.dll','licenses/ai/GAIC-MIT.txt']:
        read(name)
    exe = read('GalleryAI.exe')
    if '1.2.0'.encode('utf-16le') not in exe:
        raise ValueError('Missing v1.2.0 resource')
    for ident, (name,digest) in json.loads((repo/'tools/targets.json').read_text()).items():
        profile = (repo/'native/targets'/(ident+'.dcp')).read_bytes()
        if hashlib.sha256(profile).hexdigest()!=digest or profile not in exe:
            raise ValueError(name)
        print('Embedded',name)
    print('Portable archive verified',len(names))
