$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
[Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime] | Out-Null
[Windows.Globalization.Language,Windows.Globalization,ContentType=WindowsRuntime] | Out-Null
[Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime] | Out-Null
[Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime] | Out-Null
$asTask=[System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.IsGenericMethod -and $_.GetGenericArguments().Length -eq 1 -and $_.GetParameters().Length -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1
function Await-Result($op,$type) {
 $task=$asTask.MakeGenericMethod($type).Invoke($null,@($op))
 $task.GetAwaiter().GetResult()
}
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$engines=@()
foreach($code in 'zh-Hans-CN','en-US'){
 $lang=[Windows.Globalization.Language]::new($code)
 $engine=[Windows.Media.Ocr.OcrEngine]::TryCreateFromLanguage($lang)
 if($null -ne $engine){$engines+=$engine}
}
if(!$engines.Count){exit 4}
[Console]::WriteLine(($engines.RecognizerLanguage.LanguageTag -join ','))
while($null -ne ($line=[Console]::ReadLine())){
 try{
  $path=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($line))
  $file=Await-Result ([Windows.Storage.StorageFile]::GetFileFromPathAsync($path)) ([Windows.Storage.StorageFile])
  $stream=Await-Result ($file.OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType])
  $decoder=Await-Result ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
  $bitmap=Await-Result ($decoder.GetSoftwareBitmapAsync([Windows.Graphics.Imaging.BitmapPixelFormat]::Bgra8,[Windows.Graphics.Imaging.BitmapAlphaMode]::Ignore)) ([Windows.Graphics.Imaging.SoftwareBitmap])
  $result=foreach($engine in $engines){
   (Await-Result ($engine.RecognizeAsync($bitmap)) ([Windows.Media.Ocr.OcrResult])).Text
  }
  [Console]::WriteLine('OK '+(($result -join ' ') -replace '[\r\n]',' '))
 }catch{[Console]::WriteLine('ERROR')}
 finally{if($bitmap){$bitmap.Dispose();$bitmap=$null};if($stream){$stream.Dispose();$stream=$null}}
}
