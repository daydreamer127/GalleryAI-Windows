$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (Test-Path out) { throw "Move your previous out directory before building to avoid mixing local resources." }
if (!$env:JAVA_HOME) { throw "Set JAVA_HOME to JDK 21" }
Push-Location native
try {
    cargo build --locked --release --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE) { throw "GPUI build failed" }
} finally { Pop-Location }
New-Item -ItemType Directory -Path out -Force | Out-Null
Copy-Item native/target/x86_64-pc-windows-msvc/release/gallery-ai.exe out/GalleryAI.exe
Copy-Item README.md,LICENSE,NOTICE.md,RELEASE-1.1.0.md out/
Copy-Item licenses out/ -Recurse -Force
$filmSources = (Get-ChildItem -Path film/src/*.kt).FullName
kotlinc.bat -jvm-target 21 @filmSources -include-runtime -d film/film.jar
if ($LASTEXITCODE) { throw "Kotlin compilation failed" }
New-Item -ItemType Directory -Path out/film -Force | Out-Null
python raw/build.py win native/target/raw-build
if ($LASTEXITCODE) { throw "LibRaw compilation failed" }
Copy-Item native/target/raw-build/win/raw.exe out/film/
Copy-Item film/film.jar,film/LICENSE,film/GalleryAI-NOTICE,film/NOTICE.md out/film/
New-Item -ItemType Directory -Path out/film/data -Force | Out-Null
python film/install_profiles.py out/film/data
if ($LASTEXITCODE) { throw "Profile installation failed" }
if (!$env:JAVA_HOME) { throw "Set JAVA_HOME to JDK 21" }
if (!(Test-Path out/film/runtime)) {
    & "$env:JAVA_HOME/bin/jlink.exe" --add-modules java.base,java.logging,java.desktop,jdk.unsupported,jdk.charsets --output out/film/runtime
    if ($LASTEXITCODE) { throw "jlink failed" }
}
python ai/runtime.py out/film/ort.jar
if ($LASTEXITCODE) { throw "ONNX Runtime packaging failed" }
kotlinc.bat -jvm-target 21 -cp out/film/ort.jar ai/Classifier.kt -d out/film/classifier.jar
if ($LASTEXITCODE) { throw "AI classification build failed" }
$lutSources = (Get-ChildItem -Path lut/*.kt).FullName
kotlinc.bat -jvm-target 21 -cp out/film/ort.jar @lutSources -d out/film/lut.jar
if ($LASTEXITCODE) { throw "LUT recommendation build failed" }
Copy-Item lut/LICENSE out/film/LUT-LICENSE.txt
Copy-Item public/mobilenet.onnx out/film/
python ai/prepare_models.py out/film
if ($LASTEXITCODE) { throw "Bundled AI model verification failed" }
Copy-Item ai/licenses out/licenses/ai -Recurse -Force
python ai/install_media.py out/media
if ($LASTEXITCODE) { throw "Media runtime installation failed" }
Push-Location out/media
try {
    " " | .\python.exe -I media.py ocr
    if ($LASTEXITCODE) { throw "OCR initialization failed" }
    .\python.exe -I -c "import pillow_heif, PIL._avif, PIL.ImageCms"
    if ($LASTEXITCODE) { throw "Codec initialization failed" }
} finally { Pop-Location }
