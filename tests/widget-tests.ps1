param([switch]$Capture, [string]$PreviewDirectory)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
Add-Type -ReferencedAssemblies System.Windows.Forms,System.Drawing,System.Web.Extensions -Path (Join-Path $root 'widget.cs')
Add-Type -Path (Join-Path $root 'capture.cs')
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
$testDirectory=Join-Path ([IO.Path]::GetTempPath()) ('voxa-widget-'+[guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($testDirectory)
function Assert($condition,$message){if(-not $condition){throw $message}}
function InvokePrivate($object,$name,$values){
 $method=$object.GetType().GetMethod($name,[Reflection.BindingFlags]'NonPublic,Instance')
 $method.Invoke($object,$values)
}
function Settle($widget){
 Start-Sleep -Milliseconds 210
 [void](InvokePrivate $widget 'Tick' @($null,[EventArgs]::Empty))
}
$widget=New-Object VoxaWidget($testDirectory)
try{
 $zero=New-Object byte[] 1024
 Assert ([VoxaCapture]::Rms($zero,1024) -eq 0) 'Silence must have zero RMS'
 $tone=New-Object byte[] 1024
 for($i=0;$i -lt 512;$i++){
  $sample=[int16]([math]::Sin($i*2*[math]::PI*440/16000)*16384)
  $bytes=[BitConverter]::GetBytes($sample);$tone[$i*2]=$bytes[0];$tone[$i*2+1]=$bytes[1]
 }
 $rms=[VoxaCapture]::Rms($tone,1024)
 Assert ($rms -gt 0.34 -and $rms -lt 0.36) 'PCM RMS measurement is incorrect'
 Assert ([VoxaWidget]::Normalize(0.001) -eq 0) 'Noise floor should be silent'
 Assert ([VoxaWidget]::Normalize(0.1) -gt [VoxaWidget]::Normalize(0.01)) 'Louder speech should increase amplitude'
 Assert ([VoxaWidget]::Normalize([double]::NaN) -eq 0) 'Invalid samples must not animate'
 foreach($area in @([Drawing.Rectangle]::new(0,0,1920,1040),[Drawing.Rectangle]::new(-2560,-200,2560,1400))){
  foreach($factor in @(1,1.25,1.5,2)){
   foreach($edge in @('left','right','bottom')){
    foreach($offset in @(0,0.5,1)){
     $size=if($edge -eq 'bottom'){[Drawing.Size]::new(116*$factor,32*$factor)}else{[Drawing.Size]::new(32*$factor,116*$factor)}
     $bounds=[VoxaWidget]::DockBounds($area,$size,$edge,$offset,[int](4*$factor))
     Assert ($area.Contains($bounds)) 'Dock bounds must stay inside the work area'
    }
   }
  }
 }
 $widget.Receive([WidgetMessage]@{type='shortcut';shortcut='Left Ctrl + Right Shift + Left Alt'})
 [void](InvokePrivate $widget 'OnMouseEnter' @([EventArgs]::Empty))
 $target=InvokePrivate $widget 'TargetSize' @()
 Assert ($target.Width -gt 200) 'Hover must grow to fit a full shortcut'
 foreach($edge in @('left','right','bottom')){
  $widget.Receive([WidgetMessage]@{type='dock';edge=$edge});Settle $widget
  foreach($state in @('idle','rec','busy','error')){
   $widget.Receive([WidgetMessage]@{type='state';state=$state;message='Microphone unavailable.'});Settle $widget
   if($state -eq 'rec'){
    for($i=0;$i -lt 12;$i++){
     $widget.Receive([WidgetMessage]@{type='audio';level=0.07})
     [void](InvokePrivate $widget 'Tick' @($null,[EventArgs]::Empty))
    }
    Assert (($widget.Levels | Measure-Object -Maximum).Maximum -gt 0.5) 'Audio should drive the waveform'
    for($i=0;$i -lt 50;$i++){
     $widget.Receive([WidgetMessage]@{type='audio';level=0})
     [void](InvokePrivate $widget 'Tick' @($null,[EventArgs]::Empty))
    }
    Assert (($widget.Levels | Measure-Object -Maximum).Maximum -lt 0.001) 'Waveform must return to silence'
   }
   $bitmap=New-Object Drawing.Bitmap($widget.Width,$widget.Height)
   try{
    $widget.DrawToBitmap($bitmap,$widget.ClientRectangle)
    if($PreviewDirectory){
     [void][IO.Directory]::CreateDirectory($PreviewDirectory)
     $bitmap.Save((Join-Path $PreviewDirectory ($edge+'-'+$state+'.png')),[Drawing.Imaging.ImageFormat]::Png)
    }
   }finally{$bitmap.Dispose()}
  }
 }
 $saved=[VoxaWidget]::LoadPosition((Join-Path $testDirectory 'widget-position.json'))
 Assert ($saved.edge -eq 'bottom' -and $saved.offset -eq 0.5) 'Dock selection should persist at the midpoint'
 for($i=0;$i -lt 25;$i++){
  $widget.Receive([WidgetMessage]@{type='state';state='rec'})
  $widget.Receive([WidgetMessage]@{type='state';state='busy'})
  $widget.Receive([WidgetMessage]@{type='state';state='idle'})
 }
 Settle $widget
 Assert ($widget.State -eq 'idle') 'Rapid state transitions must end idle'
 $frame=$widget.GetType().GetField('frame',[Reflection.BindingFlags]'NonPublic,Instance').GetValue($widget)
 Assert (-not $frame.Enabled) 'Idle must stop the animation timer'
 $create=$widget.GetType().GetProperty('CreateParams',[Reflection.BindingFlags]'NonPublic,Instance').GetValue($widget,$null)
 Assert (($create.ExStyle -band 0x08000000) -ne 0) 'Widget must use WS_EX_NOACTIVATE'
 'PASS PCM amplitude, silence, state transitions, dynamic shortcut sizing, work-area docking, persistence, no-activate style, and idle timer.'
}finally{$widget.Dispose()}
if($Capture){
 $testRecorder=New-Object VoxaCapture
 $writer=New-Object IO.StringWriter
 $original=[Console]::Out
 $wav=Join-Path $testDirectory 'capture.wav'
 try{
  [Console]::SetOut($writer)
  $testRecorder.Start(-1,$wav)
  $clock=[Diagnostics.Stopwatch]::StartNew()
  while($clock.ElapsedMilliseconds -lt 1200){$testRecorder.Poll($true);Start-Sleep -Milliseconds 5}
  $testRecorder.Finish($false)
  $packets=@($writer.ToString().Split([char]10)|Where-Object {$_ -like 'audio|*'})
  Assert ($packets.Count -ge 20) 'Microphone did not deliver live PCM packets'
  $bytes=[IO.File]::ReadAllBytes($wav)
  Assert ([Text.Encoding]::ASCII.GetString($bytes,0,4) -eq 'RIFF') 'Capture must write a valid WAV header'
  Assert ([BitConverter]::ToUInt32($bytes,40) -eq $bytes.Length-44) 'WAV payload length mismatch'
  for($i=0;$i -lt 5;$i++){
   $testRecorder.Start(-1,$wav);Start-Sleep -Milliseconds 40;$testRecorder.Poll($true);$testRecorder.Finish($true)
   Assert (-not [IO.File]::Exists($wav)) 'Cancellation must discard captured audio'
  }
 }finally{$testRecorder.Dispose();[Console]::SetOut($original);$writer.Dispose()}
 'PASS live microphone packets, WAV integrity, and five rapid start/cancel cycles.'
}
Get-ChildItem -LiteralPath $testDirectory -File | Remove-Item
Remove-Item -LiteralPath $testDirectory
