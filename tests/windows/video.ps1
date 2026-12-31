# Runs the real app: a video can be clicked although the page put an ad layer on top. Three clicks each, no ad may open.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"alerts_off":["popup"],"bookmarks_bar":true}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":740,"max":false}}'
. "$PSScriptRoot\window.ps1"
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
# How long a start takes: the first one is cold.
foreach ($n in 1..3) {
  $t = Get-Date; $q = Start-Process $exe -PassThru -RedirectStandardError "err$n.txt"
  while ([W]::Windows($q.Id).Count -eq 0) { Start-Sleep -Milliseconds 20 }
  $win = [int]((Get-Date) - $t).TotalMilliseconds; Start-Sleep 12
  "Start ${n}: window after $win ms, " + ((Get-Content "err$n.txt") -join ", ")
  $null = $q.CloseMainWindow(); Start-Sleep 5; if (-not $q.HasExited) { Stop-Process $q -Force }; Start-Sleep 2
}
$p = Start-Process $exe -PassThru
Start-Sleep 15
$h = [W]::Windows($p.Id)[0]
$bad = @()
foreach ($t in "page-plain", "in-plain", "page-link", "page-layer", "page-hold", "in-link", "in-layer", "in-hold", "over-link", "over-layer", "over-stay", "in-full") {
  Start-Process $exe -ArgumentList "http://127.0.0.1:8098/video?$t" -Wait; Start-Sleep 5
  foreach ($i in 1..3) { [W]::Click($h, 300, 260); Start-Sleep 1.5 }
  $k = Invoke-RestMethod "http://127.0.0.1:8098/hits"
  $c = [int]$k."/click-$t"; $a = [int]$k."/ad-$t"; $pl = [int]$k."/playing-$t"
  "Video ${t}: clicks that arrived $c of 3, played $pl, ads $a"
  if ($t -eq "in-full") { "Full screen: $([int]$k."/full-$t")"; if ([int]$k."/full-$t" -eq 0) { $bad += "full screen" } }
  if ($c -lt 2 -or $pl -lt 1 -or $a -gt 0) { $bad += $t }
}
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
if (-not $alive) { throw "Bumpyerion stopped" }
if ($bad) { throw "Clicks on the video did not work: $bad" }
