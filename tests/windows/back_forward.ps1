# Runs the real Bumpyerion: Back and Forward must work across two different sites, and a download must
# land in the chosen folder under its own name. For the build machines on GitHub.
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $exe = "target\release\ferrox.exe"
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
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/f/a.zip" -Wait; Start-Sleep 16
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
$files = (Get-ChildItem $dir | ForEach-Object { "$($_.Name):$($_.Length)" }) -join ", "
"Visited: $($seen -join ' > ')"
"Swapped: $($swap -join ' > ')"
"Back at the beginning: '$first'"
"In the chosen folder: $files"
if (-not $alive) { throw "Bumpyerion stopped" }
if (($seen -join " ") -ne "http://127.0.0.1:8098/chat http://localhost:8098/chat2 http://127.0.0.1:8098/chat http://localhost:8098/chat2") { throw "Back or Forward went wrong" }
if (($swap -join " ") -ne "http://127.0.0.1:8098/swap http://127.0.0.1:8098/swap/two http://127.0.0.1:8098/swap") { throw "The address did not follow the page" }
if ($files -ne "a.zip:600000") { throw "The download is not in the chosen folder" }
