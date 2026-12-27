# Windows PowerShell 5.1 or PowerShell 7. Run from the GalleryAI directory.
[CmdletBinding()]
param([string]$Zip)
$ErrorActionPreference = 'Stop'
if (-not $Zip) {
    Add-Type -AssemblyName System.Windows.Forms
    $dialog = New-Object System.Windows.Forms.OpenFileDialog
    $dialog.Title = 'Choose the original GalleryAI 1.0.0 Windows x64 full ZIP'
    $dialog.Filter = 'GalleryAI ZIP (*.zip)|*.zip'
    if ($dialog.ShowDialog() -ne 'OK') { return }
    $Zip = $dialog.FileName
}
$Zip = (Get-Item -LiteralPath $Zip).FullName
if ((Get-FileHash -LiteralPath $Zip -Algorithm SHA256).Hash -ne '374776a145369215080b384d17c28392d7d095075ef225647682ae6fb98332ab') {
    throw 'ZIP is damaged or not the official v1.0.0 full package. No changes made.'
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$id = [guid]::NewGuid().ToString('N').Substring(0,8)
$stage = Join-Path $PSScriptRoot "jt-$id"
$dest = Join-Path $PSScriptRoot 'JTL-1.3.4'
$backup = "$dest.backup-$id"
$prefix = 'GalleryAI/JTL-1.3.4/'
$archive = [IO.Compression.ZipFile]::OpenRead($Zip)
try {
    New-Item -ItemType Directory -Path $stage | Out-Null
    foreach ($entry in $archive.Entries) {
        if (!$entry.FullName.StartsWith($prefix) -or !$entry.Name) { continue }
        $path = Join-Path $stage $entry.FullName.Substring($prefix.Length)
        [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path)) | Out-Null
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$path)
        if ((Get-Item -LiteralPath $path).Length -ne $entry.Length) { throw "Incomplete file: $path" }
    }
} finally { $archive.Dispose() }
foreach ($name in 'Jiangtherapee-to-Leica-1.3.4-Windows-x64.exe','_internal/python310.dll','_internal/assets/m10r/M10R-meter.exe') {
    if (!(Test-Path -LiteralPath (Join-Path $stage $name) -PathType Leaf)) { throw "Missing: $name" }
}
if (Test-Path -LiteralPath $dest) {
    [IO.Directory]::Move($dest,$backup)
    Write-Host "Backup: $backup"
}
try { [IO.Directory]::Move($stage,$dest) }
catch {
    if ((Test-Path -LiteralPath $backup) -and !(Test-Path -LiteralPath $dest)) {
        [IO.Directory]::Move($backup,$dest)
    }
    throw
}
Write-Host "Restored: $dest"
