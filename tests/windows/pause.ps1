# Runs the real Bumpyerion: a download can be paused and goes on later, also when its tab was closed.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $dl = "$env:USERPROFILE\Downloads"
New-Item -ItemType Directory -Force $cfg, $dl | Out-Null
Remove-Item "$cfg\session.json", "$dl\*b.zip*", "$dl\*.crdownload", "$dl\*.partial" -ErrorAction SilentlyContinue
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","adblock":false,"free_alerts":[],"same_name":"replace","panel_pinned":true}'
. "$PSScriptRoot\window.ps1"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
function Press($name) {
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $name
  foreach ($try in 1..20) {
    foreach ($e in [System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll([System.Windows.Automation.TreeScope]::Descendants, $c)) {
      try { $e.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); return "pressed $name" } catch { }
    }
    Start-Sleep -Milliseconds 500
  }
  "no button $name"
}
function Part { $f = Get-ChildItem $dl | Where-Object { $_.Name -like "*b.zip*" -or $_.Extension -in ".crdownload", ".partial" }; ($f | ForEach-Object { "$($_.Name):$($_.Length)" }) -join ", " }
function Good { (Test-Path "$dl\b.zip") -and (Get-FileHash "$dl\b.zip" -ErrorAction SilentlyContinue).Hash -eq $want }
python -c "open('want.bin','wb').write(bytes((i // 1000) % 251 for i in range(3000000)))"; $want = (Get-FileHash want.bin).Hash
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 25
$h = [W]::Windows($p.Id)[0]
$ok = foreach ($close in $false, $true) {
  Start-Process $exe -ArgumentList "http://127.0.0.1:8098/dl" -Wait; Start-Sleep 8
  $a = Press "Pause"; Start-Sleep 3; $s1 = Part
  if ($close) { [W]::Click($h, 300, 500); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait("^w") }
  Start-Sleep 35; $s2 = Part
  if ($close) { [System.Windows.Forms.SendKeys]::SendWait("^j"); Start-Sleep 3 } # the click on the page closed the little box
  $b = Press "Resume"; Start-Sleep 30; $g = Good
  $r = (Invoke-RestMethod "http://127.0.0.1:8098/hits").range
  Write-Host "Paused (tab closed: $close): $a, $s1, 35 seconds later $s2, $b, 30 seconds later $(Part), whole file: $g, went on from byte: $r"
  $g -and $s1 -eq $s2 -and $a -like "pressed*" -and $b -like "pressed*"
  Remove-Item "$dl\b.zip" -ErrorAction SilentlyContinue
}
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
if (-not $alive) { throw "Bumpyerion stopped" }
if ($ok -contains $false) { throw "Pause or resume did not work" }
