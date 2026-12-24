param([Parameter(Mandatory = $true)][string]$ExecutablePath)

$ErrorActionPreference = 'Stop'

try {
  $target = [IO.Path]::GetFullPath($ExecutablePath)
  $processName = [IO.Path]::GetFileName($target)

  function Get-TargetProcesses([string]$Target, [string]$ProcessName) {
    $sameName = @(Get-CimInstance -ClassName Win32_Process -ErrorAction Stop |
      Where-Object { $_.Name -ieq $processName })
    if (@($sameName | Where-Object { [string]::IsNullOrWhiteSpace($_.ExecutablePath) }).Count -gt 0) {
      throw 'Could not verify the path of every Voxa process.'
    }
    return @($sameName | Where-Object {
      [string]::Equals($_.ExecutablePath, $Target, [System.StringComparison]::OrdinalIgnoreCase)
    })
  }

  $running = @(Get-TargetProcesses -Target $target -ProcessName $processName)
  if ($running.Count -gt 1) { exit 10 }
  if ($running.Count -eq 0) { exit 0 }

  $quotedTarget = '"' + $target + '"'
  Start-Process -FilePath $target -ArgumentList @(
    '--voxa-quit-for-update',
    '--voxa-target-exe',
    $quotedTarget
  ) -WindowStyle Hidden | Out-Null

  $deadline = [DateTime]::UtcNow.AddSeconds(20)
  do {
    Start-Sleep -Milliseconds 250
    $running = @(Get-TargetProcesses -Target $target -ProcessName $processName)
  } while ($running.Count -gt 0 -and [DateTime]::UtcNow -lt $deadline)

  if ($running.Count -gt 0) { exit 11 }
  exit 0
} catch {
  exit 12
}
