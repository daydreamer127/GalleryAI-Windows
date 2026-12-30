"""Import the ARRI LogC3 v1.2.1 65-point PQ display LUT locally."""
import argparse
import hashlib
from pathlib import Path
import tempfile
import urllib.request
import zipfile

NAME = "ARRI_LogC3-to-St2084_2K_P3-D65_DW203_v2_65.cube"
SHA = "393f5a153fc6400296417a641bd6746495715031222956119aeba517d7ced48d"


def install(source, root):
    if zipfile.is_zipfile(source):
        with zipfile.ZipFile(source) as z:
            entry, = [f for f in z.infolist() if Path(f.filename).name == NAME]
            with z.open(entry) as f:
                data = f.read(9062641)
    else:
        with source.open("rb") as f:
            data = f.read(9062641)
    if hashlib.sha256(data).hexdigest() != SHA:
        raise ValueError("Expected the original ARRI LogC3 v1.2.1 " + NAME)
    dest = root / "film/arri/LUTs" / NAME
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(data)
    print("Verified", dest)


URL = ("https://arri.canto.de/direct/other/0gk2u4aiep401b1rqfgatlqn7v/"
       "79YhGj_75U5GnJMW6Q3KJn3qYe4/original?content-type=application%2Fzip"
       "&name=ARRI+-+LogC3+LUT+Package_data.zip")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    choice = parser.add_mutually_exclusive_group(required=True)
    choice.add_argument("file", nargs="?", type=Path, help="official ZIP or original 65-point cube")
    choice.add_argument("--official", action="store_true", help="fetch the package directly from ARRI")
    args = parser.parse_args()
    root = Path(__file__).resolve().parent / "data"
    if args.official:
        with tempfile.TemporaryDirectory() as tmp:
            archive = Path(tmp)/"LogC3.zip"
            urllib.request.urlretrieve(URL, archive)
            install(archive, root)
    else:
        install(args.file, root)
