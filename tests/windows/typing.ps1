# Runs the real app: typing in the address bar shows the list over the page, and the mouse and keys work in it.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"bookmarks_bar":true,"suggest_web":false,"suggest_ai":false}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":700,"max":false}}'
$now = [int64](([datetime]::UtcNow - [datetime]"1970-01-01").TotalSeconds)
Set-Content "$cfg\history.json" ('[{"title":"","url":"https://www.google.com/search?q=weather+today","time":' + ($now - 60) + '},{"title":"Pictures of cats","url":"http://127.0.0.1:8098/pics","time":' + ($now - 40) + '},{"title":"","url":"https://www.google.com/search?q=old+thing","time":' + ($now - 20) + '}]')
. "$PSScriptRoot\window.ps1"
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 15
$h = [W]::Windows($p.Id)[0]; $bad = @()
function Check($ok, $what) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what"; if (-not $ok) { $script:bad += $what } }
function Keys($k) { [System.Windows.Forms.SendKeys]::SendWait($k); Start-Sleep 1 }
function Now { $s = Get-Content "$cfg\session.json" -Raw | ConvertFrom-Json; $s.tabs[$s.active].url }
function Shot($n) { $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object System.Drawing.Bitmap $s.Width, $s.Height; [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\$n.png"); $script:pic = $b }
function Open3 { Start-Process $exe -ArgumentList "http://127.0.0.1:8098/chat3" -Wait; Start-Sleep 5 }
Open3
# Straight away, so the list is still being made. Row 1 is what was typed, row 2 the page.
[W]::Click($h, 400, 56); Keys "cats"; Start-Sleep 1; Shot "typing-1"
$at = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$at)
$list = $pic.GetPixel($at.X + 600, $at.Y + 100); $page = $pic.GetPixel($at.X + 600, $at.Y + 400); "List $list, page $page"
Check ($list.B -lt 80 -and $page.B -gt 200) "the list is over the page, and the page stays"
[W]::Click($h, 300, 128); Start-Sleep 5; Check ((Now) -eq "http://127.0.0.1:8098/pics") "a click opens the page ($(Now))"
Open3; [W]::Click($h, 400, 56); Keys "pics 8098"; Keys "{DOWN}"; Keys "{ENTER}"; Start-Sleep 4; Check ((Now) -eq "http://127.0.0.1:8098/pics") "arrow and Enter ($(Now))"
Open3; [W]::Click($h, 400, 56); Keys "25*4"; [W]::Click($h, 300, 128); Start-Sleep 2; Check ((Get-Clipboard) -eq "100") "a sum is copied ($(Get-Clipboard))"
# The past searches: remove the newest, then keep typing without another click.
[W]::Click($h, 400, 56); Keys "{DEL}"; Shot "typing-2"
$bar = $null; for ($x = 990; $x -gt 300 -and -not $bar; $x--) { if ([Math]::Abs($pic.GetPixel($at.X + $x, $at.Y + 100).B - $list.B) -le 40 -and $pic.GetPixel($at.X + $x, $at.Y + 130).B -lt 80 -and $pic.GetPixel($at.X + $x + 6, $at.Y + 130).B -gt 200) { $bar = $x } }
"Right edge of the list: $bar"
[W]::Click($h, ($bar - 50), 94); Start-Sleep 2; Shot "typing-3"
$left = Get-Content "$cfg\history.json" -Raw; Check ($left -notmatch "old\+thing" -and $left -match "weather") "the cross removes a search"
Keys "8098 pics"; Keys "{DOWN}"; Keys "{ENTER}"; Start-Sleep 4; Check ((Now) -eq "http://127.0.0.1:8098/pics") "the bar still has the keyboard ($(Now))"
# Real answers from Google, and the best one in grey: Tab takes it, so Enter searches the whole thing.
$set = Get-Content "$cfg\settings.json" -Raw | ConvertFrom-Json; $null = $p.CloseMainWindow(); Start-Sleep 4; Stop-Process $p -Force -ErrorAction SilentlyContinue
$set.suggest_web = $true; $set | ConvertTo-Json -Depth 8 | Set-Content "$cfg\settings.json"
$p = Start-Process $exe -PassThru; Start-Sleep 12; $h = [W]::Windows($p.Id)[0]
[W]::Click($h, 400, 56); Keys "great expecta"; Start-Sleep 4; Shot "typing-4"; Keys "{TAB}"; Keys "{ENTER}"; Start-Sleep 6
Check ((Now) -match 'great(\+|%20|%2B)expectations') "Google's suggestions are there, and Tab takes the best one ($(Now))"
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
if (-not $alive) { throw "Bumpyerion stopped" }
if ($bad) { throw "Typing: $($bad -join '; ')" }
