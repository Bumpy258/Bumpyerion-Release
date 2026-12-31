# The note on an article: it shows, "Hide" hides it, and "Not on this site" is remembered.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $u = "http://127.0.0.1:8098"
New-Item -ItemType Directory -Force $cfg | Out-Null
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"warn":["left","right"]}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":740,"max":false}}'
. "$PSScriptRoot\window.ps1"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$bad = @()
function Check($ok, $what) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what"; if (-not $ok) { $script:bad += $what } }
function Find($name, $tries = 14) {
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $name
  foreach ($try in 1..$tries) { $e = [System.Windows.Automation.AutomationElement]::FromHandle($h).FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c); if ($e -and $e.Current.BoundingRectangle.Width -gt 0) { return $e.Current.BoundingRectangle }; Start-Sleep -Milliseconds 500 }
}
function Press($r) { $o = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$o); [W]::Click($h, [int]($r.X - $o.X + $r.Width / 2), [int]($r.Y - $o.Y + $r.Height / 2)); Start-Sleep 2 }
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru; Start-Sleep 3
$p = Start-Process $exe -PassThru; Start-Sleep 15; $h = [W]::Windows($p.Id)[0]
Start-Process $exe -ArgumentList "$u/story" -Wait; Start-Sleep 5
$b = Find "Hide"; Check ($null -ne $b) "the note is there"; if ($b) { Press $b }; Check ($null -eq (Find "Hide" 2)) "Hide hides it"
Start-Process $exe -ArgumentList "$u/story?2" -Wait; Start-Sleep 5
$b = Find "Not on this site"; if ($b) { Press $b }; $set = Get-Content "$cfg\settings.json" -Raw | ConvertFrom-Json
Check ($set.site_prefs.'127.0.0.1'.warn_off -eq $true) "Not on this site is remembered"
Start-Process $exe -ArgumentList "$u/story?3" -Wait; Start-Sleep 5; Check ($null -eq (Find "Hide" 2)) "and it stays away"
$alive = -not $p.HasExited; Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
if (-not $alive) { throw "Bumpyerion stopped" }
if ($bad) { throw "Warnings: $($bad -join '; ')" }
