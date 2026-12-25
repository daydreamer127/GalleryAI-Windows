"""Install unchanged AnyCam v2 data. The renderer reads calibration from the selected DCP."""
from pathlib import Path
import shutil
import sys

source = Path(__file__).resolve().parent.parent / "bundled"
shutil.copytree(source, Path(sys.argv[1]), dirs_exist_ok=True)
