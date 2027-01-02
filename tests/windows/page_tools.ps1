# Mouse gestures, a picture of the whole page, and "Send to phone".
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $u = "http://127.0.0.1:8098"; $pics = "$env:USERPROFILE\Pictures\Bumpyerion"; $bad = @()
New-Item -ItemType Directory -Force $cfg | Out-Null; Remove-Item "$pics\*.png" -ErrorAction SilentlyContinue
. "$PSScriptRoot\window.ps1"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
function Check($ok, $what) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what"; if (-not $ok) { $script:bad += $what } }
function Find($name, $tries = 14) {
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $name
  foreach ($try in 1..$tries) { $e = [System.Windows.Automation.AutomationElement]::FromHandle($h).FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c); if ($e -and $e.Current.BoundingRectangle.Width -gt 0) { return $e.Current.BoundingRectangle }; Start-Sleep -Milliseconds 500 }
}
function Tabs { @((Get-Content "$cfg\session.json" -Raw | ConvertFrom-Json).tabs).Count }
function Swipe($steps) {
  $o = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$o); $x = $o.X + 500; $y = $o.Y + 400; [void][W]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 300
  [W]::mouse_event(8, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 100
  foreach ($s in $steps) { foreach ($i in 1..8) { $x += $s[0]; $y += $s[1]; [W]::MoveTo($x, $y); Start-Sleep -Milliseconds 30 } }
  [W]::mouse_event(16, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 4
}
function Palette($t) { [System.Windows.Forms.SendKeys]::SendWait("^k"); Start-Sleep 2; [System.Windows.Forms.SendKeys]::SendWait($t); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("{ENTER}"); Start-Sleep 3 }
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[]}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":740,"max":false}}'
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru; Start-Sleep 3
$p = Start-Process $exe -PassThru; Start-Sleep 14; $h = [W]::Windows($p.Id)[0]
Start-Process $exe -ArgumentList "$u/spot" -Wait; Start-Sleep 5; $null = Invoke-RestMethod "$u/hits?0"
Swipe @(, @(0, -20)); Check ([int](Invoke-RestMethod "$u/hits")."/spot" -eq 1) "up: reload"
$null = Find "Spot" 2; Check ($null -eq (Find "Block this" 2)) "no menu after a swipe"
[W]::Click($h, 500, 400); Start-Sleep 1; Palette "phone"; Check ($null -ne (Find "QR code")) "the QR code is there"; [W]::Click($h, 300, 500); Start-Sleep 1
Palette "whole page"; foreach ($i in 1..20) { $f = Get-ChildItem "$pics\*.png" -ErrorAction SilentlyContinue | Select-Object -First 1; if ($f) { break }; Start-Sleep 1 }; Start-Sleep 1
if ($f) { $b = [System.Drawing.Image]::FromFile($f.FullName); "Picture: $($b.Width) x $($b.Height)"; Check ($b.Height -eq 5000) "the picture has the whole page"; $b.Dispose() } else { Check $false "a picture of the page" }
Get-Process explorer -ErrorAction SilentlyContinue | Where-Object MainWindowTitle | ForEach-Object { $null = $_.CloseMainWindow() }; Start-Sleep 2
[void][W]::SetForegroundWindow($h); [W]::Click($h, 300, 500); Start-Sleep 1
Swipe @(@(0, 20), @(20, 0)); $null = $p.CloseMainWindow(); if (-not $p.WaitForExit(15000)) { throw "Bumpyerion did not close" }
$s = Get-Content "$cfg\session.json" -Raw; "  left: $s"; Check ($s -notmatch "/spot") "down and right: the tab is closed"
Stop-Process $srv -Force
if ($bad) { throw "Page tools: $($bad -join '; ')" }
