# SPDX-License-Identifier: LicenseRef-PerryLink-GPLNC-1.0
# No Claude. Local build only.
param([Parameter(Mandatory=$true)][string]$App, [switch]$Cpu)
$ErrorActionPreference = 'Stop'
$dir = Join-Path (Resolve-Path $App).Path 'optics'
if (Test-Path $dir) { throw "Use a fresh optics directory" }
$rev = '977548dbe01ffbbad94c540d56778c16dd466b87'
$repo = Join-Path $dir 'upstream'
$rt = Join-Path $dir 'runtime'
function Check-Exit { if ($LASTEXITCODE -ne 0) { throw "AnyCam setup failed ($LASTEXITCODE)" } }
git clone --no-checkout https://github.com/benbaobaoshigemi/AnyCam.git $repo
Check-Exit
git -C $repo checkout --detach $rev
Check-Exit
$zip = Join-Path $dir 'python.zip'
Invoke-WebRequest -UseBasicParsing 'https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip' -OutFile $zip
if ((Get-FileHash $zip).Hash -ne '4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3') { throw "Python archive mismatch" }
Expand-Archive $zip -DestinationPath $rt
$index = if ($Cpu) { 'cpu' } else { 'cu128' }
py -3.12 -m pip install --target "$rt/torchlibs" --only-binary=:all: --index-url "https://download.pytorch.org/whl/$index" torch==2.7.1
Check-Exit
py -3.12 -m pip install --target "$rt/packages" --only-binary=:all: numpy==2.2.6 rawpy tifffile Pillow threadpoolctl opencv-python-headless==4.11.0.86
Check-Exit
@('python312.zip','.','torchlibs','packages','../upstream','..') | Set-Content "$rt/python312._pth" -Encoding ASCII
foreach ($file in @('LICENSE','NOTICE','filter.py','render.py','arri_p3.py','arri_assets.py','vendor_assets.py','vendor.json','pipeline.py','profiles.py','calibration.py','parameters.json','test_render.py','test_arri_library.py','test_transport.py','z8.json')) {
    Copy-Item "$PSScriptRoot/$file" $dir
}
& "$rt/python.exe" -I -B "$dir/calibration.py" $repo
Check-Exit
& "$rt/python.exe" -I -B "$dir/test_render.py"
Check-Exit
