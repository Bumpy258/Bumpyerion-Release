# Runs the real Ferrox: a download goes on when its tab is closed, and when its window is closed.
param([string]$exe = "target\release\ferrox.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $dl = "$env:USERPROFILE\Downloads"
New-Item -ItemType Directory -Force $cfg, $dl | Out-Null
Remove-Item "$cfg\session.json", "$dl\b*.zip" -ErrorAction SilentlyContinue
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","adblock":false,"free_alerts":[],"same_name":"keep"}'
. "$PSScriptRoot\window.ps1"
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 25
$h = [W]::Windows($p.Id)[0]
function Tabs { $s = Get-Content "$cfg\session.json" -Raw | ConvertFrom-Json; (@($s) + @($s.more | Where-Object { $_ }) | ForEach-Object { @($_.tabs).Count }) -join "+" }
function Press($w, $k) { [W]::Click($w, 500, 500); Start-Sleep -Milliseconds 500; [System.Windows.Forms.SendKeys]::SendWait($k) }
function Result { (Get-ChildItem $dl -Filter "b*" | ForEach-Object { "$($_.Name):$($_.Length)" }) -join ", " }
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/dl" -Wait; Start-Sleep 8
$a1 = "$(Result) tabs $(Tabs)"; Press $h "^w"; Start-Sleep 3; $a2 = Tabs; Start-Sleep 38; $a3 = Result
"Closed tab: before $a1, then tabs $a2, at the end $a3"
$ok1 = (Test-Path "$dl\b.zip") -and (Get-Item "$dl\b.zip").Length -eq 2000000
Remove-Item "$dl\b*" -ErrorAction SilentlyContinue
Press $h "^n"; Start-Sleep 8
$w = [W]::Windows($p.Id) | Where-Object { $_ -ne $h } | Select-Object -First 1
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/dl" -Wait; Start-Sleep 8
$b1 = "$(Result) tabs $(Tabs)"; [W]::PostMessage($w, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 3; $b2 = Tabs; Start-Sleep 38; $b3 = Result
"Closed window: before $b1, then tabs $b2, at the end $b3"
$ok2 = (Test-Path "$dl\b.zip") -and (Get-Item "$dl\b.zip").Length -eq 2000000
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
if (-not $alive) { throw "Ferrox stopped" }
if (-not $ok1) { throw "The download stopped with its tab" }
if (-not $ok2) { throw "The download stopped with its window" }
