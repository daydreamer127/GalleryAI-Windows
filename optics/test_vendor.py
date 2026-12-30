"""Offline tests. Run from the source tree with python -B optics/test_vendor.py."""
import hashlib
import io
import json
from pathlib import Path
import tempfile
from unittest.mock import patch
from zipfile import ZipFile
import vendor_assets as v

def test_cache():
    with tempfile.TemporaryDirectory() as d:
        root=Path(d)
        dest=root/'llog/pure.cube'
        data=b'example'
        archive=io.BytesIO()
        with ZipFile(archive,'w') as z:
            z.writestr('pure.cube',data)
            z.writestr('../ignored',b'untrusted')
        digest=hashlib.sha256(archive.getvalue()).hexdigest()
        entry=['llog/pure.cube',hashlib.sha256(data).hexdigest()]
        pack=dict(url='https://example.invalid',sha=digest,files={'pure.cube':entry})
        def fetch(*args,**kwargs):
            response=io.BytesIO(archive.getvalue())
            response.geturl=lambda:pack['url']
            return response
        with patch.object(v,'CACHE',root), patch.object(v,'LOCAL',root/'local'), patch.object(
                v.urllib.request,'urlopen',side_effect=fetch) as request:
            v.install(pack)
            v.install(pack)
            assert request.call_count==1 and dest.read_bytes()==data and not (root/'ignored').exists()
            assert v.leica(root/'local','pure')==dest
            dest.write_bytes(b'corrupt')
            try:
                v.install(dict(pack,sha='bad'))
            except ValueError:
                assert dest.read_bytes()==b'corrupt'
            else:
                raise AssertionError('bad digest accepted')
            v.install(pack)
            assert dest.read_bytes()==data
            local=root/'local'
            local.mkdir()
            (local/'pure.bin').write_bytes(b'legacy')
            cube=local/'Leica_Pure_Rec2020_LLog_to_Rec709_Gamma24_65.CUBE'
            cube.write_bytes(data)
            assert v.leica(local,'pure')==cube
            assert v.leica(local,'pure',dest)==dest

if __name__=='__main__':
    test_cache()
    packs=json.loads(Path(v.__file__).with_name('vendor.json').read_text())
    assert len({k for p in packs for k,h in p['files'].values()})==92
    print('Cache, integrity, repair, manual overrides and 92 manifest entries OK')
