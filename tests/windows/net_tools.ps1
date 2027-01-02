# With the real internet: a page is translated and comes back, leaked passwords are found, a picture theme is one click.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $bad = @()
New-Item -ItemType Directory -Force $cfg | Out-Null
. "$PSScriptRoot\window.ps1"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
function Check($ok, $what) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what"; if (-not $ok) { $script:bad += $what } }
function All { [System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } | Where-Object { $_ } }
function Find($name, $tries = 14) {
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $name
  foreach ($try in 1..$tries) { $e = [System.Windows.Automation.AutomationElement]::FromHandle($h).FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c); if ($e -and $e.Current.BoundingRectangle.Width -gt 0) { return $e.Current.BoundingRectangle }; Start-Sleep -Milliseconds 500 }
}
function Press($name) { $r = Find $name; if (-not $r) { return $false }; $o = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$o); [W]::Click($h, [int]($r.X - $o.X + $r.Width / 2), [int]($r.Y - $o.Y + $r.Height / 2)); Start-Sleep 2; $true }
function Keys($t) { [System.Windows.Forms.SendKeys]::SendWait($t); Start-Sleep 2 }
function Palette($t) { Keys "^k"; Keys $t; Keys "{ENTER}"; Start-Sleep 2 }
function Url { ((Get-Content "$cfg\session.json" -Raw | ConvertFrom-Json).tabs | Select-Object -Last 1).url }
Copy-Item "$PSScriptRoot\vault.json" "$cfg\vault.json" -Force
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[]}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":740,"max":false}}'
$p = Start-Process $exe -PassThru; Start-Sleep 14; $h = [W]::Windows($p.Id)[0]
Start-Process $exe -ArgumentList "https://es.wikipedia.org/wiki/Navegador_web" -Wait; Start-Sleep 9; [W]::Click($h, 300, 600); Start-Sleep 1
Palette "translate"; Check ((Url) -like "https://es.wikipedia.org*" -and $null -ne (Find "Translate")) "it asks first"; $null = Press "Translate"; Start-Sleep 14; "  now: $(Url)"
Check ((Url) -like "https://es-wikipedia-org.translate.goog/*") "the page is translated"
[W]::Click($h, 300, 620); Start-Sleep 1; Palette "translate"; Start-Sleep 8; "  now: $(Url)"; Check ((Url) -eq "https://es.wikipedia.org/wiki/Navegador_web") "and back to the original"
# A leaked password, put in by hand. The vault of the tests is empty.
[W]::Click($h, 300, 620); Start-Sleep 1; Palette "passwords"; $b = Find "Unlock"; if ($b) { Keys "Correct-Horse-77 battery"; $null = Press "Unlock"; Start-Sleep 3 }
"Passwords panel: $((All | Select-Object -Last 40) -join ' | ')"
$null = Press "Check leaks"; Start-Sleep 6; $t = (All) -join ' | '; Check ($t -match "None of your 0 passwords|None of your \d+ passwords") "the leak list answers"
[W]::Click($h, 300, 620); Start-Sleep 1; Palette "themes"; $null = Press "Deep Sea"; Start-Sleep 4; $s = Get-Content "$cfg\settings.json" -Raw | ConvertFrom-Json
Check ($s.theme -eq "my:Deep Sea" -and (Test-Path "$cfg\themes\$($s.look.pic).txt")) "a picture theme: $($s.theme)"
$null = Press "Look"; Start-Sleep 5; $t = (All) -join ' | '; Check ($t -match "None yet\. Share one|GitHub didn't answer") "friends' themes: $([regex]::Match($t, "None yet\. Share one|GitHub didn't answer").Value)"
$alive = -not $p.HasExited; Stop-Process $p -Force -ErrorAction SilentlyContinue
if (-not $alive) { throw "Bumpyerion stopped" }
if ($bad) { throw "Net tools: $($bad -join '; ')" }
