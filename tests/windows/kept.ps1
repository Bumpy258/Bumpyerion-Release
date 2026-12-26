# Films side panels that stay loaded (the brain icon): going away and coming back they must not blink.
param([string]$exe = "target\release\ferrox.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
. "$PSScriptRoot\window.ps1"
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$bad = @()
foreach ($pin in "false", "true") {
  Set-Content "$cfg\settings.json" "{`"seen_rev`":9999,`"update_mode`":`"off`",`"adblock`":false,`"free_alerts`":[],`"side_docked`":$pin,`"sidebar_open`":`"panel`",`"bookmarks_bar`":true,`"keep_sites`":[`"http://127.0.0.1:8098/panel`",`"http://127.0.0.1:8098/panel2`"],`"sidebar_sites`":[{`"name`":`"Chat`",`"url`":`"http://127.0.0.1:8098/panel`",`"mode`":`"`"},{`"name`":`"Two`",`"url`":`"http://127.0.0.1:8098/panel2`",`"mode`":`"`"}]}"
  Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1200,"h":740,"max":false}}'
  $p = Start-Process $exe -PassThru
  Start-Sleep 20
  $h = [W]::Windows($p.Id)[0]
  [W]::Click($h, 22, 196); Start-Sleep 5; [W]::Click($h, 22, 234); Start-Sleep 5
  "Pinned $pin, now open: $([W]::Film($h, 300, 600, 50))"
  foreach ($n in 1..3) {
    [W]::Click($h, 22, 196); $a = [W]::Film($h, 300, 600, 2500); [W]::Click($h, 22, 234); $b = [W]::Film($h, 300, 600, 2500)
    "  switch ${n}: $a / $b"
    if ($a -notmatch "^\S+:0a9632 \S+:0a64c8 $" -or $b -notmatch "^\S+:0a64c8 \S+:0a9632 $") { $bad += "switch $n, pinned $pin" }
  }
  Start-Sleep 45; [W]::Click($h, 22, 196); "  switch after a rest: $([W]::Film($h, 300, 600, 2500))"
  foreach ($n in 1..2) { [W]::Click($h, 22, 196); $a = [W]::Film($h, 300, 600, 2500); [W]::Click($h, 22, 196); "  close and open ${n}: $a / $([W]::Film($h, 300, 600, 2500))" }
  foreach ($c in @("empty", 200, 500), @("button", 100, 186), @("same page", 100, 246), @("new tab", 100, 306)) { [W]::Click($h, $c[1], $c[2]); "  press $($c[0]): $([W]::Film($h, 300, 600, 3000))" }
  if ($p.HasExited) { throw "Bumpyerion stopped" }
  Stop-Process $p -Force; Start-Sleep 3
}
Stop-Process $srv -Force
if ($bad) { throw "A panel that stays loaded blinked: $($bad -join '; ')" }
