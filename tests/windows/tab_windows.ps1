# Runs the real Bumpyerion: drag a tab out into its own window and back again with the mouse. The page
# must keep running the whole time (it is loaded exactly once). For the build machines on GitHub.
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $exe = "target\release\bumpyerion.exe"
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
# The floating tab: beside the mouse, drawn, and gone after Esc (which also cancels the drag).
[W]::Pull($one[0], 340, 18, 420, 330); Start-Sleep 2
$at = [System.Windows.Forms.Cursor]::Position
$pic = Look ($at.X + 14) ($at.Y + 10) 220 38
[W]::MoveTo($at.X + 90, $at.Y + 60); Start-Sleep -Milliseconds 700
$pic2 = Look ($at.X + 104) ($at.Y + 70) 220 38
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1; [W]::LetGo(); Start-Sleep 3
$log += "Floating tab:"; $log += $pic; $log += "after moving on:"; $log += $pic2
$log += "After Esc: $([W]::Windows($p.Id).Count) window(s), tabs $(Tabs)"
$esc = [W]::Windows($p.Id).Count -eq 1 -and (Tabs) -eq "2"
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
$t = Tabs
# Let go at the left edge of the screen: the new window goes to that corner and fills the height.
$snap = "no window"; $snapped = $false
if ($back.Count -eq 1) {
  [W]::Pull($back[0], 340, 18, 420, 330); Start-Sleep 1; [W]::MoveTo(300, 500); Start-Sleep -Milliseconds 400; [W]::MoveTo(0, 520); Start-Sleep 1; [W]::LetGo(); Start-Sleep 6
  $n = [W]::Windows($p.Id) | Where-Object { $_ -ne $back[0] } | Select-Object -First 1
  if ($n) {
    $r = New-Object W+R; [W]::GetWindowRect($n, [ref]$r) | Out-Null; $wa = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    $snap = "$($r.L),$($r.T) $($r.Rt - $r.L)x$($r.B - $r.T) on a work area of $($wa.Width)x$($wa.Height)"
    $snapped = [Math]::Abs($r.L) -le 10 -and [Math]::Abs($r.T) -le 10 -and [Math]::Abs($r.B - $r.T - $wa.Height) -le 20
  }
}
$log += "Dropped at the edge: $snap"
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
$log
if (-not $alive) { throw "Bumpyerion stopped" }
foreach ($x in @(, $pic) + @(, $pic2)) { if (($x[0].ToCharArray() | Where-Object { $_ -in '#', '%', '@' }).Count -lt 40) { throw "No floating tab at the mouse" }; if (-not (($x[2..7] -join "") -match "[#%@]")) { throw "The floating tab is empty" } }
if (-not $esc) { throw "Esc did not cancel the drag" }
if ($one.Count -ne 1 -or $two.Count -ne 2) { throw "The tab did not get its own window" }
if ($back.Count -ne 1 -or $t -ne "2") { throw "The tab did not join the other window" }
if ($h.'/live' -ne 1) { throw "The page was loaded again" }
if (-not $snapped) { throw "The window did not fill its side of the screen" }
