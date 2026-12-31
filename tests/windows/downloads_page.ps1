# The list of downloads is still there after a restart, shows on its page, and a file can be dragged out to a folder.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $dl = "$env:USERPROFILE\Downloads"; $u = "http://127.0.0.1:8098"
New-Item -ItemType Directory -Force $cfg, $dl, "C:\drop" | Out-Null; Remove-Item "$dl\page.zip" -ErrorAction SilentlyContinue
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
Run; Start-Process $exe -ArgumentList "$u/f/page.zip" -Wait; Start-Sleep 28
$null = $p.CloseMainWindow(); if (-not $p.WaitForExit(15000)) { throw "Bumpyerion did not close" }
$list = Get-Content "$cfg\downloads.json" -Raw | ConvertFrom-Json; "Saved: $($list | ConvertTo-Json -Compress)"
Check ($list[-1].name -eq "page.zip" -and $list[-1].ok -and $list[-1].size -eq 600000 -and $list[-1].at -gt 1e9) "the download is remembered"
Run; [W]::Click($h, 300, 300); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("^j"); Start-Sleep 3; Shot "dlpage-1"
$row = Find "page.zip"; "Row: $row"; Check ($null -ne $row -and $null -ne (Find "Today")) "the page shows it after a restart"
if ($row) {
  Start-Process explorer "C:\drop"; Start-Sleep 6
  $w = Get-Process explorer | ForEach-Object { [W]::Windows($_.Id) } | Where-Object { $b = New-Object System.Text.StringBuilder 200; [System.Windows.Automation.AutomationElement]::FromHandle($_).Current.Name -match "drop" } | Select-Object -First 1
  if ($w) {
    [void][W]::SetWindowPos($w, [IntPtr]::Zero, 630, 60, 380, 560, 0x0040); Start-Sleep 2; [void][W]::SetForegroundWindow($h); Start-Sleep 1
    $x = [int]($row.X + 20); $y = [int]($row.Y + $row.Height / 2); [void][W]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 400
    [W]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 200
    foreach ($i in 1..40) { [W]::MoveTo([int]($x + (880 - $x) * $i / 40), [int]($y + (420 - $y) * $i / 40)); Start-Sleep -Milliseconds 40 }
    Shot "dlpage-2"; Start-Sleep 1; [W]::LetGo(); Start-Sleep 4; Shot "dlpage-3"
    Check (Test-Path "C:\drop\page.zip") "dragged out into a folder"
    Check (Test-Path "$dl\page.zip") "and the first one is still there"
  } else { "No window for the folder on this computer: the drag was not tried" }
  [void][W]::SetForegroundWindow($h); [W]::Click($h, 300, 20); Start-Sleep 1
}
$alive = -not $p.HasExited; Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
if (-not $alive) { throw "Bumpyerion stopped" }
if ($bad) { throw "Downloads: $($bad -join '; ')" }
