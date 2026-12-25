# Runs the real app: boxes inside a page that are blocked or refused get a dark box with buttons, a normal one just works.
param([string]$exe = "target\release\ferrox.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"bookmarks_bar":true}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":740,"max":false}}'
. "$PSScriptRoot\window.ps1"
function Hit($k) { [int](Invoke-RestMethod "http://127.0.0.1:8098/hits").$k }
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru -RedirectStandardError err.txt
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
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/raw" -Wait; Start-Sleep 9
$b = New-Object System.Drawing.Bitmap 700, 410; [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(50, 115, 0, 0, $b.Size); $m = New-Object System.IO.MemoryStream; $b.Save($m, [System.Drawing.Imaging.ImageFormat]::Png); "RAWPNG " + [Convert]::ToBase64String($m.ToArray())
$gone = Hit "/gone-ran"
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
Get-Content err.txt -ErrorAction SilentlyContinue
"Boxes: normal player ran: $($ran -gt 0), refused asked $refused then $again, allow saved: $allowed"
if (-not $alive) { throw "Bumpyerion stopped" }
if ($ran -eq 0) { throw "The normal player did not run" }
if ($gone -eq 0) { throw "A site's own error page was stopped" }
if ($again -le $refused) { throw "Try again did nothing" }
if (-not $allowed) { throw "Allow did nothing" }
