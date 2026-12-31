# Runs the real app: a song in another app (Edge) and one in a tab show up and can be paused; a tab has a picture.
param([string]$exe = "target\release\bumpyerion.exe")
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
$play = Start-Process powershell -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File tests\windows\player.ps1" -PassThru -WindowStyle Minimized; Start-Sleep 5
$edge = Start-Process msedge -ArgumentList "--no-first-run --autoplay-policy=no-user-gesture-required --window-position=600,300 --window-size=500,400 http://127.0.0.1:8098/song" -PassThru
Start-Sleep 14; "Edge: $(Ev)"
. "$PSScriptRoot\volume.ps1"; $sound = [Vol]::Set("msedge", 0.8)
"Sliders of Edge: $sound"
"Sound outputs: $((Get-PnpDevice -Class AudioEndpoint -Status OK -ErrorAction SilentlyContinue).FriendlyName -join ', ')"
# What Windows itself says, to know if this computer can do it at all.
foreach ($n in 1..6) { $ids = @(powershell -NoProfile -ExecutionPolicy Bypass -File "$PSScriptRoot\songs.ps1" 2>&1 | ForEach-Object { "$_" }) -join ", "; if ($ids -match "edge") { break }; Start-Sleep 4 }
"Windows says these apps play: [$ids]"
$yes = ($ids -split ", " | Where-Object { $_ -match "edge" } | Select-Object -First 1)
Set-Content "$cfg\settings.json" (@{ seen_rev = 9999; update_mode = "off"; free_alerts = @(); bookmarks_bar = $true; music_yes = @("$yes") } | ConvertTo-Json)
$p = Start-Process $exe -PassThru
Start-Sleep 18
$h = [W]::Windows($p.Id)[0]
if ($yes) {
  [W]::Click($h, 22, 142); Start-Sleep 3; Shot "music-1"
  # The pause button of the first card: the box is 360 wide, beside the sidebar.
  foreach ($y in 180, 190, 170, 200) { [W]::Click($h, 347, $y); Start-Sleep 3; if ((Ev) -match "song-pause") { break } }
  Check ((Ev) -match "song-pause") "a song in another app is paused from the box ($(Ev))"
  "Pause button at $y"; Shot "music-2"; [W]::Click($h, 347, $y); Start-Sleep 3; Check (([regex]::Matches((Ev), "song-play")).Count -ge 1 -and [int](Invoke-RestMethod "http://127.0.0.1:8098/hits")."/song-play" -ge 2) "and plays again"
  # Tried with an app that has another name than its program: then only one other program may play.
  if ($env:FERROX_KEPT -eq "noname") { Stop-Process $play -Force; Start-Sleep 3 }
  # A website with sound: the other app pauses, and goes on afterwards.
  [W]::Click($h, 600, 620); Start-Sleep 1; Start-Process $exe -ArgumentList "http://127.0.0.1:8098/noise" -Wait; Start-Sleep 6
  function Hit($k) { [int](Invoke-RestMethod "http://127.0.0.1:8098/hits").$k }
  $a = Hit "/song-pause"; [W]::Click($h, 300, 400); $v1 = [Vol]::Watch("msedge", 7000); $b = Hit "/song-pause"; "Noise started $(Hit '/noise-play'), song paused $a then $b"
  Check ($b -eq $a + 1) "music pauses while a website plays"
  $a = Hit "/song-play"; [W]::Click($h, 300, 400); $v2 = [Vol]::Watch("msedge", 9000); $b = Hit "/song-play"; "Noise stopped $(Hit '/noise-pause'), song played $a then $b"
  Check ($b -eq $a + 1) "and goes on afterwards"
  if ($sound) {
    # The volume of the app: 0.8, slowly down, back to 0.8 when it is paused; silent, slowly up to 0.8.
    "Volume down: $v1"; "Volume up: $v2"
    foreach ($v in $v1, $v2) { $n = $v -split " " | ForEach-Object { [double]$_ }; $mid = @($n | Where-Object { $_ -gt 0.03 -and $_ -lt 0.75 }).Count
      Check ($n[0] -eq 0.8 -and $n[-1] -eq 0.8 -and ($n | Measure-Object -Minimum).Minimum -lt 0.05 -and $mid -ge 3) "the volume fades and comes back ($mid steps between)" }
  }
  if ($sound) {
    # A long video: the app gives its sound back to Windows meanwhile, and its slider is gone.
    [W]::Click($h, 300, 400); Start-Sleep 75; $v0 = [Vol]::Watch("msedge", 200); $a = Hit "/song-play"; [W]::Click($h, 300, 400); $v3 = [Vol]::Watch("msedge", 9000)
    "While the long video played: $v0"; "Volume up after it: $v3"
    $n = $v3 -split " " | ForEach-Object { [double]$_ } | Where-Object { $_ -ge 0 }; $mid = @($n | Where-Object { $_ -gt 0.03 -and $_ -lt 0.75 }).Count; $full = @($n | Select-Object -First 6 | Where-Object { $_ -gt 0.75 }).Count
    Check ((Hit "/song-play") -eq $a + 1 -and $n[-1] -eq 0.8 -and $mid -ge 3) "slowly louder after a long video too ($mid steps between)"; $b = Hit "/song-play"
  }
  Start-Sleep 5; Check ((Hit "/song-play") -eq $b -and (Hit "/song-pause") -eq $(if ($sound) { 3 } else { 2 })) "and is then left alone"
} else { Check $false "Windows lists the song in Edge" }
[W]::Click($h, 600, 620); Start-Sleep 1
# Pictures: leave a blue page by the tab bar, then rest on its tab.
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/panel" -Wait; Start-Sleep 5; [W]::MoveTo(300, 60); Start-Sleep 2
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/chat3" -Wait; Start-Sleep 5
$at = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$at)
$found = $false
foreach ($x in 560, 500, 440, 620, 330, 280) { [W]::MoveTo($at.X + 600, $at.Y + 400); Start-Sleep 1; foreach ($d in 0..4) { [W]::MoveTo($at.X + $x + $d, $at.Y + 18); Start-Sleep -Milliseconds 80 }; Start-Sleep 2; Shot "tip-$x"
  foreach ($px in 0..20) { $c = $pic.GetPixel($at.X + 60 + $px * 40, $at.Y + 130); if ($c.R -lt 40 -and $c.G -gt 80 -and $c.G -lt 120 -and $c.B -gt 170) { $found = $true } }; if ($found) { break } }
Check $found "a tab shows its picture"
# The light look for a new version, with the same words as update.rs.
$head = & "$env:SystemRoot\System32\curl.exe" --ssl-revoke-best-effort -fsSL --max-time 15 --max-redirs 5 -I -- https://github.com/Bumpy258/Ferrox-Release/releases/latest
$tag = ($head | Where-Object { $_ -match "^location:.*/releases/tag/(v[\d.]+)" } | ForEach-Object { $Matches[1] } | Select-Object -Last 1)
Check ($tag -match "^v0\.2\.0\.\d+$") "GitHub says the newest is $tag"
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force; Stop-Process $play -Force; Stop-Process -Name msedge -Force -ErrorAction SilentlyContinue
if (-not $alive) { throw "Bumpyerion stopped" }
if ($bad) { throw "Music: $($bad -join '; ')" }
