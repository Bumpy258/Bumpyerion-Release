# Films side panels that stay loaded (the brain icon): going away and coming back they must not blink.
param([string]$exe = "target\release\bumpyerion.exe", [string[]]$pins = "false")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
. "$PSScriptRoot\window.ps1"
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$bad = @()
# Another program, at the bottom right.
Add-Type -AssemblyName System.Windows.Forms
$note = Start-Process notepad -PassThru; Start-Sleep 4; $out = (Get-Process notepad | Where-Object MainWindowHandle | Select-Object -First 1).MainWindowHandle
[void][W]::SetWindowPos($out, [IntPtr](-1), 860, 440, 160, 260, 0x40)
foreach ($pin in $pins) {
  Set-Content "$cfg\settings.json" "{`"seen_rev`":9999,`"update_mode`":`"off`",`"adblock`":false,`"free_alerts`":[],`"side_docked`":$pin,`"sidebar_open`":`"panel`",`"bookmarks_bar`":true,`"keep_sites`":[`"http://127.0.0.1:8098/panel`",`"http://127.0.0.1:8098/panel2`"],`"sidebar_sites`":[{`"name`":`"Chat`",`"url`":`"http://127.0.0.1:8098/panel`",`"mode`":`"`"},{`"name`":`"Two`",`"url`":`"http://127.0.0.1:8098/panel2`",`"mode`":`"`"}]}"
  Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1200,"h":740,"max":false}}'
  $p = Start-Process $exe -PassThru
  Start-Sleep 20
  $h = [W]::Windows($p.Id)[0]
  [W]::Click($h, 22, 158); Start-Sleep 5; [W]::Click($h, 22, 196); Start-Sleep 5
  "Pinned $pin, now open: $([W]::Film($h, 300, 600, 50))"
  foreach ($n in 1..3) {
    [W]::Click($h, 22, 158); $a = [W]::Film($h, 300, 600, 2500); [W]::Click($h, 22, 196); $b = [W]::Film($h, 300, 600, 2500)
    "  switch ${n}: $a / $b"
    if ($a -notmatch "^\S+:0a9632 \S+:0a64c8 $" -or $b -notmatch "^\S+:0a64c8 \S+:0a9632 $") { $bad += "switch $n, pinned $pin" }
  }
  # Click outside the app, back in on the page, then the panel again. Also after a while, when it rests.
  foreach ($wait in 1, 20) {
    foreach ($n in 1..2) {
      [W]::Click($out, 60, 60); Start-Sleep $wait
      [W]::Click($h, 700, 600); $a = [W]::Film($h, 300, 600, 1500); [W]::Click($h, 22, 158); $b = [W]::Film($h, 300, 600, 2500)
      "  outside $wait s, ${n}: page $a / panel $b"
      if (($b -split " ").Count -gt 3 -or $b -notmatch ":0a64c8 $") { $bad += "outside $wait s, pinned $pin" }
      [W]::Click($out, 60, 60); Start-Sleep $wait; [W]::Click($h, 200, 500); $c = [W]::Film($h, 300, 600, 2000)
      "    straight into the panel: $c"
      if ($c -notmatch "^\S+:0a64c8 $") { $bad += "press in it, pinned $pin" }
      [W]::Click($h, 22, 196); Start-Sleep 2
    }
  }
  foreach ($n in 1..2) { [W]::Click($h, 22, 158); Start-Sleep 2; [W]::Click($h, 22, 158); $a = [W]::Film($h, 300, 600, 1500); [W]::Click($h, 22, 158); $b = [W]::Film($h, 300, 600, 2500); "  close and open ${n}: $a / $b"; if ("$a$b" -match "ffffff") { $bad += "close and open, pinned $pin" } }
  if ($p.HasExited) { throw "Bumpyerion stopped" }
  Stop-Process $p -Force; Start-Sleep 3
}
Stop-Process $srv -Force; Stop-Process -Name notepad -Force -ErrorAction SilentlyContinue
if ($bad) { throw "A panel that stays loaded blinked: $($bad -join '; ')" }
