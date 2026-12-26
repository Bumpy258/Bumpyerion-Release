# Runs the real app and films a panel while something in it is pressed: it must not blink.
param([string]$exe = "target\release\ferrox.exe")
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
  function Site { foreach ($try in 1..4) { [W]::Click($h, 22, 196); Start-Sleep 5; if (([W]::Film($h, 300, 600, 50)) -match "0a64c8") { return $true } }; return $false }
  $open = Site
  "Pinned ${pin}: site panel open: $open"
  foreach ($c in @("empty", 200, 500), @("button", 100, 186), @("same page", 100, 246), @("new tab", 100, 306)) {
    [W]::Click($h, $c[1], $c[2]); "  site, $($c[0]): $([W]::Film($h, 300, 600, 3000))"
  }
  Start-Sleep 2; "  site panel again: $(Site)"
  [W]::Click($h, 22, 234); "  other site: $([W]::Film($h, 300, 600, 4000))"
  [W]::Click($h, 22, 196); "  and back: $([W]::Film($h, 300, 600, 4000))"
  # Bumpy Control from the sidebar, then its switch and an empty place.
  [W]::Click($h, 22, 66); Start-Sleep 5; $colour = [W]::Film($h, 1100, 700, 50)
  "  Bumpy Control: $colour"
  foreach ($c in @("empty", 1000, 700), @("switch", 1160, 520), @("chip", 930, 390)) { [W]::Click($h, $c[1], $c[2]); "  control, $($c[0]): $([W]::Film($h, 870, 330, 2500))" }
  Look 860 100 340 640
  if ($p.HasExited) { throw "Bumpyerion stopped" }
  Stop-Process $p -Force; Start-Sleep 3
}
Stop-Process $srv -Force
# One time: real sites, and Steam's answers.
function Shot($n) { $b = New-Object System.Drawing.Bitmap 560, 740; [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $m = New-Object System.IO.MemoryStream; $b.Save($m, [System.Drawing.Imaging.ImageFormat]::Jpeg); "SHOT $n " + [Convert]::ToBase64String($m.ToArray()) }
foreach ($u in "https://www.youtube.com/", "https://discord.com/login", "https://x.com/", "https://soundcloud.com/discover") {
  Set-Content "$cfg\settings.json" "{`"seen_rev`":9999,`"update_mode`":`"off`",`"free_alerts`":[],`"side_docked`":false,`"sidebar_open`":`"panel`",`"bookmarks_bar`":true,`"sidebar_sites`":[{`"name`":`"Chat`",`"url`":`"$u`",`"mode`":`"panel`"}]}"
  $p = Start-Process $exe -PassThru; Start-Sleep 14; $h = [W]::Windows($p.Id)[0]
  [W]::Click($h, 22, 196); Start-Sleep 12; Shot 1
  foreach ($c in @(250, 420), @(140, 300), @(420, 170)) { [W]::Click($h, $c[0], $c[1]); "  $u at $($c -join ','): $([W]::Film($h, 300, 640, 3000))" }
  Shot 2; Stop-Process $p -Force; Start-Sleep 2
}
"STEAM " + (curl.exe -s "https://api.steampowered.com/IWishlistService/GetWishlist/v1/?steamid=76561197960434622").Substring(0, 300)
"STEAM " + (curl.exe -s "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json=%7B%22ids%22%3A%5B%7B%22appid%22%3A440%7D%2C%7B%22appid%22%3A620%7D%5D%2C%22context%22%3A%7B%22language%22%3A%22english%22%2C%22country_code%22%3A%22US%22%7D%7D")
