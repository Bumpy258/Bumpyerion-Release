# Films whole side panels: the top bar, the site and the page beside it. Nothing may blink, and all of it comes together.
param([string]$exe = "target\release\bumpyerion.exe", [string[]]$pins = "false")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
. "$PSScriptRoot\window.ps1"; . "$PSScriptRoot\swap.ps1"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
function Press($name) {
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $name
  foreach ($try in 1..16) {
    foreach ($e in [System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll([System.Windows.Automation.TreeScope]::Descendants, $c)) {
      try { $r = $e.Current.BoundingRectangle; if ($r.Width -gt 0) { $o = New-Object W+R; [W]::GetWindowRect($h, [ref]$o) | Out-Null; $q = New-Object W+P; [W]::ClientToScreen($h, [ref]$q) | Out-Null; [W]::Click($h, $r.X + $r.Width / 2 - $q.X, $r.Y + $r.Height / 2 - $q.Y); return $true } } catch { }
    }
    Start-Sleep -Milliseconds 500
  }
  $false
}
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru; Start-Sleep 3
$bad = @(); $u = "http://127.0.0.1:8098"
foreach ($pin in $pins) {
  Set-Content "$cfg\settings.json" "{`"seen_rev`":9999,`"update_mode`":`"off`",`"adblock`":false,`"free_alerts`":[],`"side_docked`":$pin,`"bookmarks_bar`":true,`"keep_sites`":[`"$u/panel`",`"$u/panel2`",`"$u/heavy`"],`"sidebar_sites`":[{`"name`":`"One`",`"url`":`"$u/panel`",`"mode`":`"panel`"},{`"name`":`"Second one`",`"url`":`"$u/panel2`",`"mode`":`"panel`"},{`"name`":`"Heavy`",`"url`":`"$u/heavy`",`"mode`":`"panel`"}]}"
  Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1200,"h":740,"max":false}}'
  $p = Start-Process $exe -PassThru; Start-Sleep 18
  Start-Process $exe -ArgumentList "$u/plain" -Wait; Start-Sleep 5
  $h = [W]::Windows($p.Id)[0]
  foreach ($y in 158, 196, 234) { [W]::Click($h, 22, $y); Start-Sleep 5 }
  # Panel: x 46 to 486. The top bar is 36 high.
  $zones = [int[]](60, 116, 400, 26, 60, 156, 400, 540, 510, 116, 600, 580); $names = [string[]]("bar ", "site", "page")
  function Film($what, $y) {
    $r = [Swap]::Film($h, 22, $y, 1500, 1180, 700, $zones, $names); "  $what, pinned ${pin}: $r"
    $lines = $r -split "`n" | Select-Object -Skip 1
    if ($r -match "ODD") { $script:bad += "$what blinks, pinned $pin" }
    $t = @($lines | ForEach-Object { if ($_ -match " (\d+):new\s*$") { [int]$Matches[1] } } | Where-Object { $_ -gt 0 })
    if ($t.Count -gt 1 -and ($t | Measure-Object -Maximum).Maximum - ($t | Measure-Object -Minimum).Minimum -gt 100) { $script:bad += "$what in pieces, pinned $pin" }
  }
  foreach ($n in 1, 2) { Film "to One" 158; Film "to Second" 196; Film "to Heavy" 234; Film "close" 234; Film "open Heavy" 234; Film "close" 234; Film "open One" 158; Film "to Heavy" 234 }
  Film "to One" 158; Start-Sleep 25; Film "to Heavy after a rest" 234; Film "close" 234; Start-Sleep 25; Film "open Heavy after a rest" 234
  # Closed panels go on. Sleep stops them, a click wakes them up.
  function Alive { $a = [int](Invoke-RestMethod "$u/hits")."/alive-panel2"; Start-Sleep 5; [int](Invoke-RestMethod "$u/hits")."/alive-panel2" - $a }
  $a = Alive; [W]::Right($h, 22, 196); Start-Sleep 2; $ok = Press "Sleep"; Start-Sleep 3; $b = Alive; [W]::Click($h, 22, 196); Start-Sleep 5; $c = Alive
  "  heartbeats of a closed panel in 5 seconds: $a, asleep ($ok): $b, awake again: $c"
  if ($a -lt 2 -or $b -ne 0 -or $c -lt 2) { $bad += "sleep, pinned $pin" }
  if ($p.HasExited) { throw "Bumpyerion stopped" }
  Stop-Process $p -Force; Start-Sleep 3
}
Stop-Process $srv -Force
# Windows itself is a picture late once in a while (3 of 288 films). More than one is ours.
"Not right: $($bad -join "; ")"
if ($bad.Count -gt 1 -or $bad -match "^sleep") { throw "Panels: $(($bad | Group-Object | ForEach-Object { "$($_.Name) x$($_.Count)" }) -join '; ')" }
