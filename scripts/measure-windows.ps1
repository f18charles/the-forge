# Measure cold start and idle RAM for the workbench spike (Windows).
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts/measure-windows.ps1 `
#     -Exe apps/workbench/src-tauri/target/debug/forge-workbench.exe `
#     -Workspace C:\path\to\project

param(
  [Parameter(Mandatory = $true)][string]$Exe,
  [Parameter(Mandatory = $true)][string]$Workspace,
  [int]$IdleSeconds = 60
)

$env:FORGE_WORKSPACE = $Workspace
$log = New-Item -ItemType File -Path ([System.IO.Path]::GetTempFileName()) -Force
$start = Get-Date
$proc = Start-Process -FilePath $Exe -PassThru -RedirectStandardOutput $log.FullName

$readyMs = $null
$deadline = (Get-Date).AddSeconds(120)
while ((Get-Date) -lt $deadline) {
  Start-Sleep -Milliseconds 250
  $match = Select-String -Path $log.FullName -Pattern 'FORGE_READY (\d+)' -ErrorAction SilentlyContinue |
    Select-Object -First 1
  if ($match) {
    $readyMs = [int]$match.Matches[0].Groups[1].Value
    break
  }
}

if ($null -eq $readyMs) {
  Write-Error "FORGE_READY never appeared within 120 s"
  Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
  exit 1
}

Start-Sleep -Seconds $IdleSeconds

function Get-Descendants([int]$parentId) {
  $children = Get-CimInstance Win32_Process -Filter "ParentProcessId = $parentId" -ErrorAction SilentlyContinue
  foreach ($child in $children) {
    $child
    Get-Descendants -parentId $child.ProcessId
  }
}

$ids = @($proc.Id) + @(Get-Descendants -parentId $proc.Id | Select-Object -ExpandProperty ProcessId)
$workingSet = 0
foreach ($procId in $ids) {
  $p = Get-Process -Id $procId -ErrorAction SilentlyContinue
  if ($p) { $workingSet += $p.WorkingSet64 }
}

$idleMb = [math]::Round($workingSet / 1MB, 1)
$wallMs = [int]((Get-Date) - $start).TotalMilliseconds

Write-Output "cold_start_ms=$readyMs"
Write-Output "idle_ram_mb=$idleMb"
Write-Output "processes=$($ids.Count)"
Write-Output "wall_ms_including_idle=$wallMs"

Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
Remove-Item $log.FullName -ErrorAction SilentlyContinue
