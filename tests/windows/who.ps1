param([string]$exe = "target\release\ferrox.exe")
$cfg = "$env:APPDATA\ferrox"; New-Item -ItemType Directory -Force $cfg | Out-Null
. "$PSScriptRoot\window.ps1"
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices; using System.Collections.Generic; using System.Diagnostics;
public class Who {
  [DllImport("user32.dll")] static extern IntPtr GetTopWindow(IntPtr h); [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint c); [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, [Out] int[] r); [DllImport("user32.dll")] static extern int GetClassName(IntPtr h, StringBuilder s, int n); [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  static void Walk(IntPtr p, int d, List<string> l) { for (IntPtr h = GetTopWindow(p); h != IntPtr.Zero; h = GetWindow(h, 2)) { if (!IsWindowVisible(h)) continue; var r = new int[4]; GetWindowRect(h, r); if (r[2] - r[0] < 40 || r[0] < -3000) continue; var s = new StringBuilder(99); GetClassName(h, s, 99); uint id; GetWindowThreadProcessId(h, out id); l.Add(new string(' ', d * 2) + s + " " + r[0] + "," + r[1] + " " + (r[2] - r[0]) + "x" + (r[3] - r[1]) + " p" + id); if (d < 2) Walk(h, d + 1, l); } }
  public static string Watch(int ms) { var w = Stopwatch.StartNew(); string last = "", o = ""; while (w.ElapsedMilliseconds < ms) { var l = new List<string>(); Walk(IntPtr.Zero, 0, l); var n = string.Join("\n", l); if (n != last) { var was = new HashSet<string>(last.Split('\n')); o += "--- " + w.ElapsedMilliseconds + " ms\n"; foreach (var x in l) if (!was.Contains(x)) o += "+ " + x + "\n"; foreach (var x in was) if (!l.Contains(x)) o += "- " + x + "\n"; last = n; } System.Threading.Thread.Sleep(5); } return o; }
}
"@
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru; Start-Sleep 3; $u = "http://127.0.0.1:8098"
Set-Content "$cfg\settings.json" "{`"seen_rev`":9999,`"update_mode`":`"off`",`"adblock`":false,`"free_alerts`":[],`"bookmarks_bar`":true,`"sidebar_sites`":[{`"name`":`"One`",`"url`":`"$u/pics`",`"mode`":`"panel`"}]}"
Set-Content "$cfg\session.json" '{"tabs":[],"active":0,"place":{"x":0,"y":0,"w":1200,"h":740,"max":false}}'
$p = Start-Process $exe -PassThru; Start-Sleep 18; Start-Process $exe -ArgumentList "$u/pics" -Wait; Start-Sleep 5; $h = [W]::Windows($p.Id)[0]; [W]::Click($h, 22, 158); Start-Sleep 5
[W]::Click($h, 106, 173); [W]::Click($h, 106, 173); Start-Sleep 2; "Chosen:"; Look 46 100 440 260
[W]::Right($h, 106, 173); [Who]::Watch(900); "Menu:"; Look 46 100 440 260
[W]::Click($h, 300, 620); Start-Sleep 2; "Clicked beside it:"; Look 46 100 440 260
Stop-Process $p -Force; Stop-Process $srv -Force
