# Runs the real app: a sign-in in two steps with plain buttons is offered for saving, saved with the right
# name, and filled in later from the list under the box. vault.json is an empty test vault.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Copy-Item "$PSScriptRoot\vault.json" "$cfg\vault.json" -Force
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","adblock":false,"free_alerts":[],"bookmarks_bar":true}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":640,"max":false}}'
. "$PSScriptRoot\window.ps1"
function Hit($k) { [int](Invoke-RestMethod "http://127.0.0.1:8098/hits").$k }
function Write-Keys($t) { [System.Windows.Forms.SendKeys]::SendWait($t); Start-Sleep 1 }
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 25
$h = [W]::Windows($p.Id)[0]
$before = (Get-FileHash "$cfg\vault.json").Hash
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/login" -Wait; Start-Sleep 6
[W]::Click($h, 106, 187); Start-Sleep 1; Write-Keys "me@mail.com"
[W]::Click($h, 100, 332); Start-Sleep 4; $second = Hit "/login2"
[W]::Click($h, 106, 187); Start-Sleep 1; Write-Keys "Hunter-22-secret"
[W]::Click($h, 100, 332); Start-Sleep 5; $asked = Look 640 100 384 260
[W]::Click($h, 810, 235); Start-Sleep 1; Write-Keys "Correct-Horse-77 battery"; Write-Keys "{ENTER}"; Start-Sleep 4
$saved = (Get-FileHash "$cfg\vault.json").Hash -ne $before
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/login2" -Wait; Start-Sleep 6
if (-not $saved) { "When it should ask:"; $asked; "After that:"; Look 0 0 1000 700 }
$typed = Hit "/got-Hunter-22-secret"
[W]::Click($h, 106, 187); Start-Sleep 3; [W]::Click($h, 140, 222); Start-Sleep 4
$filled = Hit "/got-Hunter-22-secret"
# Is it in a known leak? This asks the real list.
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
function All { [System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name } }
[W]::Click($h, 700, 500); Start-Sleep 1; Write-Keys "^k"; Start-Sleep 1; Write-Keys "passwords"; Write-Keys "{ENTER}"; Start-Sleep 3
foreach ($i in 1..20) { $b = All | Where-Object { $_.Current.Name -eq "Check leaks" -and $_.Current.BoundingRectangle.Width -gt 0 } | Select-Object -First 1; if ($b) { break }; Start-Sleep 1 }
if ($b) { $r = $b.Current.BoundingRectangle; "Button at $r"; $o = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$o); [W]::Click($h, [int]($r.X - $o.X + $r.Width / 2), [int]($r.Y - $o.Y + $r.Height / 2)) }
Start-Sleep 1; "Right after: $((All | ForEach-Object { $_.Current.Name } | Where-Object { $_ -match "leak|Checking" }) -join " | ")"; Start-Sleep 12
$leak = [regex]::Match(((All | ForEach-Object { $_.Current.Name }) -join " | "), "None of your 1 passwords are in a known leak|1 of 1 were in a known leak|The leak list didn't answer").Value; "Leak check: $leak"; if (-not $leak) { "On screen: $((All | ForEach-Object { $_.Current.Name }) -join " | ")" }
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
"Passwords: second page $second, saved: $saved, typed $typed time(s), then filled in: $($filled -gt $typed)"
if (-not $alive) { throw "Bumpyerion stopped" }
if (-not $saved) { throw "The password was not saved" }
if ($filled -le $typed) { throw "The password was not filled in" }

if ($leak -notmatch "of your 1|1 of 1") { throw "The leak check gave no answer" }
