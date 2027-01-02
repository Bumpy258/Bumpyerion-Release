# A game that isn't from Steam: tabs go to sleep, the game goes first, and all is back to normal after it.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $u = "http://127.0.0.1:8098"; $bad = @()
New-Item -ItemType Directory -Force $cfg, "C:\XboxGames\Bumpy" | Out-Null
function Check($ok, $what) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what"; if (-not $ok) { $script:bad += $what } }
# A very small "game".
# This computer may run its tests with a lower priority.
(Get-Process -Id $PID).PriorityClass = "Normal"
$code = 'using System.Windows.Forms; class G { static void Main() { var f = new Form(); f.Text = "Bumpy Quest"; f.TopMost = true; f.Shown += (s, e) => f.Activate(); Application.Run(f); } }'
Set-Content game.cs $code; & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe "/out:C:\XboxGames\Bumpy\quest.exe" /r:System.Windows.Forms.dll game.cs; Remove-Item game.cs
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[]}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":740,"max":false}}'
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru; Start-Sleep 3
function Parts { @(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | ForEach-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue }) }
function Count { (Parts | Group-Object PriorityClass | Sort-Object Name | ForEach-Object { "$($_.Name) $($_.Count)" }) -join ", " }
$p = Start-Process $exe -PassThru; Start-Sleep 14
Start-Process $exe -ArgumentList "http://127.0.0.2:8098/story" -Wait; Start-Sleep 4; Start-Process $exe -ArgumentList "http://127.0.0.3:8098/story" -Wait; Start-Sleep 4
$n = (Parts).Count; $p.Refresh(); "before: $(Count), Bumpyerion $($p.PriorityClass)"; Check ($p.PriorityClass -eq "Normal") "normal at first"
$g = Start-Process "C:\XboxGames\Bumpy\quest.exe" -PassThru; Start-Sleep 14
$p.Refresh(); "playing: $(Count), Bumpyerion $($p.PriorityClass)"
Check ($p.PriorityClass -eq "BelowNormal" -and -not (Parts | Where-Object PriorityClass -eq "Normal")) "the game goes first"; Check ((Parts).Count -lt $n) "a tab sleeps: $n parts, now $((Parts).Count)"
Stop-Process $g -Force; Start-Sleep 8; $p.Refresh(); "after: $(Count), Bumpyerion $($p.PriorityClass)"
Check ($p.PriorityClass -eq "Normal" -and (Parts | Where-Object PriorityClass -eq "Normal")) "back to normal"
$play = Get-Content "$cfg\play.json" -Raw; "  time: $play"; Check ($play -match "Bumpy Quest") "the game timer knows its name"
$alive = -not $p.HasExited; Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
if (-not $alive) { throw "Bumpyerion stopped" }
if ($bad) { throw "Games: $($bad -join '; ')" }
