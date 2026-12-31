# Films the tabs: going to another one, waking a sleeping one, opening, closing. The page may only go from the old one to
# the new one, and never through white. And: every click on a tab counts, also while another tab keeps changing its name.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $u = "http://127.0.0.1:8098"
New-Item -ItemType Directory -Force $cfg | Out-Null
. "$PSScriptRoot\window.ps1"; . "$PSScriptRoot\swap.ps1"
Add-Type -AssemblyName System.Drawing
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru; Start-Sleep 3
function Tab($c) { "{`"url`":`"$u/fill/$c`",`"title`":`"$c`"}" }
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","adblock":false,"free_alerts":[],"tab_pics":false,"restore_tabs":true}'
Set-Content "$cfg\session.json" "{`"tabs`":[$(Tab '0a64c8'),$(Tab '0a9632'),$(Tab 'c80a64slow'),$(Tab '963200busy'),$(Tab '640ac8')],`"active`":0,`"place`":{`"x`":0,`"y`":0,`"w`":1000,`"h`":740,`"max`":false}}"
$p = Start-Process $exe -PassThru; Start-Sleep 20; $h = [W]::Windows($p.Id)[0]
$odd = @(); $bars = @(); $white = @(); $dead = @(); $films = 0
function Film($what, $x, [bool]$loads) {
  $r = [Swap]::Film($h, $x, 18, 1500, 980, 700, [int[]](70, 130, 890, 550, 2, 130, 42, 540, 850, 44, 120, 40), [string[]]("page", "side", "buttons")); "  ${what}: $r"; $script:films++
  if ($r -match "(side|buttons)[^\n]*ODD") { $script:bars += $what }
  if (-not $loads -and $r -match "page[^\n]*ODD") { $script:odd += $what }
  if ($r -match "page[^\n]*ODD\((f0f0f0|ffffff) ([3-9]\d|100)%") { $script:white += $what }
  if ($r -notmatch "page 0:old [^\n]*new") { $script:dead += $what }
}
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$box = @{}; foreach ($e in [System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) { $n = $e.Current.Name; if ($n -match "^(0a64c8|0a9632|c80a64slow|963200busy|640ac8)$" -and -not $box[$n]) { $box[$n] = $e.Current.BoundingRectangle } }
"Tabs: $(($box.Keys | ForEach-Object { "$_ $($box[$_])" }) -join ' | ')"
$o = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$o); $b = New-Object System.Drawing.Bitmap 1200, 740; [System.Drawing.Graphics]::FromImage($b).CopyFromScreen($o.X, $o.Y, 0, 0, $b.Size)
"Tab bar:"; Look ($o.X) ($o.Y) 1200 40
$at = 130, 312, 494, 676, 858
Film "wake 2" $at[1] $true; Film "wake 3, slow" $at[2] $true; Film "wake 4" $at[3] $true; Film "wake 5" $at[4] $true
foreach ($n in 1..6) { foreach ($i in 0, 1, 2, 4) { Film "go to $($i + 1)" $at[$i] $false } }
# Clicks with the finger down for a moment, while tab 4 changes its name 16 times a second.
$want = @{ 0 = "0a64c8"; 1 = "0a9632" }; $lost = 0
foreach ($n in 1..16) {
  $i = $n % 2; [void][W]::SetCursorPos($o.X + $at[$i], $o.Y + 18); Start-Sleep -Milliseconds 250
  [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 110; [W]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 700
  [System.Drawing.Graphics]::FromImage($b).CopyFromScreen($o.X, $o.Y, 0, 0, $b.Size); $c = $b.GetPixel(600, 400)
  if (("{0:x2}{1:x2}{2:x2}" -f $c.R, $c.G, $c.B) -ne $want[$i]) { $lost++ }
}
"Lost clicks: $lost of 16"
# Closing the tab in front shows the next one at once.
Film "go to 5" $at[4] $false
$r = [Swap]::Film($h, ($at[4] + 89), 18, 1500, 980, 700, [int[]](70, 130, 890, 550), [string[]](, "page")); "  close: $r"; if ($r -match "ODD") { $odd += "close" }; if ($r -notmatch "0:old [^\n]*new") { $dead += "close" }
$hits = Invoke-RestMethod "$u/hits"; "Icon asked for: $([int]$hits.'/my-icon.png')"
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
"$films films. Not in one step: $(($odd | Group-Object | ForEach-Object { "$($_.Name) x$($_.Count)" }) -join '; '). White: $(($white | Group-Object | ForEach-Object { "$($_.Name) x$($_.Count)" }) -join '; '). Nothing happened: $($dead -join '; '). Bars: $($bars -join '; ')"
if (-not $alive) { throw "Bumpyerion stopped" }
if ($odd.Count -gt 1 -or $bars.Count -gt 1 -or $white -or $dead -or $lost) { throw "The tabs are not right" }
if (-not $hits.'/my-icon.png') { throw "The site's own icon was not used" }
