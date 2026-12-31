# Runs the real app: grey words in a text box (Tab takes them), a line under a mistake, and a click that repairs it.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"grammar":true}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":740,"max":false}}'
. "$PSScriptRoot\window.ps1"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
$bad = @()
function Check($ok, $what) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what"; if (-not $ok) { $script:bad += $what } }
function Wrote($k) { [int](Invoke-RestMethod "http://127.0.0.1:8098/hits")."/wrote-$k" -gt 0 }
function Keys($k) { foreach ($c in [regex]::Matches($k, '\{.*?\}|\^.|.')) { [System.Windows.Forms.SendKeys]::SendWait($c.Value); Start-Sleep -Milliseconds 40 }; Start-Sleep -Milliseconds 700 }
function Shot($n) { $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object System.Drawing.Bitmap $s.Width, $s.Height; [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\$n.png"); $script:pic = $b }
function Find($name) {
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $name
  foreach ($try in 1..12) { $e = [System.Windows.Automation.AutomationElement]::FromHandle($h).FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c); if ($e) { return $e.Current.BoundingRectangle }; Start-Sleep -Milliseconds 500 }
}
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru; Start-Sleep 3
$p = Start-Process $exe -PassThru; Start-Sleep 15; $h = [W]::Windows($p.Id)[0]
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/type" -Wait; Start-Sleep 5
$box = Find "thebox"; "Text box: $box"; $o = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$o)
[W]::Click($h, ($box.X - $o.X + 300), ($box.Y - $o.Y + 70)); Start-Sleep 1
Keys "thank y"; Shot "words-1"; Keys "{TAB}"; Check (Wrote "thank_you") "Tab finishes the word"
Keys " teh cat"; Start-Sleep 5; Shot "words-2"
$red = 0; for ($x = 100; $x -lt 170; $x++) { foreach ($y in 20..34) { $c = $pic.GetPixel([int]($box.X + $x), [int]($box.Y + $y)); if ($c.R -gt 200 -and $c.G -lt 120 -and $c.B -lt 130) { $red++ } } }; "Red dots under the word: $red"
Check ($red -gt 20) "a line under the mistake"
[W]::Click($h, [int]($box.X - $o.X + 126), [int]($box.Y - $o.Y + 14)); Start-Sleep 1; Shot "words-3"
$fix = Find "the"; "The fix: $fix"
if ($fix) { [W]::Click($h, [int]($fix.X - $o.X + $fix.Width / 2), [int]($fix.Y - $o.Y + $fix.Height / 2)); Start-Sleep 1 }
Check (Wrote "thank_you_the_cat") "a click repairs it"
Keys "^a"; Keys "zorblax one"; foreach ($i in 1..3) { Keys "^a"; Keys "{BACKSPACE}"; Keys "zorblax one" }; Keys "^a"; Keys "{BACKSPACE}"; Keys "zorb"; Keys "{TAB}"; Start-Sleep 1
$words = Get-Content "$cfg\words.json" -Raw; "Learned: $words"; Check ($words -match '"zorblax":[34]') "learns a word you use often"
$mb = [int]((Get-Process -Id $p.Id).PrivateMemorySize64 / 1MB); "Memory of the app with the check on: $mb MB"
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
if (-not $alive) { throw "Bumpyerion stopped" }
if ($bad) { throw "Words: $($bad -join '; ')" }
