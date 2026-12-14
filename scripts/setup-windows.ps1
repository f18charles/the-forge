# One-command Windows 11 prerequisites for Forge.
# Usage (PowerShell): pwsh -ExecutionPolicy Bypass -File scripts\setup-windows.ps1
$ErrorActionPreference = "Stop"

function Ensure-WingetPackage([string]$Id, [string]$Name, [string[]]$Extra = @()) {
  $installed = winget list --id $Id --exact --accept-source-agreements 2>$null
  if ($LASTEXITCODE -eq 0 -and $installed -match [regex]::Escape($Id)) {
    Write-Host "==> $Name already installed"
    return
  }
  Write-Host "==> Installing $Name ($Id)"
  winget install --id $Id --exact --silent --accept-package-agreements --accept-source-agreements @Extra
}

if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
  throw "winget is required. Install 'App Installer' from the Microsoft Store, then rerun."
}

Ensure-WingetPackage "Rustlang.Rustup" "Rust (rustup)"
Ensure-WingetPackage "OpenJS.NodeJS.LTS" "Node.js LTS"
Ensure-WingetPackage "Git.Git" "Git for Windows"
Ensure-WingetPackage "Microsoft.VisualStudio.2022.BuildTools" "Visual Studio Build Tools" @(
  "--override", "--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
)
Ensure-WingetPackage "Microsoft.EdgeWebView2Runtime" "Microsoft Edge WebView2 Runtime"

$rust = Get-Command rustup -ErrorAction SilentlyContinue
if ($rust) { rustup component add rustfmt clippy }

$nodeMajor = 0
if (Get-Command node -ErrorAction SilentlyContinue) {
  $nodeMajor = [int]((node -v) -replace '^v([0-9]+).*', '$1')
}
if ($nodeMajor -lt 20) {
  Write-Warning "Node 20+ is required; close and reopen PowerShell after installing Node LTS."
}

if (-not (Get-Command pnpm -ErrorAction SilentlyContinue) -or ((pnpm -v) -ne "12.23.0")) {
  Write-Host "==> Enabling pnpm 12.23.0 via corepack"
  try { corepack enable; corepack prepare pnpm@12.23.0 --activate }
  catch { npm install --global pnpm@12.23.0 }
}

Write-Host "==> Done. Next: pnpm install; pnpm doctor"
Write-Host "Note: Git Bash is used for shell profiles; install it with Git for Windows (included above)."
