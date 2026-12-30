# Install the optional standalone filter locally from the matching release.
param([switch]$Cpu)
$ErrorActionPreference = 'Stop'
if (!(Test-Path "$PSScriptRoot/GuangyuPhoto.exe")) { throw 'Run from the extracted Windows release.' }
if (Test-Path "$PSScriptRoot/optics") { throw 'Use a clean installation; existing optics was not changed.' }
Get-Command git,py -ErrorAction Stop | Out-Null
& py -3.12 --version
if ($LASTEXITCODE) { throw 'Python 3.12 is required' }
$work = Join-Path $PSScriptRoot ("AnyCam-setup-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $helpers = Join-Path $work 'build'
    Copy-Item "$PSScriptRoot/anycam-setup" $helpers -Recurse
    & "$helpers/install.ps1" -App $work -Cpu:$Cpu
    if ($LASTEXITCODE) { throw 'AnyCam verification failed' }
    Move-Item "$work/optics" "$PSScriptRoot/optics"
} finally {
    Remove-Item -LiteralPath $work -Force -Recurse
}
