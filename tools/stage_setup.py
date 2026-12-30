"""Ship local setup scripts and notices only, never an installed engine tree."""
from pathlib import Path
from shutil import copy2
import sys

here = Path(__file__).resolve().parents[1]
dest = Path(sys.argv[1])
copy2(here/'Install-AnyCam.ps1', dest)
setup = dest/'anycam-setup'
setup.mkdir(exist_ok=True)
for name in ('LICENSE','NOTICE','install.ps1','filter.py','render.py','arri_p3.py','arri_assets.py','vendor_assets.py','vendor.json','pipeline.py',
             'profiles.py','calibration.py','parameters.json','test_render.py','test_arri_library.py','test_transport.py','z8.json'):
    copy2(here/'optics'/name,setup)
