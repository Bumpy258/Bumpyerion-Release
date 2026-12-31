# Runs the real Bumpyerion: a side panel that stays loaded (brain button) must come back in front of a
# page that was opened in the meantime, together with its header. For the build machines on GitHub.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Remove-Item "$cfg\session.json" -ErrorAction SilentlyContinue
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","adblock":false,"free_alerts":[],"side_docked":false,"sidebar_open":"panel","sidebar_sites":[{"name":"Discord","url":"http://127.0.0.1:8098/chat","mode":""}],"keep_sites":["http://127.0.0.1:8098/chat"]}'
. "$PSScriptRoot\window.ps1"
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 20
$p.Refresh(); $h = $p.MainWindowHandle
# The first click can come too early on a slow machine.
foreach ($try in 1..4) {
  [W]::Click($h, 22, 158); Start-Sleep 7
  $first = [W]::Order($h)
  if ($first[0] -like "440x*") { break }
}
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/chat3" -Wait; Start-Sleep 8
$page = [W]::Order($h)
[W]::Click($h, 22, 158); Start-Sleep 5
$again = [W]::Order($h)
Stop-Process $p -Force; Stop-Process $srv -Force
"Panel opened:   $($first -join ' | ')"
"Page opened:    $($page -join ' | ')"
"Panel reopened: $($again -join ' | ')"
if ($first.Count -lt 2 -or $first[0] -notlike "440x*" -or $first[1] -notlike "440x*") { throw "The panel did not open, so this test checked nothing" }
if ($page[0] -like "440x*") { throw "The panel did not close for the new page" }
if ($again[0] -notlike "440x36" -or $again[1] -notlike "440x*") { throw "The panel is behind the page" }
