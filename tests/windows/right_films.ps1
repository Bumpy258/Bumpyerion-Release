# Films a right-click on a word, a picture and an empty place, in a side panel and in a page. The menu comes and goes in one
# piece, and nothing else moves.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
. "$PSScriptRoot\window.ps1"; . "$PSScriptRoot\swap.ps1"
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru; Start-Sleep 3
$bad = @(); $stuck = @(); $films = 0; $u = "http://127.0.0.1:8098"
foreach ($pin in "false", "true") {
  Set-Content "$cfg\settings.json" "{`"seen_rev`":9999,`"update_mode`":`"off`",`"adblock`":false,`"free_alerts`":[],`"side_docked`":$pin,`"bookmarks_bar`":true,`"sidebar_sites`":[{`"name`":`"One`",`"url`":`"$u/pics`",`"mode`":`"panel`"}]}"
  Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1200,"h":740,"max":false}}'
  $p = Start-Process $exe -PassThru; Start-Sleep 18
  Start-Process $exe -ArgumentList "$u/pics" -Wait; Start-Sleep 5
  $h = [W]::Windows($p.Id)[0]; [W]::Click($h, 22, 158); Start-Sleep 5
  function Film($what, $x, $y, $right, $mx, $my, $away) {
    # The bar of the panel, the right edge of the panel, the page beside it, and the place of the menu.
    $r = [Swap]::Film($h, $x, $y, 1200, 1180, 700, [int[]](60, 116, 400, 26, 410, 156, 70, 540, $away, 400, 180, 290, ($mx + 12), ($my + 34), 260, 24), [string[]]("bar ", "edge", "page", "menu"), $right)
    "  $what, pinned ${pin}: $r"; $script:films++
    if ($r -match "ODD") { $script:bad += "$what, pinned $pin" }
    if ($r -notmatch "menu 0:old .*new\s*$") { $script:stuck += "$what, pinned $pin" }
  }
  foreach ($n in 1..4) {
    [W]::Click($h, 106, 197); [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 1 # the word is chosen
    Film "panel, word" 106 197 $true 106 197 980; Film "panel, menu goes" 440 600 $false 106 197 980
    Film "panel, picture" 100 268 $true 100 268 980; Film "panel, picture menu goes" 300 620 $false 100 268 980
    Film "panel, empty" 100 540 $true 100 540 980; Film "panel, empty menu goes" 440 400 $false 100 540 980
    if ($pin -eq "true") { Film "page, empty" 620 300 $true 620 300 980; Film "page menu goes" 1100 650 $false 620 300 980 }
  }
  if ($p.HasExited) { throw "Bumpyerion stopped" }
  Stop-Process $p -Force; Start-Sleep 3
}
Stop-Process $srv -Force
"$films films. Not right: $(($bad | Group-Object | ForEach-Object { "$($_.Name) x$($_.Count)" }) -join '; ')"
"The menu did not come or go: $(($stuck | Select-Object -Unique) -join '; ')"
if ($stuck) { throw "The menu did not come or go" }
if ($bad.Count -gt 1) { throw "Something blinked" }
