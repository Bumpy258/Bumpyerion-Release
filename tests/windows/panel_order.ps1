# Runs the real Ferrox: a side panel that stays loaded (brain button) must come back in front of a
# page that was opened in the meantime, together with its header. For the build machines on GitHub.
param([string]$exe = "target\release\ferrox.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"
New-Item -ItemType Directory -Force $cfg | Out-Null
Remove-Item "$cfg\session.json" -ErrorAction SilentlyContinue
Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","adblock":false,"free_alerts":[],"side_docked":false,"sidebar_open":"panel","sidebar_sites":[{"name":"Discord","url":"http://127.0.0.1:8098/chat","mode":""}],"keep_sites":["http://127.0.0.1:8098/chat"]}'
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Collections.Generic;
public class W {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [StructLayout(LayoutKind.Sequential)] public struct P { public int X, Y; }
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref P p);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  public static void Click(IntPtr h, int x, int y) {
    P p = new P(); p.X = x; p.Y = y; ClientToScreen(h, ref p); SetForegroundWindow(h); SetCursorPos(p.X, p.Y);
    System.Threading.Thread.Sleep(300); mouse_event(2, 0, 0, 0, IntPtr.Zero); mouse_event(4, 0, 0, 0, IntPtr.Zero);
  }
  // Visible windows inside h, front to back, as "width x height".
  public static string[] Order(IntPtr h) {
    var l = new List<string>();
    for (IntPtr c = GetWindow(h, 5); c != IntPtr.Zero; c = GetWindow(c, 2)) {
      R r; GetWindowRect(c, out r); if (IsWindowVisible(c) && r.Rt - r.L > 50) l.Add((r.Rt - r.L) + "x" + (r.B - r.T));
    }
    return l.ToArray();
  }
}
"@
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru
Start-Sleep 3
$p = Start-Process $exe -PassThru
Start-Sleep 20
$p.Refresh(); $h = $p.MainWindowHandle
# The first click can come too early on a slow machine.
foreach ($try in 1..4) {
  [W]::Click($h, 22, 196); Start-Sleep 7
  $first = [W]::Order($h)
  if ($first[0] -like "440x*") { break }
}
Start-Process $exe -ArgumentList "http://127.0.0.1:8098/chat3" -Wait; Start-Sleep 8
$page = [W]::Order($h)
[W]::Click($h, 22, 196); Start-Sleep 5
$again = [W]::Order($h)
Stop-Process $p -Force; Stop-Process $srv -Force
"Panel opened:   $($first -join ' | ')"
"Page opened:    $($page -join ' | ')"
"Panel reopened: $($again -join ' | ')"
if ($first.Count -lt 2 -or $first[0] -notlike "440x*" -or $first[1] -notlike "440x*") { throw "The panel did not open, so this test checked nothing" }
if ($page[0] -like "440x*") { throw "The panel did not close for the new page" }
if ($again[0] -notlike "440x36" -or $again[1] -notlike "440x*") { throw "The panel is behind the page" }
