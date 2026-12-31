# Runs the real app: the mini player, from a video on a page and from one in a box from another site.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"bookmarks_bar":true,"site_prefs":{"127.0.0.1":{"pip_ok":true}}}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":700,"max":false}}'
. "$PSScriptRoot\window.ps1"
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 15
$h = [W]::Windows($p.Id)[0]
$bad = @()
function Check($ok, $what) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what"; if (-not $ok) { $script:bad += $what } }
function Mini { [W]::Titled($p.Id, "Bumpyerion PiP") }
function Rect($w) { $r = New-Object W+R; [void][W]::GetWindowRect($w, [ref]$r); [pscustomobject]@{ X = $r.L; Y = $r.T; W = $r.Rt - $r.L; H = $r.B - $r.T } }
function Shot($n) { $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object System.Drawing.Bitmap $s.Width, $s.Height; [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\$n.png") }
# The furthest second that was played in the tab or in the mini player.
function Far($where) { $k = Invoke-RestMethod "http://127.0.0.1:8098/hits"; $m = $k.PSObject.Properties.Name | Where-Object { $_ -match "^/at-$where-(\d+)$" } | ForEach-Object { [int]($_ -split "-")[2] } | Measure-Object -Maximum; [int]$m.Maximum }
$a = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea; "Screen for windows: $a"
$last = $null
foreach ($t in "pip", "pipbox") {
  $null = Invoke-RestMethod "http://127.0.0.1:8098/hits?new"
  Start-Process $exe -ArgumentList "http://127.0.0.1:8098/$t" -Wait; Start-Sleep 5
  [W]::Click($h, 200, 250); Start-Sleep 4
  [W]::Click($h, 517, 158); Start-Sleep 1; $w = Mini; $n = 0
  while ($w -eq [IntPtr]::Zero -and $n -lt 10) { Start-Sleep 1; $w = Mini; $n++ }
  Check ($w -ne [IntPtr]::Zero) "${t}: opens with the button"
  if ($w -eq [IntPtr]::Zero) { Shot "$t-none"; continue }
  Start-Sleep 7; $r = Rect $w; "${t}: at $r"; $mini = Far "mini"; Check ($mini -gt 3) "${t}: plays from the same spot ($mini)"
  if ($last) { Check ($r.X -eq $last.X -and $r.Y -eq $last.Y -and [Math]::Abs($r.W - $last.W) -le 1) "${t}: opens where it was" }
  else { Check ([Math]::Abs($r.X + $r.W + 12 - $a.Right) -le 2 -and [Math]::Abs($r.Y + $r.H + 12 - $a.Bottom) -le 2) "${t}: at the bottom right" }
  [W]::MoveTo($r.X + 200, $r.Y + 120); Start-Sleep 1; Shot "$t-open"
  # Near a corner is into the corner.
  $tab = Far "tab"; [W]::Drag($w, 200, 120, $w, (200 - $r.X - 10), (120 - $r.Y - 10)); Start-Sleep 2; $r = Rect $w; "${t}: dragged to $r"
  Check ($r.X -eq 12 -and $r.Y -eq 12) "${t}: dragged into the corner"
  Start-Sleep 2; Check ((Far "mini") -gt $mini -and (Far "tab") -eq $tab) "${t}: still playing, the tab waits"
  $was = $r; $by = $(if ($t -eq "pip") { 90 } else { -90 }); [W]::Drag($w, ($r.W - 3), ($r.H - 3), $w, ($r.W - 3 + $by), ($r.H + 7)); Start-Sleep 2; $r = Rect $w; "${t}: resized to $r"
  Check ([Math]::Abs($r.W - $was.W - $by) -le 4 -and [Math]::Abs($r.W / $r.H - 16 / 9) -lt 0.02) "${t}: new size, no black bars"
  Shot "$t-size"; $last = $r
  if ($t -eq "pip") { [W]::Click($w, 30, 19); Start-Sleep 2; Shot "$t-see"; Check ((Get-Content "$cfg\settings.json" -Raw | ConvertFrom-Json).pip_opacity -eq 0.75) "see-through"; foreach ($i in 1..3) { [W]::Click($w, 30, 19); Start-Sleep 1 } }
  $mini = Far "mini"; [W]::Click($w, ($r.W - 52), 19); Start-Sleep 4; Shot "$t-back"
  Check ((Mini) -eq [IntPtr]::Zero) "${t}: Back to tab closes it"; $ev = (Invoke-RestMethod "http://127.0.0.1:8098/hits").PSObject.Properties.Name | Where-Object { $_ -match "/ev-" }
  Check (@($ev | Where-Object { $_ -match "/ev-tab-play-(.+)$" -and [double]$Matches[1] -ge $mini -and [double]$Matches[1] -le $mini + 4 }).Count -gt 0) "${t}: goes on in the tab at $mini"
  "What happened: $($ev -join ' ')"
}
# A site that is not for watching: no button, but Alt+P.
Start-Process $exe -ArgumentList "http://localhost:8098/pip" -Wait; Start-Sleep 5
[W]::Click($h, 200, 250); Start-Sleep 3; [W]::Click($h, 517, 158); Start-Sleep 5; Check ((Mini) -eq [IntPtr]::Zero) "other site: no button"
[System.Windows.Forms.SendKeys]::SendWait("%p"); Start-Sleep 6; Check ((Mini) -ne [IntPtr]::Zero) "other site: Alt+P"
$alive = -not $p.HasExited
Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
if (-not $alive) { throw "Bumpyerion stopped" }
if ($bad) { throw "Mini player: $($bad -join '; ')" }
