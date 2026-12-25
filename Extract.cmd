@echo off
cd /d "%~dp0"
powershell.exe -NoProfile -Command "$ErrorActionPreference='Stop'; if(Test-Path GalleryAI){throw 'GalleryAI folder already exists'}; $temp=[IO.Path]::GetRandomFileName()+'.zip'; $out=[IO.File]::Create((Join-Path $pwd $temp)); try {foreach($part in '001','002','003','004'){$infile=[IO.File]::OpenRead((Join-Path $pwd ('GalleryAI.zip.'+$part))); try {$infile.CopyTo($out)} finally {$infile.Dispose()}}}finally{$out.Dispose()}; try {if((Get-FileHash $temp).Hash -ne 'fc028d80b213ad788c4b72fd1fa21acb0684ac6543579579a65e8701268b69ce'){throw 'Checksum mismatch'}; Expand-Archive -LiteralPath $temp -DestinationPath .} finally {Remove-Item -LiteralPath $temp}"
if errorlevel 1 pause
