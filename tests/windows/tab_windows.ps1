# Runs the real Ferrox: drag a tab out into its own window and back again with the mouse. The page
# must keep running the whole time (it is loaded exactly once). For the build machines on GitHub.
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $exe = "target\release\ferrox.exe"
New-Item -ItemType Directory -Force $cfg | Out-Null
Remove-Item "$cfg\session.json" -ErrorAction SilentlyContinue
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","adblock":false,"free_alerts":[]}'
. "$PSScriptRoot\window.ps1"
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 25
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/live" -Wait; Start-Sleep 7
function Hits { Invoke-RestMethod "http://127.0.0.1:8098/hits" }
function Tabs { $s = Get-Content "$cfg\session.json" -Raw | ConvertFrom-Json; (@($s) + @($s.more | Where-Object { $_ }) | ForEach-Object { @($_.tabs).Count }) -join "+" }
$log = @()
$one = [W]::Windows($p.Id); $log += "Start: $($one.Count) window(s), tabs $(Tabs)"
# The second tab, down into the page.
[W]::Drag($one[0], 340, 18, $one[0], 420, 330); Start-Sleep 6
$two = [W]::Windows($p.Id); $log += "Dragged out: $($two.Count) window(s), tabs $(Tabs)"
$b1 = (Hits).'/beat'; Start-Sleep 3; $h = Hits; $log += "Page loaded $($h.'/live') time(s), still running: $($h.'/beat' -gt $b1)"
$back = $null
if ($two.Count -eq 2) {
  $new = $two | Where-Object { $_ -ne $one[0] }
  # One above the other, so that both tab bars can be seen.
  [W]::SetWindowPos($one[0], [IntPtr]::Zero, 0, 0, 800, 420, 0) | Out-Null
  [W]::SetWindowPos($new, [IntPtr]::Zero, 0, 300, 800, 420, 0) | Out-Null
  Start-Sleep 2
  [W]::Drag($new, 100, 18, $one[0], 500, 18); Start-Sleep 6
  $back = [W]::Windows($p.Id); $log += "Dragged back: $($back.Count) window(s), tabs $(Tabs)"
  $b2 = (Hits).'/beat'; Start-Sleep 3; $h = Hits; $log += "Page loaded $($h.'/live') time(s), still running: $($h.'/beat' -gt $b2)"
}
$alive = -not $p.HasExited
$t = Tabs
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
$log
if (-not $alive) { throw "Ferrox stopped" }
if ($one.Count -ne 1 -or $two.Count -ne 2) { throw "The tab did not get its own window" }
if ($back.Count -ne 1 -or $t -ne "2") { throw "The tab did not join the other window" }
if ($h.'/live' -ne 1) { throw "The page was loaded again" }
