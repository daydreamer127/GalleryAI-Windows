# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
"""Shared by GPUI's resource check and the AnyCam worker. No torch import."""
from vendor_assets import roots as asset_roots, leica
import re
import sys
from pathlib import Path

DISPLAYS = {
    "sdr": "ARRI_LogC3-to-Gamma24_Rec709_D65-Classic_33.cube",
    "hdr": "ARRI_LogC3-to-St2084_2K_P3-D65_DW203_v2_65.cube",
}


def roots(root):
    return asset_roots(root, 'arri')


def usable(path):
    return path.is_file() and path.stat().st_size > 0


def display_file(root, display):
    filename = DISPLAYS[display]
    for base in roots(root):
        cube = base / 'LUTs' / filename
        if usable(cube):
            return cube
        if display == 'sdr' and usable(base / 'display_sdr.bin'):
            return base / 'display_sdr.bin'
    size = '65³' if display == 'hdr' else '33³'
    raise ValueError(f'缺少 ARRI {size} 显示 LUT，请恢复 film/data/film/arri/LUTs/' + filename)


def look_file(root, code):
    if not re.fullmatch(r'[0-9]{4}', code):
        raise ValueError('无效的 ARRI Look 编号')
    pattern = re.compile(re.escape(code) + r'(?:[ _-].*)?\.cube', re.I)
    for base in roots(root):
        folder = base / 'LookLibrary'
        if folder.is_dir():
            hits = [p for p in folder.iterdir() if pattern.fullmatch(p.name) and usable(p)]
            if len(hits) > 1:
                raise ValueError(f'ARRI Look {code} 重复，请在 {folder} 只保留一个匹配文件')
            if hits:
                return hits[0]
        legacy = base / f'look_{code}.bin'
        if usable(legacy):
            return legacy
    raise ValueError(f'缺少 ARRI Look {code}，请恢复 film/data/film/arri/LookLibrary 中的对应文件')


if __name__ == '__main__':
    try:
        _, command, root, code, display = sys.argv
        if command == 'llog':
            leica(Path(root), code)
            sys.exit(0)
        if command != 'check':
            raise ValueError('Expected check')
        display_file(root, display)
        if code != 'standard':
            look_file(root, code)
    except (OSError, ValueError) as exc:
        sys.exit(str(exc))
