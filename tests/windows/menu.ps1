# Runs the real app: the menu opens a list beside it, and its Cut and Paste work in pages.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"bookmarks_bar":true}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":740,"max":false}}'
. "$PSScriptRoot\window.ps1"
function Hit($k) { [int](Invoke-RestMethod "http://127.0.0.1:8098/hits").$k }
function Pick($y) { [W]::Click($h, 952, 59); Start-Sleep 3; [W]::Click($h, 860, 579); Start-Sleep 3; $script:seen = Look 330 400 660 330; [W]::Click($h, 400, $y); Start-Sleep 2 }
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 25
$h = [W]::Windows($p.Id)[0]
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/login" -Wait; Start-Sleep 6
[W]::Click($h, 106, 187); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("Moved123"); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("^a"); Start-Sleep 1
Pick 621
$cut = Get-Clipboard
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/login2" -Wait; Start-Sleep 6
[W]::Click($h, 106, 187); Start-Sleep 1; Pick 677; Start-Sleep 2
$pasted = Hit "/got-Moved123"
# Settings in the menu: the switch for the ad blocker.
[W]::Click($h, 952, 59); Start-Sleep 3; [W]::Click($h, 860, 634); Start-Sleep 3; $list = Look 330 100 660 630; [W]::Click($h, 480, 308); Start-Sleep 3
$off = (Get-Content "$cfg\settings.json" -Raw) -match '"adblock":\s*false'
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
"Menu: cut '$cut', pasted: $($pasted -gt 0), switch in the menu: $off"
if ($pasted -eq 0) { $seen }
if (-not $off) { $list }
if (-not $alive) { throw "Bumpyerion stopped" }
if ($cut -ne "Moved123" -or $pasted -eq 0) { throw "Cut or Paste in the menu did not work" }
if (-not $off) { throw "The switch in the menu did not work" }
