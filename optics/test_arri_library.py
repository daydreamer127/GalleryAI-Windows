# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
"""Run with the patched AnyCam runtime: test_arri_library.py film/data source.dcp"""
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
import numpy as np
import torch
from arri_assets import display_file, look_file, DISPLAYS
from render import develop
import vendor_assets
import json

def check_paths():
    with TemporaryDirectory() as tmp:
        root = Path(tmp)
        old = root/'look_3110.bin'
        old.write_bytes(b'old')
        assert look_file(root,'3110')==old
        folder=root/'LookLibrary'
        folder.mkdir()
        cube=folder/'3110_Film A.CUBE'
        cube.write_bytes(b'new')
        assert look_file(root,'3110')==cube
        (folder/'3110 duplicate.cube').write_bytes(b'new')
        try:
            look_file(root,'3110')
        except ValueError as exc:
            assert '重复' in str(exc)
        else:
            raise AssertionError('ambiguous look')
        os.environ['ANYCAM_ARRI_DIR']=tmp
        try:
            (folder/'3110 duplicate.cube').unlink()
            assert look_file(root/'other','3110')==cube
            for key,filename in DISPLAYS.items():
                try:
                    display_file(root,key)
                except ValueError as exc:
                    assert filename in str(exc)
                else:
                    raise AssertionError('expected missing display')
        finally:
            os.environ.pop('ANYCAM_ARRI_DIR',None)

def verify(assets, source):
    root=assets/'film/arri'
    packs=json.loads(Path(__file__).with_name('vendor.json').read_text('utf8'))
    codes=sorted(Path(key).name[:4] for pack in packs for key,_ in pack['files'].values() if key.startswith('arri/LookLibrary/'))
    assert len(codes)==len(set(codes))==87
    h,w=21,31
    sensor=np.random.default_rng(9).integers(100,64000,(h,w,3),dtype='<u2')
    for code in ['standard',*codes]:
        req=dict(path='sample.dng',src=str(source),assets=str(assets),w=w,h=h,
                 wb=[2,1,1.6],head=1,bias=0,srgb_input=False,engine='arri_logc3',look=code)
        for mode in ('classic','natural','hdr'):
            req.update(settings=dict(backend='cpu',arri_display=mode),wide=mode!='classic',hdr=mode=='hdr')
            out=develop(req,sensor)
            if mode=='hdr':
                out,gain=out
                assert gain.shape==(h//2,w//2,3)
                np.testing.assert_array_equal(out,natural)
            if mode=='natural':
                natural=out
            assert out.shape==sensor.shape and out.dtype==np.uint16 and np.ptp(out)>0, (code,mode)
    print('88 styles x 3 modes passed, SDR and HDR base planes match')

if __name__=='__main__':
    os.environ.pop('ANYCAM_ARRI_DIR',None)
    cache=vendor_assets.CACHE
    with TemporaryDirectory() as empty:
        vendor_assets.CACHE=Path(empty)
        check_paths()
    vendor_assets.CACHE=cache
    with torch.inference_mode():
        verify(*(Path(s).resolve() for s in sys.argv[1:]))
