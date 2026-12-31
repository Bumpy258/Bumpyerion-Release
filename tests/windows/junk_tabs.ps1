# Runs the real app: a page tries three ways to open an ad in a new tab, and has one real link.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"bookmarks_bar":true}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":640,"max":false}}'
. "$PSScriptRoot\window.ps1"
function Hit($k) { [int](Invoke-RestMethod "http://127.0.0.1:8098/hits").$k }
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 25
$h = [W]::Windows($p.Id)[0]
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/junk" -Wait; Start-Sleep 6
# The page starts at about (46, 112).
[W]::Click($h, 500, 300); Start-Sleep 4; $note = Look 600 400 400 240
[W]::Click($h, 150, 237); Start-Sleep 2; [W]::Click($h, 500, 300); Start-Sleep 9
[W]::Click($h, 150, 337); Start-Sleep 4
$ads = "click $(Hit '/ad-click'), cover $(Hit '/ad-cover'), frame $(Hit '/ad-frame')"
[W]::Click($h, 150, 147); Start-Sleep 5
$real = Hit "/real"; $late = Hit "/ad-click"
$alive = -not $p.HasExited
if ($real -eq 0) { Look 0 0 1000 640 }
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
"Junk tabs: $ads (all should be 0), real link opened: $($real -gt 0), note: $note"
if (-not $alive) { throw "Bumpyerion stopped" }
if ($ads -ne "click 0, cover 0, frame 0" -or $late -gt 0) { throw "An ad was opened" }
if ($real -eq 0) { throw "The real link did not open" }
