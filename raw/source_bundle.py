"""Package only the standalone decoder and its complete rebuild inputs."""
from pathlib import Path
import sys
from zipfile import ZIP_STORED, ZipFile

ROOT = Path(__file__).resolve().parents[1]
FILES = (
    "LICENSE", "raw/README.md", "raw/source_bundle.py", "raw/build.py",
    "raw/decoder.cpp", "raw/opcode2.hpp", "raw/test_sensor.py",
    "raw/LibRaw-source.zip", "raw/zlib-source.zip", "raw/jpegsrc.v9f.tar.gz",
    "licenses/LibRaw-copyright.txt", "licenses/LibRaw-LGPL.txt",
    "licenses/zlib.txt", "licenses/IJG.txt",
)


def package(path):
    with ZipFile(path, "x", compression=ZIP_STORED) as archive:
        for name in FILES:
            source = ROOT/name
            if source.resolve() != source or not source.is_file():
                raise ValueError(name)
            archive.write(source, name)
    with ZipFile(path) as archive:
        if archive.namelist() != list(FILES) or archive.testzip():
            raise ValueError("RAW source archive verification failed")


if __name__ == "__main__":
    package(sys.argv[1])
