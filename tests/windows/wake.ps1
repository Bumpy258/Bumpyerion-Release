# Runs the real Bumpyerion: hidden pages save memory, but must keep running and come back fast.
param([string]$exe = "target\release\bumpyerion.exe", [string]$name = "this version", [string]$a = "http://127.0.0.1:8098/live", [string]$b = "http://127.0.0.1:8098/chat3")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Remove-Item "$cfg\session.json" -ErrorAction SilentlyContinue
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","adblock":false,"free_alerts":[]}'
. "$PSScriptRoot\window.ps1"
function Grab { $m = New-Object System.Drawing.Bitmap 600, 400; $g = [System.Drawing.Graphics]::FromImage($m); $g.CopyFromScreen($script:x, $script:y, 0, 0, $m.Size); $g.Dispose(); $o = foreach ($i in 0..9) { foreach ($j in 0..9) { $m.GetPixel($i * 60, $j * 40).ToArgb() } }; $m.Dispose(); , $o }
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 25
Start-Process $exe -ArgumentList $a -Wait; Start-Sleep 12
Start-Process $exe -ArgumentList $b -Wait; Start-Sleep 30
$h = [W]::Windows($p.Id)[0]; $r = New-Object W+R; [W]::GetWindowRect($h, [ref]$r) | Out-Null; $x = $r.L + 250; $y = $r.T + 200
$h1 = Invoke-RestMethod "http://127.0.0.1:8098/hits"; Start-Sleep 10; $h2 = Invoke-RestMethod "http://127.0.0.1:8098/hits"
$beats = $h2.'/beat' - $h1.'/beat'
[W]::SetForegroundWindow($h) | Out-Null; Start-Sleep 1
$times = foreach ($i in 1..4) {
  $was = Grab; $t = [Diagnostics.Stopwatch]::StartNew(); [System.Windows.Forms.SendKeys]::SendWait("^{TAB}"); $ms = -1
  while ($t.ElapsedMilliseconds -lt 8000) { $n = Grab; $d = 0; foreach ($k in 0..99) { if ($n[$k] -ne $was[$k]) { $d++ } }; if ($d -gt 15) { $ms = $t.ElapsedMilliseconds; break } }
  $ms; Start-Sleep 25
}
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
"WAKE $name milliseconds until the other page is on screen: $($times -join ', '); hidden page checked in $beats times in 10 seconds"
if (-not $alive) { throw "Bumpyerion stopped" }
if ($times -contains -1) { throw "A hidden page did not come back" }
if ($a -match "live" -and $beats -lt 5) { throw "The hidden page stopped running" }
