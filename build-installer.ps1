# Builds Bumpyerion and packages it into installer\Ferrox-Setup.exe
# Requires Inno Setup 6 (free): https://jrsoftware.org/isdl.php
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$candidates = @(
  "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
  "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
  "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
)
$iscc = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) {
  Write-Host "Inno Setup 6 was not found. Install it from https://jrsoftware.org/isdl.php and run this again." -ForegroundColor Yellow
  exit 1
}

cargo build --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

& $iscc installer.iss
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "Done: installer\Ferrox-Setup.exe" -ForegroundColor Green
explorer installer
