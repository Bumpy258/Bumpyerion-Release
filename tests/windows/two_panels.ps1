# Runs the real app: two side panels, and the right-click menu on icons, links, pictures and text.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","adblock":false,"free_alerts":[],"side_docked":true,"bookmarks_bar":true,"sidebar_sites":[{"name":"One","url":"http://127.0.0.1:8098/panel","mode":"panel"},{"name":"Two","url":"http://127.0.0.1:8098/panel2","mode":"panel"}]}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1280,"h":740,"max":false}}'
. "$PSScriptRoot\window.ps1"
function Hit($k) { [int](Invoke-RestMethod "http://127.0.0.1:8098/hits").$k }
function Colour($x, $y) { ([W]::Film($h, $x, $y, 40)).Trim().Split(":")[-1] }
Remove-Item "$env:USERPROFILE\Downloads\pic.png", "$env:USERPROFILE\Downloads\other.png" -ErrorAction SilentlyContinue
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 20
$h = [W]::Windows($p.Id)[0]
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/pics" -Wait; Start-Sleep 5
# Pictures, one of the page's own site and one of another; then a word.
Add-Type -AssemblyName System.Windows.Forms
$copied = @()
foreach ($y in 254, 394) {
  [System.Windows.Forms.Clipboard]::Clear(); [W]::Right($h, 140, $y); Start-Sleep 2; [W]::Click($h, 210, $y + 18); Start-Sleep 4
  $i = [System.Windows.Forms.Clipboard]::GetImage(); $copied += $(if ($i) { "$($i.Width)x$($i.Height)" } else { "none" })
  [W]::Right($h, 140, $y); Start-Sleep 2; [W]::Click($h, 210, $y + 44); Start-Sleep 4
}
"Copied images: $($copied -join ', ')"
$pics = (Test-Path "$env:USERPROFILE\Downloads\pic.png") -and (Test-Path "$env:USERPROFILE\Downloads\other.png")
[W]::Click($h, 120, 160); [W]::Click($h, 120, 160); Start-Sleep 1; [W]::Right($h, 120, 160); Start-Sleep 2; [W]::Click($h, 190, 178); Start-Sleep 2; $word = Get-Clipboard
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/junk" -Wait; Start-Sleep 5
[W]::Right($h, 140, 150); Start-Sleep 2; [W]::Click($h, 210, 272); Start-Sleep 2; $link = Get-Clipboard
# The second icon: "Open under One".
[W]::Click($h, 22, 158); Start-Sleep 5; [W]::Right($h, 22, 196); Start-Sleep 2; $menu = Look 0 200 500 200; [W]::Click($h, 140, 229); Start-Sleep 6
$up = Colour 300 350; $down = Colour 300 600; $page = Colour 1000 600
[W]::Click($h, 22, 158); Start-Sleep 4; $left = Colour 300 350
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
"Right-click: pictures saved: $pics, word '$word', link '$link'. Panels: up $up, down $down, page $page, after closing the first: $left"
if (-not $alive) { throw "Bumpyerion stopped" }
if ($up -ne "0a64c8" -or $down -ne "0a9632" -or $left -ne "0a9632") { $menu; throw "Two panels did not work" }
if ($copied -contains "none") { throw "Copy image did not work: $copied" }
if (-not $pics -or $word.Trim() -ne "Selectme" -or $link -notlike "http://localhost:8098/real*") { throw "The right-click menu did not work" }
