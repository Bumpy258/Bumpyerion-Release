# Runs the real app: a site with an unknown certificate asks first, "Continue anyway" is remembered for that certificate
# only, and a site without any secure connection can be tried the old way. And: a video and a page come back where they were.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"bookmarks_bar":true}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":740,"max":false}}'
. "$PSScriptRoot\window.ps1"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
function Press($name) {
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $name
  foreach ($try in 1..16) {
    foreach ($e in [System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll([System.Windows.Automation.TreeScope]::Descendants, $c)) {
      try { $e.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); return $true } catch { }
    }
    Start-Sleep -Milliseconds 500
  }
  $false
}
$bad = @()
function Check($ok, $what) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what"; if (-not $ok) { $script:bad += $what } }
function Hits { Invoke-RestMethod "http://127.0.0.1:8098/hits" }
function Hit($k) { [int](Hits).$k }
function Shot($n) { $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object System.Drawing.Bitmap $s.Width, $s.Height; [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\$n.png") }
function Serve($n) {
  if ($script:srv) { Stop-Process $script:srv -Force; Start-Sleep 1 }
  & openssl req -x509 -newkey rsa:2048 -nodes -days 30 -subj "/CN=test$n" -addext "subjectAltName=IP:127.0.0.6" -keyout "bad$n.key" -out "bad$n.crt" 2>"openssl.txt"
  if (-not (Test-Path "bad$n.crt")) { Get-Content openssl.txt; throw "no certificate" }
  $env:BADCERT = "bad$n"; $script:srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru -RedirectStandardError "server$n.txt"; Start-Sleep 5
  if ($script:srv.HasExited) { Get-Content "server$n.txt" | Select-Object -Last 4; throw "the test server stopped" }
}
function Run { $script:p = Start-Process $exe -PassThru; Start-Sleep 15; $script:h = [W]::Windows($p.Id)[0] }
function Open($u) { Start-Process $exe -ArgumentList $u -Wait; Start-Sleep 7 }
function Quit { $null = $p.CloseMainWindow(); Start-Sleep 5; if (-not $p.HasExited) { Stop-Process $p -Force }; Start-Sleep 2 }
# The web server of Windows sits on these ports here.
Stop-Service W3SVC, WAS -Force -ErrorAction SilentlyContinue; $null = net stop http /y 2>&1
Serve 1; Run
Open "https://127.0.0.6/cert"; Shot "cert-1"
Check ((Hit "/cert") -eq 0) "an unknown certificate asks first"
$b = Press "Continue anyway"; Start-Sleep 5; Shot "cert-2"
Check ($b -and (Hit "/cert") -ge 1) "continue opens it (button $b)"
$k = ((Get-Content "$cfg\settings.json" -Raw | ConvertFrom-Json).site_prefs)."127.0.0.6".cert_ok
Check ($k.Length -eq 64) "and is remembered"
Quit; Run; $n = Hit "/cert"; Open "https://127.0.0.6/cert"
Check ((Hit "/cert") -gt $n) "after a restart it opens without a question"
Quit; Serve 2; Run; Open "https://127.0.0.6/cert"; Shot "cert-3"
Check ((Hit "/cert") -eq 0) "another certificate: asks again"
$b = Press "Go back"; Start-Sleep 3; Check ($b -and (Hit "/cert") -eq 0) "go back (button $b)"
Open "https://127.0.0.5/plain"; Start-Sleep 6; Shot "cert-4"; $n = Hit "/plain"
$b = Press "Continue anyway"; Start-Sleep 5; Check ($b -and (Hit "/plain") -gt $n) "no secure connection: the old way (button $b)"
# The spot: second 40 of the video, and down the page.
Open "http://127.0.0.1:8098/spot"; [W]::Click($h, 300, 260); Start-Sleep 9
Check ((Hit "/spot-late-plays-down") -ge 1) "the video plays"
Quit; $t = (Get-Content "$cfg\session.json" -Raw | ConvertFrom-Json).tabs | Where-Object url -Match "spot"; "Saved: second $($t.at), $($t.down) down"
$null = Invoke-RestMethod "http://127.0.0.1:8098/hits?0"; Run; Start-Sleep 6; Shot "spot"
"After the restart: $((Hits | ConvertTo-Json -Compress))"
Check ((Hit "/spot-late-paused-down") -ge 3 -and (Hit "/spot-late-plays-down") -eq 0) "it is back at the same spot, and quiet"
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
if (-not $alive) { throw "Bumpyerion stopped" }
if ($bad) { throw "Not right: $($bad -join '; ')" }
