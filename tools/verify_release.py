"""Check the actual v1.4.2 x64 portable ZIP, including embedded DCP bytes."""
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
    prefix, = [n[:-len('GuangyuPhoto.exe')] for n in names if n.endswith("GuangyuPhoto.exe")]
    def read(name):
        b = z.read(prefix+name)
        if not b:
            raise ValueError(name)
        return b
    for name in ('GuangyuPhoto.exe','film/raw.exe','media/onnxruntime/capi/onnxruntime.dll'):
        data = read(name)
        offset, = struct.unpack_from('<I',data,60)
        if data[:2]!=b'MZ' or data[offset:offset+6]!=b'PE\0\0\x64\x86':
            raise ValueError(name)
    for name in ('mobilenet','nima','u2netp','gaic_mobilenetv2'):
        print(name,hashlib.sha256(read('film/'+name+'.onnx')).hexdigest())
    required = ['NOTICE.md','LICENSE','RELEASE-1.4.2.md','film/raw-source.zip',
                'media/python312.dll','licenses/ai/GAIC-MIT.txt']
    if prefix+'optics/runtime/python.exe' in names:
        for path in names:
            if path.lower().endswith(('.cube','.lut')) or path.lower().startswith(
                    (prefix.lower()+'film/data/film/arri/',prefix.lower()+'film/data/film/llog/')):
                raise ValueError('Unexpected vendor asset: '+path)
        if json.loads(read('optics/vendor.json')) != json.loads((repo/'optics/vendor.json').read_text()):
            raise ValueError('Wrong vendor manifest')
        required += ['optics/vendor_assets.py']
        required += ['optics/arri_assets.py','optics/test_arri_library.py','MIXED-LICENSES.md' ,'optics/LICENSE','optics/NOTICE','optics/original.zip',
                     'optics/upstream/anycam/cli.py','optics/filter.py','optics/runtime/python312._pth',
                     'optics/runtime/packages/torch/lib/torch_cpu.dll','jtl-core/worker.py',
                     'jtl-core/native-source.zip','jtl-core/unicorn-2.1.4.tar.gz']
        for line in (repo/'jtl/upstream.sha256').read_text().splitlines():
            digest, path = line.split('  ',1)
            base = 'jtl-core/' if path.startswith('notices/') or path=='LICENSE.md' else 'jtl-core/core/'
            if hashlib.sha256(read(base+path)).hexdigest()!=digest:
                raise ValueError(path)
    else:
        required += ['Install-AnyCam.ps1','anycam-setup/install.ps1']
    for name in required:
        read(name)
    exe = read('GuangyuPhoto.exe')
    catalog = (repo/'native/data/film.json').read_bytes()
    if catalog not in exe:
        raise ValueError('Executable does not contain the current style catalog')
    if '1.4.2'.encode('utf-16le') not in exe:
        raise ValueError('Missing v1.4.2 resource')
    for ident, (name,digest) in json.loads((repo/'tools/targets.json').read_text()).items():
        profile = (repo/'native/targets'/(ident+'.dcp')).read_bytes()
        if hashlib.sha256(profile).hexdigest()!=digest or profile not in exe:
            raise ValueError(name)
        print('Embedded',name)
    if 'Guangyu photo'.encode('utf-16le') not in exe:
        raise ValueError('Missing product name')
    if any(n.lower().endswith(('.jar','.apk','.class','/galleryai.exe','/wry.txt')) or
           '/kotlin/' in ('/'+n).lower() for n in names):
        raise ValueError('Legacy package file')
    print('Portable archive verified',len(names))
