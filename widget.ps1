param([string]$Directory)
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding($false)
[Console]::InputEncoding=New-Object System.Text.UTF8Encoding($false)
Add-Type -ReferencedAssemblies System.Windows.Forms,System.Drawing,System.Web.Extensions -Path (Join-Path $Directory 'widget.cs')
[VoxaWidget]::Run($Directory)
