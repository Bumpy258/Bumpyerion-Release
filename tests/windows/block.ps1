# Picture, GIF and video ads that no list knows are gone, and "Block this" hides a box for good, until "Show again".
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $u = "http://127.0.0.1:8098"
New-Item -ItemType Directory -Force $cfg | Out-Null
. "$PSScriptRoot\window.ps1"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$bad = @()
function Check($ok, $what) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what"; if (-not $ok) { $script:bad += $what } }
function Sees { (Invoke-RestMethod "$u/hits").PSObject.Properties.Name | Where-Object { $_ -like "/see-*" } }
function Find($name, $tries = 14) {
  $c = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $name
  foreach ($try in 1..$tries) { $e = [System.Windows.Automation.AutomationElement]::FromHandle($h).FindFirst([System.Windows.Automation.TreeScope]::Descendants, $c); if ($e -and $e.Current.BoundingRectangle.Width -gt 0) { return $e.Current.BoundingRectangle }; Start-Sleep -Milliseconds 500 }
}
function Press($r) { $o = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$o); [W]::Click($h, [int]($r.X - $o.X + $r.Width / 2), [int]($r.Y - $o.Y + $r.Height / 2)); Start-Sleep 2 }
function Run { $script:p = Start-Process $exe -PassThru; Start-Sleep 14; $script:h = [W]::Windows($p.Id)[0] }
function Open($x) { $null = Invoke-RestMethod "$u/hits?0"; Start-Process $exe -ArgumentList $x -Wait; Start-Sleep 7 }
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[]}'
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1000,"h":740,"max":false}}'
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru; Start-Sleep 3
Run; Open "$u/mediaads"; "Seen: $(Sees)"
Check ((Sees) -contains "/see-media-banner-hidden-marked-hidden-film-hidden-story-shown-box-shown") "media ads are gone, the story and the box stay"
# Right-click the box, "Block this" in the menu, "Block" in the page.
$b = Find "annoying box"; Check ($null -ne $b) "the box is there"
if ($b) {
  $o = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$o); [W]::Right($h, [int]($b.X - $o.X + 20), [int]($b.Y - $o.Y + 8)); Start-Sleep 2
  $m = Find "Block this"; Check ($null -ne $m) "Block this is in the menu"; if ($m) { Press $m }
  $y = Find "Block"; Check ($null -ne $y) "the page asks"; if ($y) { Press $y }
}
$set = Get-Content "$cfg\settings.json" -Raw | ConvertFrom-Json; "  kept: $($set.site_prefs.'127.0.0.1'.blocks)"
Check (@($set.site_prefs.'127.0.0.1'.blocks).Count -eq 1) "it is remembered"; Check ($null -eq (Find "annoying box" 2)) "the box is gone"
Open "$u/mediaads?2"; Check ((Sees) -contains "/see-media-banner-hidden-marked-hidden-film-hidden-story-shown-box-hidden") "also on the next page: $(Sees)"
$null = $p.CloseMainWindow(); Start-Sleep 5; if (-not $p.HasExited) { Stop-Process $p -Force }; Start-Sleep 2
# Everything off: everything is there.
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"media_ads":false}'; Run; Open "$u/mediaads?3"; "Seen: $(Sees)"
Check ((Sees) -contains "/see-media-banner-shown-marked-shown-film-shown-story-shown-box-shown") "off: nothing is hidden"
$alive = -not $p.HasExited; Stop-Process $p -Force -ErrorAction SilentlyContinue; Stop-Process $srv -Force
if (-not $alive) { throw "Bumpyerion stopped" }
if ($bad) { throw "Block: $($bad -join '; ')" }
