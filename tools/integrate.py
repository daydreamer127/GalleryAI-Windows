# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
"""Assemble separate AnyCam and JTL processes next to a fresh desktop build."""
import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import zipfile

ROOT = Path(__file__).resolve().parents[1]
CAM = '977548dbe01ffbbad94c540d56778c16dd466b87'
JTL = '1f1541dd6b8abda0b05c9e96d9f05bc06cb866f7'

def archive(repo, rev, dest, *paths):
    with dest.open('wb') as stream:
        subprocess.run(['git','-C',repo,'archive','--format=zip',rev,*paths],stdout=stream,check=True)

def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ('app','anycam','jtl','python_zip','packages','unicorn_source'):
        p.add_argument(key,type=Path)
    a = p.parse_args()
    app = a.app.resolve()
    if not (app/'jtl-core/worker.py').is_file() or not (app/'GuangyuPhoto.exe').is_file():
        p.error('Stage the desktop and jtl/install.py first')
    if hashlib.sha256(a.python_zip.read_bytes()).hexdigest() != '4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3':
        p.error('Expected CPython 3.12.10 embedded x64')
    if hashlib.sha256(a.unicorn_source.read_bytes()).hexdigest() != 'ea8863f095a0136388694e5a6063afd9bb7650e30243dd6251af59c5ce5601f4':
        p.error('Expected Unicorn 2.1.4 source tarball')
    shutil.copy2(a.unicorn_source, app/'jtl-core/unicorn-2.1.4.tar.gz')
    shutil.copy2(ROOT/'MIXED-LICENSES.md',app)
    engine = app/'optics'
    engine.mkdir()
    rt = engine/'runtime'
    with zipfile.ZipFile(a.python_zip) as z:
        z.extractall(rt)
    # No C++ SDK, build archives, host scripts, local file URLs or FFmpeg video plugin.
    shutil.copytree(a.packages,rt/'packages',ignore=shutil.ignore_patterns(
        'bin','__pycache__','*.lib','*.pdb','direct_url.json','opencv_videoio_ffmpeg*.dll'))
    shutil.rmtree(rt/'packages/torch/include')
    (rt/'python312._pth').write_text('python312.zip\n.\npackages\n../upstream\n..\n',encoding='ascii')
    for name in ('LICENSE','NOTICE','filter.py','render.py','arri_p3.py','arri_assets.py','vendor_assets.py','vendor.json','pipeline.py',
                 'profiles.py','calibration.py','parameters.json','test_render.py','test_arri_library.py','test_transport.py','z8.json','windows-cpu.txt'):
        shutil.copy2(ROOT/'optics'/name,engine)
    archive(a.anycam,CAM,engine/'original.zip')
    with zipfile.ZipFile(engine/'original.zip') as z:
        z.extractall(engine/'upstream')
    subprocess.run([sys.executable,'-B',engine/'calibration.py',engine/'upstream'],check=True)
    (engine/'CHANGES.txt').write_text('Guangyu photo 1.4.2. Modified AnyCam '+CAM+
        ' for target selection, proxy RGB, memory use, LUT validation, film cache recovery and display conversion via calibration.py and pipeline.py. See LICENSE and NOTICE.\n')
    archive(a.jtl,JTL,app/'jtl-core/native-source.zip','assets/darkroom-src','assets/edge-src',
            'assets/raw-core-src','assets/rt-highlights-src','tools','SOURCE_BUILD.md','LICENSE.md','notices','assets/m10r/README.md')
    shutil.copy2(ROOT/'jtl/smoke.py',app/'jtl-core')
    for f in app.rglob('*'):
        if f.suffix.lower() in {'.dcp','.apk','.jar','.cube','.lut'} or f.is_symlink() or (
                f.is_file() and f.relative_to(app).as_posix().lower().startswith(
                    ('film/data/film/arri/','film/data/film/llog/'))):
            raise ValueError(f)
if __name__ == '__main__':
    main()
