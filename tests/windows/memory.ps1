# How much memory Bumpyerion and its web engine use (Task Manager's number: private working set), step by
# step, with real websites. Then opens and closes many tabs and windows to see if it is given back.
param([string]$exe = "target\release\bumpyerion.exe", [string]$name = "this version")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Remove-Item "$cfg\session.json" -ErrorAction SilentlyContinue
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"side_docked":false,"sidebar_open":"panel","sidebar_sites":[{"name":"Discord","url":"https://discord.com/login","mode":""}],"keep_sites":["https://discord.com/login"]}'
. "$PSScriptRoot\window.ps1"
Add-Type 'using System; using System.Runtime.InteropServices; public class S { [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c); }' -ErrorAction SilentlyContinue
function Sizes {
  $all = Get-CimInstance Win32_Process; $priv = @{}
  Get-CimInstance Win32_PerfRawData_PerfProc_Process | ForEach-Object { $priv[[int]$_.IDProcess] = $_.WorkingSetPrivate / 1MB }
  $ids = @($p.Id); do { $n = $ids.Count; $ids = @($all | Where-Object { $_.ProcessId -in $ids -or $_.ParentProcessId -in $ids } | ForEach-Object { [int]$_.ProcessId }) } while ($ids.Count -ne $n)
  $by = @{}; $tot = 0
  foreach ($q in $all | Where-Object { $_.ProcessId -in $ids }) {
    $k = if ($q.Name -match "^(ferrox|bumpyerion).exe$") { "ferrox" } elseif ($q.CommandLine -match "--type=([\w-]+)") { if ($q.CommandLine -match "utility-sub-type=\w+\.\w+\.(\w+)") { $Matches[1] } else { $Matches[1] } } else { "engine" }
    $m = $priv[[int]$q.ProcessId]; $tot += $m; $by[$k] = @($by[$k]) + [int]$m | Where-Object { $_ -ne $null }
  }
  @{ total = [int]$tot; text = (($by.GetEnumerator() | Sort-Object Name | ForEach-Object { "$($_.Name) $(@($_.Value | Sort-Object -Descending) -join '+')" }) -join ", ") }
}
function Say($what) { $s = Sizes; "MEM {0,-13} {1,-32} {2,5} MB   {3}" -f $name, $what, $s.total, $s.text }
function Go($u) { Start-Process $exe -ArgumentList $u -Wait }
function Keys($h, $k) { [W]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 300; [System.Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds 900 }
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
$p = Start-Process $exe -PassThru
Start-Sleep 30; Say "start page only"
Go "https://www.youtube.com/"; Start-Sleep 20; Say "+ YouTube"
Go "https://store.steampowered.com/"; Start-Sleep 20; Say "+ Steam store"
Go "https://en.wikipedia.org/wiki/Video_game"; Start-Sleep 60; Say "+ Wikipedia (1 minute later)"
$h = [W]::Windows($p.Id)[0]
[W]::Click($h, 22, 158); Start-Sleep 15; Say "+ Discord panel open"
Go "http://127.0.0.1:8098/chat3"; Start-Sleep 45; Say "panel kept, small page in front"
Keys $h "^n"; Start-Sleep 25; "MEM $name windows: $([W]::Windows($p.Id).Count)"; Say "+ second window"
Keys ([W]::Windows($p.Id)[0]) "^n"; Start-Sleep 25; "MEM $name windows: $([W]::Windows($p.Id).Count)"; Say "+ third window"
foreach ($w in [W]::Windows($p.Id) | Where-Object { $_ -ne $h }) { [W]::PostMessage($w, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null; Start-Sleep 2 }
Start-Sleep 20; "MEM $name windows: $([W]::Windows($p.Id).Count)"; Say "extra windows closed"
foreach ($round in 1..3) {
  foreach ($i in 1..8) { Go "http://127.0.0.1:8098/chat$i"; Start-Sleep -Milliseconds 700 }
  foreach ($i in 1..8) { Keys $h "^w" }
  Keys $h "^n"; Start-Sleep 3
  foreach ($w in [W]::Windows($p.Id) | Where-Object { $_ -ne $h }) { [W]::PostMessage($w, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null }
  Start-Sleep 25; $t = @((Get-Content "$cfg\session.json" -Raw | ConvertFrom-Json).tabs).Count; Say "opened and closed, round $round ($t tabs)"
}
[S]::ShowWindow($h, 6) | Out-Null; Start-Sleep 40; Say "minimized"
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
if (-not $alive) { throw "Bumpyerion stopped" }
