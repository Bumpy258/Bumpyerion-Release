# Runs the real app: messages about the ad blocker go away (one about paying stays), and the list behind Back.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"bookmarks_bar":true}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":700,"max":false}}'
. "$PSScriptRoot\window.ps1"
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 15
$h = [W]::Windows($p.Id)[0]; $bad = @()
foreach ($t in "cross", "hard", "box", "pay") { Start-Process $exe -ArgumentList "http://127.0.0.1:8098/nag?$t" -Wait; Start-Sleep 8 }
$k = Invoke-RestMethod "http://127.0.0.1:8098/hits"
foreach ($t in "cross", "hard", "box", "pay") {
  $free = [int]$k."/nag-$t-free"; $open = [int]$k."/nag-$t-open"; "Message ${t}: gone $free times, there $open times, page stuck $([int]$k."/nag-$t-stuck") times"
  if (($t -eq "pay") -ne ($free -eq 0)) { $bad += $t }
}
if ([int]$k."/closed" -ne 1) { $bad += "its own close button" }
# Three pages, then two steps back in one go from the list.
function Go($url) { [W]::Click($h, 500, 56); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("^a$url{ENTER}"); Start-Sleep 5 }
function Now { $s = Get-Content "$cfg\session.json" -Raw | ConvertFrom-Json; $s.tabs[$s.active].url }
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/chat3" -Wait; Start-Sleep 5
Go "http://localhost:8098/panel"; Go "http://127.0.0.1:8098/pics"; $seen = @(Now)
[W]::Right($h, 71, 56); Start-Sleep 3
$s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object System.Drawing.Bitmap $s.Width, $s.Height; [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\list.png")
[W]::Click($h, 150, 120); Start-Sleep 5; $seen += Now
"Pages: $($seen -join ' > ')"
if ($seen[1] -ne "http://127.0.0.1:8098/chat3") { $bad += "the list behind Back" }
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
if (-not $alive) { throw "Bumpyerion stopped" }
if ($bad) { throw "Wrong: $($bad -join '; ')" }
