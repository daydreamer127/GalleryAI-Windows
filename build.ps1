param([switch]$CoreOnly, [string]$TargetZip, [switch]$MetalUI)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (Test-Path out) { throw "Move your previous out directory before building to avoid mixing local resources." }
$env:GALLERY_TARGETS = "0"
if ($TargetZip) {
    python tools/prepare_targets.py $TargetZip
    if ($LASTEXITCODE) { throw "Target calibration verification failed" }
    $env:GALLERY_TARGETS = "1"
}
Push-Location native
try {
    $features = @()
    if ($MetalUI) { $features = @("--features", "metal-ui") }
    cargo build --locked --release --target x86_64-pc-windows-msvc @features
    if ($LASTEXITCODE) { throw "GPUI build failed" }
} finally { Pop-Location }
New-Item -ItemType Directory -Path out -Force | Out-Null
Copy-Item native/target/x86_64-pc-windows-msvc/release/gallery-ai.exe out/GuangyuPhoto.exe
Copy-Item README.md,LICENSE,NOTICE.md,RELEASE-1.5.1.md out/
Copy-Item licenses out/ -Recurse -Force
New-Item -ItemType Directory -Path out/film -Force | Out-Null
python raw/build.py win native/target/raw-build
if ($LASTEXITCODE) { throw "LibRaw compilation failed" }
Copy-Item native/target/raw-build/win/raw.exe out/film/
Copy-Item film/LICENSE,film/GalleryAI-NOTICE,film/NOTICE.md out/film/
python raw/source_bundle.py out/film/raw-source.zip
if ($LASTEXITCODE) { throw "RAW source bundle failed" }
if (!$CoreOnly) {
    Set-Content out/LOCAL-ONLY.txt "Local build. Do not redistribute with optional engines or private assets."
    New-Item -ItemType Directory -Path out/film/data -Force | Out-Null
    python film/install_profiles.py out/film/data
    if ($LASTEXITCODE) { throw "Profile installation failed" }
}
Copy-Item lut/LICENSE out/film/LUT-LICENSE.txt
Copy-Item public/mobilenet.onnx out/film/
python ai/prepare_models.py out/film
if ($LASTEXITCODE) { throw "Bundled AI model verification failed" }
Copy-Item ai/licenses out/licenses/ai -Recurse -Force
python ai/install_media.py out/media
if ($LASTEXITCODE) { throw "Media runtime installation failed" }
Push-Location out/media
try {
    $verify = Start-Process -FilePath ../GuangyuPhoto.exe -ArgumentList '--verify-ai' -Wait -PassThru
    if ($verify.ExitCode -ne 0) { throw "MobileNet / NIMA / U2-Net ONNX self-test failed" }
    " " | .\python.exe -I media.py ocr
    if ($LASTEXITCODE) { throw "OCR initialization failed" }
    .\python.exe -I -c "import pillow_heif, PIL._avif, PIL.ImageCms"
    if ($LASTEXITCODE) { throw "Codec initialization failed" }
} finally { Pop-Location }

if ($CoreOnly) {
    python tools/stage_setup.py out
    if ($LASTEXITCODE) { throw "Setup staging failed" }
    python check_distribution.py out
    if ($LASTEXITCODE) { throw "Core contains local-only files or lacks notices" }
    return
}
# Optional local integration. No upstream desktop application in the output.
if ($env:JTL_SOURCE -or $env:JTL_ASSETS) {
    if (!$env:JTL_SOURCE -or !$env:JTL_ASSETS) { throw "Set both JTL_SOURCE and JTL_ASSETS" }
    python jtl/install.py "$env:JTL_SOURCE" "$env:JTL_ASSETS" out/jtl-core
    if ($LASTEXITCODE) { throw "JTL core verification failed" }
    & .\out\media\python.exe -I -B -X utf8 jtl/smoke.py out/jtl-core
    if ($LASTEXITCODE) { throw "JTL render test failed" }
}

# Local builds include one imaging engine. CUDA wheels also support CPU fallback.
if ($env:GALLERY_ANYCAM -and $env:GALLERY_ANYCAM -notin @('cuda','cpu')) {
    throw 'GALLERY_ANYCAM must be cpu or cuda'
}
& .\optics\install.ps1 -App out -Cpu:($env:GALLERY_ANYCAM -eq 'cpu')
