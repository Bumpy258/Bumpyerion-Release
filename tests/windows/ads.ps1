# Runs the real app with the real filter lists: ads of every kind are gone, the rest of the page works, pages stay quick.
param([string]$exe = "target\release\bumpyerion.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
. "$PSScriptRoot\window.ps1"
$bad = @(); $u = "http://127.0.0.1:8098"; $page = "http://127.0.0.2:8098" # EasyList hides nothing on 127.0.0.1
function Check($ok, $what) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what"; if (-not $ok) { $script:bad += $what } }
function Hits { Invoke-RestMethod "$u/hits" }
function Hit($k) { [int](Hits).$k }
function Sees { (Hits).PSObject.Properties.Name | Where-Object { $_ -like "/see-*" } }
function Set-Up($more) {
  Set-Content "$cfg\settings.json" "{`"seen_rev`":9999,`"update_mode`":`"off`",`"free_alerts`":[],`"bookmarks_bar`":true$more}"
  Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1100,"h":740,"max":false}}'
}
function Run { $script:p = Start-Process $exe -PassThru; Start-Sleep 14; $script:h = [W]::Windows($p.Id)[0] }
function Open($x) { Start-Process $exe -ArgumentList $x -Wait; Start-Sleep 7 }
function Quit { $null = $p.CloseMainWindow(); Start-Sleep 5; if (-not $p.HasExited) { Stop-Process $p -Force }; Start-Sleep 2 }
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru; Start-Sleep 3
Set-Up ""; Run
foreach ($i in 1..30) { if (Test-Path "$cfg\ads.dat") { break }; Start-Sleep 2 }
Check (Test-Path "$cfg\ads.dat") "the lists came: $([int]((Get-Item "$cfg\ads.dat" -ErrorAction SilentlyContinue).Length / 1KB)) KB"
Open "$page/adpage"; "Seen: $(Sees)"; "$((Hits | ConvertTo-Json -Compress))"
Check ((Hit "/ads/banner_300x250.gif") -eq 0 -and (Hit "/story.gif") -eq 1) "the banner is not loaded, the picture of the story is"
Check ((Hit "/ad-box") -eq 0 -and (Hit "/good-box") -eq 1) "the ad frame is not loaded, the good one is"
Check ((Sees) -contains "/see-ad-hidden-late-hidden-story-shown") "ad boxes are gone, also the late one; the story stays"
# The page starts at (46, 112).
[W]::Click($h, 146, 277); Start-Sleep 4; Check ((Hit "/ad-link") -eq 0) "a link to an ad"
[W]::Click($h, 146, 417); Start-Sleep 4; $t = (Get-Content "$cfg\session.json" -Raw | ConvertFrom-Json).tabs[-1]; "  asked for: $(Hit '/ad-own'), the tab: $($t.url) $($t.title)"; Check ($t.url -like "*/adpage" -and $t.title -eq "News") "the page can't turn into an ad"
[W]::Click($h, 146, 487); Start-Sleep 5; Check ((Hit "/ad-hop") -eq 0) "nor by a detour"
[W]::Click($h, 146, 347); Start-Sleep 5; Check ((Hit "/good-link") -eq 1) "a good link opens"
Quit; $null = Invoke-RestMethod "$u/hits?0"
Set-Up ",`"site_prefs`":{`"127.0.0.2`":{`"adblock_off`":true}}"; Run; Open "$page/adpage"; "Seen: $(Sees)"
Check ((Hit "/ads/banner_300x250.gif") -eq 1 -and (Hit "/ad-box") -eq 1 -and (Sees) -contains "/see-ad-shown-late-shown-story-shown") "paused for this site: everything is there"
Quit
# How long 600 pictures take, with and without. Three times each.
$took = @{}
foreach ($on in "false", "true") {
  $null = Invoke-RestMethod "$u/hits?0"; Set-Up ",`"adblock`":$on"; Run; foreach ($i in 1..4) { Open "$u/many?$i" }
  $took[$on] = @((Hits).PSObject.Properties.Name | Where-Object { $_ -like "/took-*" } | ForEach-Object { [int]($_ -replace "\D") } | Sort-Object); Quit
}
"600 pictures: without the ad blocker $($took['false'] -join ', ') ms, with it $($took['true'] -join ', ') ms"
Check ($took["true"].Count -ge 2 -and $took["true"][0] -lt $took["false"][0] * 1.6 + 200) "pages stay quick"
# Real sites still open.
Set-Up ""; Run
foreach ($x in "https://www.youtube.com/watch?v=jNQXAC9IVRw", "https://www.google.com/search?q=rust+browser", "https://github.com/easylist/easylist", "https://en.wikipedia.org/wiki/Browser", "https://www.reddit.com/", "https://www.curseforge.com/minecraft") { Open $x }
Start-Sleep 5; Quit
$tabs = (Get-Content "$cfg\session.json" -Raw | ConvertFrom-Json).tabs; foreach ($t in $tabs) { "  $($t.url) : $($t.title)" }
Check (@($tabs | Where-Object { $_.title -and $_.title -notlike "Loading*" -and $_.url -like "https*" }).Count -ge 5) "real sites open"
Stop-Process $srv -Force
if ($bad) { throw "Ads: $($bad -join '; ')" }
