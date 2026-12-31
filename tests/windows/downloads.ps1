# Runs the real Bumpyerion: a link that only downloads must not leave an empty tab, and with
# "Always replace" the new file takes the old one's place. Uses the profile of this computer,
# so it is meant for the build machines on GitHub only.
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $dl = "$env:USERPROFILE\Downloads"; $exe = "target\release\bumpyerion.exe"
New-Item -ItemType Directory -Force $cfg, $dl | Out-Null
Set-Content "$dl\a.zip" "OLD"
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","adblock":false,"free_alerts":[],"same_name":"replace","restore_tabs":true}'
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -ArgumentList "http://127.0.0.1:8098/chat" -PassThru
Start-Sleep 20
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/f/a.zip" -Wait
Start-Sleep 25
if ($p.HasExited) { throw "Bumpyerion stopped" }
$p.CloseMainWindow() | Out-Null
if (-not $p.WaitForExit(15000)) { throw "Bumpyerion did not close" }
Stop-Process $srv -Force
$files = Get-ChildItem $dl | ForEach-Object { "$($_.Name):$($_.Length)" }
$tabs = Get-Content "$cfg\session.json" -Raw
"Files: $($files -join ', ')"
"Tabs: $tabs"
"Closed normally: $(-not (Test-Path "$cfg\running"))"
if ((Get-Item "$dl\a.zip").Length -ne 600000 -or (Test-Path "$dl\a (1).zip")) { throw "The old file was not replaced" }
if ($tabs -notmatch "/chat" -or $tabs -match "a\.zip") { throw "The empty tab is still there" }
