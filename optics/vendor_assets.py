"""First-run cache. Uses only the bundled standard library, never loads photo data."""
import hashlib
import json
import os
from pathlib import Path
import re
import tempfile
import urllib.request
from zipfile import ZipFile

CACHE = Path(os.environ.get('LOCALAPPDATA') or Path.home())/'GuangyuPhoto'/'Resources'
LOCAL = Path(__file__).resolve().parents[1]/'film/data/film'


def roots(local, engine):
    yield Path(local)
    yield CACHE/engine
    extra = os.environ.get('ANYCAM_' + engine.upper() + '_DIR')
    if extra:
        yield Path(extra)


def leica(local, style, custom=None):
    if custom:
        if Path(custom).is_file():
            return Path(custom)
        raise ValueError('L-Log 自定义文件已移动，请重新关联 ' + str(custom))
    if not re.fullmatch(r'[a-zA-Z0-9_ -]+', style):
        raise ValueError('无效 L-Log 风格')
    for root in roots(local, 'llog'):
        if not root.is_dir():
            continue
        files = {f.name.lower(): f for f in root.iterdir() if f.is_file() and f.stat().st_size}
        for size in ('65','33'):
            for name in (f'llog_{style}_{size}.cube',
                         f'leica_{style}_rec2020_llog_to_rec709_gamma24_{size}.cube',
                         f'leica_{style}_rec2020_llog_to_rec709_gamma24_{size}_.cube'):
                if name in files:
                    return files[name]
        for name in (style+'.cube',style+'_rec709.cube',style+'.bin'):
            if name in files:
                return files[name]
    raise ValueError(f'缺少 Leica L-Log {style}，请检查下载或手动关联 CUBE')


def valid(path, digest):
    return (path.is_file() and path.stat().st_size <= 16_000_000
            and hashlib.sha256(path.read_bytes()).hexdigest() == digest)


def install(pack):
    missing = {n: (CACHE/key, digest) for n,(key,digest) in pack['files'].items()
               if not valid(LOCAL/key,digest) and not valid(CACHE/key,digest)}
    if not missing:
        return
    with tempfile.TemporaryFile(dir=CACHE) as tmp:
        sha = hashlib.sha256()
        with urllib.request.urlopen(pack['url'],timeout=40) as response:
            if response.geturl().split(':')[0] != 'https':
                raise ValueError('HTTPS required')
            while chunk := response.read(262144):
                if tmp.tell()+len(chunk)>80_000_000:
                    raise ValueError('archive too large')
                sha.update(chunk)
                tmp.write(chunk)
        if sha.hexdigest()!=pack['sha']:
            raise ValueError('archive checksum mismatch')
        with ZipFile(tmp) as z:
            for member,(dest,digest) in missing.items():
                if z.getinfo(member).file_size>16_000_000:
                    raise ValueError(member)
                data=z.read(member)
                if hashlib.sha256(data).hexdigest()!=digest:
                    raise ValueError(member)
                dest.parent.mkdir(parents=True,exist_ok=True)
                with tempfile.NamedTemporaryFile(dir=dest.parent,delete=False) as out:
                    pending=Path(out.name)
                    out.write(data)
                try:
                    pending.replace(dest)
                finally:
                    pending.unlink(missing_ok=True)


if __name__=='__main__':
    CACHE.mkdir(parents=True,exist_ok=True)
    errors=[]
    for pack in json.loads(Path(__file__).with_name('vendor.json').read_text('utf8')):
        try:
            install(pack)
        except Exception as exc:
            errors.append(f"{next(iter(pack['files']))}: {exc}")
    (CACHE/'download.log').write_text('\n'.join(errors),encoding='utf8')
    raise SystemExit(int(bool(errors)))
