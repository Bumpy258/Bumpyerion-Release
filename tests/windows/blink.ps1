# Runs the real app and films a panel while something in it is pressed: it must not blink.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
. "$PSScriptRoot\window.ps1"
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$bad = @()
foreach ($pin in "false", "true") {
  Set-Content "$cfg\settings.json" "{`"seen_rev`":9999,`"update_mode`":`"off`",`"adblock`":false,`"free_alerts`":[],`"side_docked`":$pin,`"sidebar_open`":`"panel`",`"bookmarks_bar`":true,`"sidebar_sites`":[{`"name`":`"Chat`",`"url`":`"http://127.0.0.1:8098/panel`",`"mode`":`"`"},{`"name`":`"Two`",`"url`":`"http://127.0.0.1:8098/panel2`",`"mode`":`"`"}]}"
  Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1200,"h":740,"max":false}}'
  $p = Start-Process $exe -PassThru
  Start-Sleep 20
  $h = [W]::Windows($p.Id)[0]
  function Site { foreach ($try in 1..4) { [W]::Click($h, 22, 158); Start-Sleep 5; if (([W]::Film($h, 300, 600, 50)) -match "0a64c8") { return $true } }; return $false }
  $open = Site
  "Pinned ${pin}: site panel open: $open"
  foreach ($c in @("empty", 200, 500), @("button", 100, 186), @("same page", 100, 246), @("new tab", 100, 306)) {
    [W]::Click($h, $c[1], $c[2]); "  site, $($c[0]): $([W]::Film($h, 300, 600, 3000))"
  }
  Start-Sleep 2; "  site panel again: $(Site)"
  # Blue, then green, and nothing in between.
  [W]::Click($h, 22, 196); $a = [W]::Film($h, 300, 600, 4000); [W]::Click($h, 22, 158); $b = [W]::Film($h, 300, 600, 4000)
  "  other site: $a"; "  and back: $b"
  if ($a -notmatch "^\S+:0a64c8 \S+:0a9632 $" -or $b -notmatch "^\S+:0a9632 \S+:0a64c8 $") { $bad += "pinned $pin" }
  # Bumpy Control from the sidebar, then its switch and an empty place.
  [W]::Click($h, 22, 66); Start-Sleep 5; $colour = [W]::Film($h, 1100, 700, 50)
  "  Bumpy Control: $colour"
  foreach ($c in @("empty", 1000, 700), @("switch", 1160, 520), @("chip", 930, 390)) { [W]::Click($h, $c[1], $c[2]); "  control, $($c[0]): $([W]::Film($h, 870, 330, 2500))" }
  Look 860 100 340 640
  if ($p.HasExited) { throw "Bumpyerion stopped" }
  Stop-Process $p -Force; Start-Sleep 3
}
Stop-Process $srv -Force
if ($bad) { throw "The panel blinked: $bad" }
