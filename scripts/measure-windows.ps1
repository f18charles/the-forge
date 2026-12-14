# Measure cold start and idle RAM for the workbench spike (Windows).
#
# Usage (release exe or an installed build):
#   powershell -ExecutionPolicy Bypass -File scripts/measure-windows.ps1 `
#     -Exe apps/workbench/src-tauri/target/release/forge-workbench.exe `
#     -Workspace C:\path\to\project `
#     -Runs 3
#
# `idle_private_mb` is private working set (private bytes), summed over the app
# and all of its descendants (including every msedgewebview2.exe child). This is
# the number compared with the 500 MB limit: private bytes do not double-count
# shared memory. `idle_working_set_mb` is the plain working set, for comparison.
#
# If the raw release exe fails to start with WebView2 0x800700AA (ERROR_BUSY),
# kill stray msedgewebview2.exe processes first, then retry on a clean login.

param(
  [Parameter(Mandatory = $true)][string]$Exe,
  [Parameter(Mandatory = $true)][string]$Workspace,
  [int]$IdleSeconds = 60,
  [int]$Runs = 3,
  [int]$ReadyTimeoutSeconds = 120
)

if (-not (Test-Path -LiteralPath $Exe)) { throw "exe not found: $Exe" }
if (-not (Test-Path -LiteralPath $Workspace -PathType Container)) {
  throw "workspace not found: $Workspace"
}

function Get-Descendants([int]$parentId) {
  $children = Get-CimInstance Win32_Process -Filter "ParentProcessId = $parentId" -ErrorAction SilentlyContinue
  foreach ($child in $children) {
    $child
    Get-Descendants -parentId $child.ProcessId
  }
}

function Invoke-Measurement([int]$run) {
  $env:FORGE_WORKSPACE = $Workspace
  $log = New-Item -ItemType File -Path ([System.IO.Path]::GetTempFileName()) -Force
  $start = Get-Date
  $proc = Start-Process -FilePath $Exe -PassThru -RedirectStandardOutput $log.FullName

  $readyMs = $null
  $readyWallMs = $null
  $deadline = (Get-Date).AddSeconds($ReadyTimeoutSeconds)
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 250
    $match = Select-String -Path $log.FullName -Pattern 'FORGE_READY (\d+)' -ErrorAction SilentlyContinue |
      Select-Object -First 1
    if ($match) {
      $readyMs = [int]$match.Matches[0].Groups[1].Value
      $readyWallMs = [int]((Get-Date) - $start).TotalMilliseconds
      break
    }
    if ($proc.HasExited) { break }
  }

  if ($null -eq $readyMs) {
    $tail = Get-Content -Path $log.FullName -Tail 50 -ErrorAction SilentlyContinue
    Write-Output "run=$run status=failed reason=FORGE_READY_missing"
    if ($tail) { Write-Output "log=$($tail -join ' | ')" }
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    Remove-Item $log.FullName -ErrorAction SilentlyContinue
    return $false
  }

  Start-Sleep -Seconds $IdleSeconds

  $tree = @(Get-Descendants -parentId $proc.Id)
  $ids = @($proc.Id) + @($tree | Select-Object -ExpandProperty ProcessId)
  $privateBytes = 0
  $workingSet = 0
  $names = @()
  foreach ($procId in $ids) {
    $p = Get-Process -Id $procId -ErrorAction SilentlyContinue
    if ($p) {
      $privateBytes += $p.PrivateMemorySize64
      $workingSet += $p.WorkingSet64
      $names += "$($p.ProcessName):$procId"
    }
  }

  $wallMs = [int]((Get-Date) - $start).TotalMilliseconds
  Write-Output "run=$run status=ok"
  Write-Output "cold_start_ms=$readyWallMs"
  Write-Output "forge_reported_ready_ms=$readyMs"
  Write-Output "idle_private_mb=$([math]::Round($privateBytes / 1MB, 1))"
  Write-Output "idle_working_set_mb=$([math]::Round($workingSet / 1MB, 1))"
  Write-Output "process_count=$($ids.Count)"
  Write-Output "processes=$($names -join ' ')"
  Write-Output "wall_ms_including_idle=$wallMs"

  Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
  Get-CimInstance Win32_Process -Filter "ParentProcessId = $($proc.Id)" -ErrorAction SilentlyContinue |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  Remove-Item $log.FullName -ErrorAction SilentlyContinue
  return $true
}

$ok = 0
for ($i = 1; $i -le $Runs; $i++) {
  if (Invoke-Measurement -run $i) { $ok++ }
  if ($i -lt $Runs) { Start-Sleep -Seconds 2 }
}
Write-Output "runs_ok=$ok"
Write-Output "runs_total=$Runs"
if ($ok -lt $Runs) { exit 1 }
