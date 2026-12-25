# Runs the real app: a sign-in in two steps with plain buttons is offered for saving, saved with the right
# name, and filled in later from the list under the box. vault.json is an empty test vault.
param([string]$exe = "target\release\ferrox.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Copy-Item "$PSScriptRoot\vault.json" "$cfg\vault.json" -Force
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","adblock":false,"free_alerts":[],"bookmarks_bar":true}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":640,"max":false}}'
. "$PSScriptRoot\window.ps1"
function Hit($k) { [int](Invoke-RestMethod "http://127.0.0.1:8098/hits").$k }
function Write-Keys($t) { [System.Windows.Forms.SendKeys]::SendWait($t); Start-Sleep 1 }
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 25
$h = [W]::Windows($p.Id)[0]
$before = (Get-FileHash "$cfg\vault.json").Hash
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/login" -Wait; Start-Sleep 6
[W]::Click($h, 190, 209); Start-Sleep 1; Write-Keys "me@mail.com"
[W]::Click($h, 80, 259); Start-Sleep 4; $second = Hit "/login2"
[W]::Click($h, 190, 209); Start-Sleep 1; Write-Keys "Hunter-22-secret"
[W]::Click($h, 80, 259); Start-Sleep 5
[W]::Click($h, 810, 235); Start-Sleep 1; Write-Keys "Correct-Horse-77 battery"; Write-Keys "{ENTER}"; Start-Sleep 4
$saved = (Get-FileHash "$cfg\vault.json").Hash -ne $before
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/login2" -Wait; Start-Sleep 6
$typed = Hit "/got-Hunter-22-secret"
[W]::Click($h, 190, 209); Start-Sleep 3; [W]::Click($h, 140, 237); Start-Sleep 4
$filled = Hit "/got-Hunter-22-secret"
$alive = -not $p.HasExited
if (-not $saved -or $filled -le $typed) { $b = New-Object System.Drawing.Bitmap 1024, 768; $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\passwords.png") }
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
"Passwords: second page $second, saved: $saved, typed $typed time(s), then filled in: $($filled -gt $typed)"
if (-not $alive) { throw "Bumpyerion stopped" }
if (-not $saved) { throw "The password was not saved" }
if ($filled -le $typed) { throw "The password was not filled in" }
