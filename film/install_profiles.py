"""Install local targets without downloading or extracting an APK."""
from pathlib import Path
import shutil
import sys

base = Path(__file__).resolve().parent
destination = Path(sys.argv[1])
data = base / "data"
sys.path.insert(0, str(base.parent / "optics"))
from profiles import install, install_targets
install(data, destination)
install_targets(data, destination)
for name in ("LEICA M10-R Adobe Standard.dcp",
             "LEICA M (Typ 240) Adobe Standard.dcp", "M9 Digital Camera Adobe Standard.dcp",
             "Fujifilm X100VI Adobe Standard.dcp"):
    candidates = [data/"calibration"/name, data/"dcp"/name]
    for src in candidates:
        if src.is_file():
            (destination/"calibration").mkdir(exist_ok=True, parents=True)
            shutil.copyfile(src, destination/"calibration"/name)
            break
