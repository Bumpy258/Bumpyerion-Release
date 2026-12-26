# Runs the real app: a song in another app (Edge) and one in a tab show up and can be paused; a tab has a picture.
param([string]$exe = "target\release\ferrox.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"bookmarks_bar":true}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":700,"max":false}}'
. "$PSScriptRoot\window.ps1"
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$bad = @()
function Check($ok, $what) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what"; if (-not $ok) { $script:bad += $what } }
function Ev { ((Invoke-RestMethod "http://127.0.0.1:8098/hits").PSObject.Properties.Name | Where-Object { $_ -match "/song-" }) -join " " }
function Shot($n) { $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object System.Drawing.Bitmap $s.Width, $s.Height; [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\$n.png"); $script:pic = $b }
$edge = Start-Process msedge -ArgumentList "--no-first-run --autoplay-policy=no-user-gesture-required --window-position=600,300 --window-size=400,300 --app=http://127.0.0.1:8098/song" -PassThru
Start-Sleep 12; "Edge: $(Ev)"
# What Windows itself says, to know if this computer can do it at all.
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]
$as = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
$ids = "?"
try { $t = $as.MakeGenericMethod([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]).Invoke($null, @([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync())); $t.Wait(8000) | Out-Null; $ids = ($t.Result.GetSessions() | ForEach-Object { $_.SourceAppUserModelId }) -join ", " } catch { $ids = "error $_" }
"Windows says these apps play: [$ids]"
$yes = ($ids -split ", " | Where-Object { $_ } | Select-Object -First 1)
Set-Content "$cfg\settings.json" (@{ seen_rev = 9999; update_mode = "off"; free_alerts = @(); bookmarks_bar = $true; music_yes = @("$yes") } | ConvertTo-Json)
$p = Start-Process $exe -PassThru
Start-Sleep 18
$h = [W]::Windows($p.Id)[0]
if ($yes) {
  [W]::Click($h, 22, 176); Start-Sleep 3; Shot "music-1"
  # The pause button of the first card: the box is 360 wide, beside the sidebar.
  foreach ($y in 175, 185, 165) { [W]::Click($h, 330, $y); Start-Sleep 3; if ((Ev) -match "song-pause") { break } }
  Check ((Ev) -match "song-pause") "a song in another app is paused from the box ($(Ev))"
  Shot "music-2"; [W]::Click($h, 330, $y); Start-Sleep 3; Check (([regex]::Matches((Ev), "song-play")).Count -ge 1 -and [int](Invoke-RestMethod "http://127.0.0.1:8098/hits")."/song-play" -ge 2) "and plays again"
} else { "Not checked: this computer lists no apps that play" }
[W]::Click($h, 600, 620); Start-Sleep 1
# Pictures: leave a blue page by the tab bar, then rest on its tab.
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/panel" -Wait; Start-Sleep 5; [W]::MoveTo(300, 60); Start-Sleep 2
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/chat3" -Wait; Start-Sleep 5
$at = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$at)
$found = $false
foreach ($x in 330, 280, 230) { [W]::MoveTo($at.X + 600, $at.Y + 400); Start-Sleep 1; foreach ($d in 0..4) { [W]::MoveTo($at.X + $x + $d, $at.Y + 18); Start-Sleep -Milliseconds 80 }; Start-Sleep 2; Shot "tip-$x"
  foreach ($px in 0..11) { $c = $pic.GetPixel($at.X + 60 + $px * 40, $at.Y + 130); if ($c.R -lt 40 -and $c.G -gt 80 -and $c.G -lt 120 -and $c.B -gt 170) { $found = $true } }; if ($found) { break } }
Check $found "a tab shows its picture"
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force; Stop-Process -Name msedge -Force -ErrorAction SilentlyContinue
if (-not $alive) { throw "Bumpyerion stopped" }
if ($bad) { throw "Music: $($bad -join '; ')" }
