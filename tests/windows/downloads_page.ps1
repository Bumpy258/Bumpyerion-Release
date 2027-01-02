# The list of downloads is still there after a restart, shows on its page.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $dl = "$env:USERPROFILE\Downloads"; $u = "http://127.0.0.1:8098"
New-Item -ItemType Directory -Force $cfg, $dl | Out-Null; Remove-Item "$dl\a.zip" -ErrorAction SilentlyContinue
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","adblock":false,"free_alerts":[],"same_name":"replace"}'
Set-Content "$cfg\session.json" "{`"tabs`":[{`"url`":`"$u/chat`",`"title`":`"chat`"}],`"active`":0,`"place`":{`"x`":0,`"y`":0,`"w`":620,`"h`":700,`"max`":false}}"
. "$PSScriptRoot\window.ps1"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
$bad = @()
function Check($ok, $what) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what"; if (-not $ok) { $script:bad += $what } }
function Shot($n) { $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object System.Drawing.Bitmap $s.Width, $s.Height; [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\$n.png") }
function Find($name) {
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $name
  foreach ($try in 1..16) { $e = [System.Windows.Automation.AutomationElement]::FromHandle($h).FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c); if ($e -and $e.Current.BoundingRectangle.Width -gt 0) { return $e.Current.BoundingRectangle }; Start-Sleep -Milliseconds 500 }
}
function Run { $script:p = Start-Process $exe -PassThru; Start-Sleep 15; $script:h = [W]::Windows($p.Id)[0] }
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru; Start-Sleep 3
Run; Start-Process $exe -ArgumentList "$u/f/a.zip" -Wait; Start-Sleep 28
$null = $p.CloseMainWindow(); if (-not $p.WaitForExit(15000)) { throw "Bumpyerion did not close" }
$list = Get-Content "$cfg\downloads.json" -Raw | ConvertFrom-Json; "Saved: $($list | ConvertTo-Json -Compress)"
Check ($list[-1].name -eq "a.zip" -and $list[-1].ok -and $list[-1].size -eq 600000 -and $list[-1].at -gt 1e9) "the download is remembered"
Run; [W]::Click($h, 300, 300); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("^j"); Start-Sleep 3; Shot "dlpage-1"
$row = Find "a.zip"; "Row: $row"; Check ($null -ne $row -and $null -ne (Find "Today")) "the page shows it after a restart"
$null = $p.CloseMainWindow(); $null = $p.WaitForExit(9000)
foreach ($way in "plain", "shared", "own") {
  $env:FERROX_DRAG = $way; Remove-Item "$cfg\problems.log" -ErrorAction SilentlyContinue
  Run; [W]::Click($h, 300, 300); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("^j"); Start-Sleep 3; $row = Find "a.zip"
  # A small window that takes files.
  New-Item -ItemType Directory -Force C:\drop | Out-Null; Remove-Item C:\drop\got.txt -ErrorAction SilentlyContinue
  Set-Content drop.ps1 'Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.Text = "drophere"; $f.StartPosition = "Manual"; $f.SetBounds(680, 150, 300, 400); $f.TopMost = $true; $f.AllowDrop = $true; $f.Add_DragEnter({ $_.Effect = "Copy" }); $f.Add_DragDrop({ Set-Content C:\drop\got.txt ($_.Data.GetData("FileDrop") -join "|") }); [Windows.Forms.Application]::Run($f)'
  $d = Start-Process powershell -ArgumentList "-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File", "$PWD\drop.ps1" -WindowStyle Hidden -PassThru; Start-Sleep 6
  # That took the page away: open it again.
  [void][W]::SetForegroundWindow($h); [W]::Click($h, 300, 300); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("^j"); Start-Sleep 3; $row = Find "a.zip"; "Row: $row"
  $x = [int]($row.X + 20); $y = [int]($row.Y + $row.Height / 2); [void][W]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 400
  [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 200
  foreach ($i in 1..40) { [W]::MoveTo([int]($x + (830 - $x) * $i / 40), [int]($y + (350 - $y) * $i / 40)); Start-Sleep -Milliseconds 40 }
  Shot "dlpage-$way"; Start-Sleep 1; [W]::LetGo(); Start-Sleep 3
  $got = if (Test-Path C:\drop\got.txt) { Get-Content C:\drop\got.txt } else { "nothing" }; "Dropped: $got"; Get-ChildItem $cfg -Filter *log* | ForEach-Object { Get-Content $_.FullName -Tail 4 }
  "$way :"; Check ($got -match "a\.zip$") "dragged out into another window"; Check (Test-Path "$dl\a.zip") "and the file is still there"
  Stop-Process $d -Force -ErrorAction SilentlyContinue; [void][W]::SetForegroundWindow($h); Start-Sleep 1
  [System.Windows.Forms.SendKeys]::SendWait("^t"); Start-Sleep 3; Check (-not $p.HasExited -and $p.Responding) "Bumpyerion goes on after the drag"
  Stop-Process $p -Force; Start-Sleep 3
}
$alive = -not $p.HasExited; Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
if ($bad) { throw "Downloads: $($bad -join '; ')" }
