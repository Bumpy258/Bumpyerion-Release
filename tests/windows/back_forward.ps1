# Runs the real Bumpyerion: Back and Forward must work across two different sites, and a download must
# land in the chosen folder under its own name. For the build machines on GitHub.
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $exe = "target\release\bumpyerion.exe"
$dl = "$env:USERPROFILE\Downloads"; $dir = "$env:RUNNER_TEMP\My games"
New-Item -ItemType Directory -Force $cfg, $dl, $dir | Out-Null
Remove-Item "$cfg\session.json" -ErrorAction SilentlyContinue
Set-Content "$dl\a.zip" "OLD"
@{ seen_rev = 9999; update_mode = "off"; adblock = $false; free_alerts = @(); download_dir = $dir } | ConvertTo-Json | Set-Content "$cfg\settings.json"
. "$PSScriptRoot\window.ps1"
Add-Type -AssemblyName System.Windows.Forms
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 25
$p.Refresh(); $h = $p.MainWindowHandle
function Go($url) { [W]::Click($h, 640, 56); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("^a$url{ENTER}"); Start-Sleep 6 }
# The session file always has the address of the tab.
function Where-Now { (Get-Content "$cfg\session.json" -Raw | ConvertFrom-Json).tabs[0].url }
$seen = @()
Go "http://127.0.0.1:8098/chat"; $seen += Where-Now
Go "http://localhost:8098/chat2"; $seen += Where-Now
[W]::Click($h, 71, 56); Start-Sleep 6; $seen += Where-Now
[W]::Click($h, 110, 56); Start-Sleep 6; $seen += Where-Now
[W]::Click($h, 71, 56); Start-Sleep 5; [W]::Click($h, 71, 56); Start-Sleep 6; $first = Where-Now
# A page that swaps itself without loading: the address must follow, also with Back.
$swap = @(); Go "http://127.0.0.1:8098/swap"; $swap += Where-Now
[W]::Click($h, 500, 400); Start-Sleep 6; $swap += Where-Now
[W]::Click($h, 71, 56); Start-Sleep 6; $swap += Where-Now
# A video that asks for the full screen gets all of it, and Esc gives everything back.
Add-Type -AssemblyName System.Drawing
function Green {
  $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object System.Drawing.Bitmap $s.Width, $s.Height
  [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $n = 0
  foreach ($x in 0..19) { foreach ($y in 0..19) { $c = $b.GetPixel([int]($x * ($s.Width - 1) / 19), [int]($y * ($s.Height - 1) / 19)); if ($c.G -gt 150 -and $c.R -lt 60 -and $c.B -lt 60) { $n++ } } }
  [int]($n / 4)
}
$green = @(); Go "http://127.0.0.1:8098/full"; $green += Green
foreach ($again in 1, 2) {
  [W]::Click($h, 500, 400); Start-Sleep 4; $green += Green
  [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 4; $green += Green
}
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/f/a.zip" -Wait; Start-Sleep 16
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
$files = (Get-ChildItem $dir | ForEach-Object { "$($_.Name):$($_.Length)" }) -join ", "
"Visited: $($seen -join ' > ')"
"Swapped: $($swap -join ' > ')"
"Green part of the screen (page, full, back, full, back): $($green -join ' ')"
"Back at the beginning: '$first'"
"In the chosen folder: $files"
if (-not $alive) { throw "Bumpyerion stopped" }
if (($seen -join " ") -ne "http://127.0.0.1:8098/chat http://localhost:8098/chat2 http://127.0.0.1:8098/chat http://localhost:8098/chat2") { throw "Back or Forward went wrong" }
if (($swap -join " ") -ne "http://127.0.0.1:8098/swap http://127.0.0.1:8098/swap/two http://127.0.0.1:8098/swap") { throw "The address did not follow the page" }
if ($green[1] -lt 98 -or $green[3] -lt 98 -or $green[2] -ne $green[0] -or $green[4] -ne $green[0]) { throw "Full screen went wrong" }
if ($files -ne "a.zip:600000") { throw "The download is not in the chosen folder" }
