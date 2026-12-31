# Runs the real app: boxes inside a page that are blocked or refused get a dark box with buttons, a normal one just works.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"bookmarks_bar":true}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":740,"max":false}}'
. "$PSScriptRoot\window.ps1"
function Hit($k) { [int](Invoke-RestMethod "http://127.0.0.1:8098/hits").$k }
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 25
$h = [W]::Windows($p.Id)[0]
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/boxes" -Wait; Start-Sleep 9
"All:"; Look 40 105 720 620
$ran = Hit "/player-ran"; $refused = Hit "/refused"
# "Try again" in the refused box asks the server once more.
[W]::Click($h, 140, 460); Start-Sleep 4
$again = Hit "/refused"
# "Allow" on the stopped box.
[W]::Click($h, 171, 263); Start-Sleep 5
$allowed = (Get-Content "$cfg\settings.json" -Raw) -match '"allow_hosts":\s*\[\s*"ads.doubleclick.net"'
"After:"; Look 40 105 720 620
$gone = (Hit "/gone-ran") -gt 0 -and (Hit "/dark/gone") -eq 0; $hop = Hit "/dark/hop"; $dark = Hit "/dark/refused"
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
"Boxes: normal player ran: $($ran -gt 0), refused asked $refused then $again, allow saved: $allowed, dark: $dark, after a jump: $hop, own error page left alone: $gone"
if (-not $alive) { throw "Bumpyerion stopped" }
if ($ran -eq 0) { throw "The normal player did not run" }
if ($dark -eq 0 -or $hop -eq 0) { throw "A refused box had no dark box ($dark, after a jump $hop)" }
if (-not $gone) { throw "A site's own error page was stopped" }
if ($again -le $refused) { throw "Try again did nothing" }
if (-not $allowed) { throw "Allow did nothing" }
