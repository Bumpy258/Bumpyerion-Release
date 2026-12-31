# Screens at 125 % and 150 % (most small laptops): a click must land where the mouse is. In the page, after moving the window,
# after making it as big as the screen, and when the scale changes while Bumpyerion is open.
param([string]$exe = "target\release\ferrox.exe")
$ErrorActionPreference = "Stop"
$cfg = "$env:APPDATA\ferrox"; $u = "http://127.0.0.1:8098"
New-Item -ItemType Directory -Force $cfg | Out-Null
. "$PSScriptRoot\window.ps1"
Add-Type @"
using System; using System.Runtime.InteropServices;
public class Sc {
  [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool r);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] static extern int GetDisplayConfigBufferSizes(uint f, out uint p, out uint m);
  [DllImport("user32.dll")] static extern int QueryDisplayConfig(uint f, ref uint p, byte[] ps, ref uint m, byte[] ms, IntPtr z);
  [DllImport("user32.dll")] static extern int DisplayConfigGetDeviceInfo(byte[] b);
  [DllImport("user32.dll")] static extern int DisplayConfigSetDeviceInfo(byte[] b);
  [DllImport("user32.dll", CharSet = CharSet.Ansi)] static extern bool EnumDisplaySettingsA(string d, int n, byte[] m);
  [DllImport("user32.dll", CharSet = CharSet.Ansi)] static extern int ChangeDisplaySettingsA(byte[] m, int f);
  public static string Size(int w, int h) {
    byte[] m = new byte[156]; BitConverter.GetBytes((short)156).CopyTo(m, 36); EnumDisplaySettingsA(null, -1, m);
    BitConverter.GetBytes(0x180000).CopyTo(m, 40); BitConverter.GetBytes(w).CopyTo(m, 108); BitConverter.GetBytes(h).CopyTo(m, 112);
    return "size " + w + "x" + h + ": " + ChangeDisplaySettingsA(m, 0);
  }
  // The same thing the Settings app does. Steps are relative to what Windows recommends.
  public static string Scale(int want) {
    int[] all = {100,125,150,175,200,225,250,300,350,400,450,500};
    uint p, m; GetDisplayConfigBufferSizes(2, out p, out m); byte[] ps = new byte[p * 72], ms = new byte[m * 64];
    int q = QueryDisplayConfig(2, ref p, ps, ref m, ms, IntPtr.Zero);
    byte[] g = new byte[32]; BitConverter.GetBytes(-3).CopyTo(g, 0); BitConverter.GetBytes(32).CopyTo(g, 4); Array.Copy(ps, 0, g, 8, 12);
    int r = DisplayConfigGetDeviceInfo(g); int min = BitConverter.ToInt32(g, 20), cur = BitConverter.ToInt32(g, 24), max = BitConverter.ToInt32(g, 28);
    byte[] s = new byte[24]; BitConverter.GetBytes(-4).CopyTo(s, 0); BitConverter.GetBytes(24).CopyTo(s, 4); Array.Copy(ps, 0, s, 8, 12);
    BitConverter.GetBytes(Array.IndexOf(all, want) + min).CopyTo(s, 20);
    return "scale " + want + ": " + q + " " + r + " (" + min + ".." + cur + ".." + max + ") " + DisplayConfigSetDeviceInfo(s);
  }
}
"@
[void][Sc]::SetThreadDpiAwarenessContext([IntPtr](-4))
$bad = @()
function Say { Invoke-RestMethod "$u/said" }
function Try-Click($what) {
  $o = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$o); $k = [Sc]::GetDpiForWindow($h) / 96
  foreach ($at in (300, 260), (700, 420)) {
    $x = [int]($at[0] * $k); $y = [int]($at[1] * $k); [W]::Click($h, $x, $y); Start-Sleep -Milliseconds 700
    $s = Say; $pic = Dot ($o.X + $x) ($o.Y + $y)
    "  $what, scale ${k}: clicked $x,$y. Page: $($s | ConvertTo-Json -Compress). Dot under the mouse: $pic"
    if ($pic -ne "yes") { $script:bad += $what }
  }
}
# The page draws a red square where it was clicked. It must be under the mouse.
function Dot($x, $y) {
  $b = New-Object System.Drawing.Bitmap 5, 5; [System.Drawing.Graphics]::FromImage($b).CopyFromScreen($x - 2, $y - 2, 0, 0, $b.Size)
  $c = $b.GetPixel(0, 4); if ($c.R -gt 200 -and $c.G -lt 60) { "yes" } else { "no ($($c.R),$($c.G),$($c.B))" }
}
function Shot($n) { $s = [Sc]::Size; $b = New-Object System.Drawing.Bitmap 1920, 1080; [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\$n.png") }
function Run($max, $page = "dot") {
  Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"tab_pics":false}'
  Set-Content "$cfg\session.json" "{`"tabs`":[{`"url`":`"$u/$page`",`"title`":`"dot`"}],`"active`":0,`"place`":{`"x`":40,`"y`":30,`"w`":1200,`"h`":800,`"max`":$max}}"
  $script:p = Start-Process $exe -PassThru; Start-Sleep 16; $script:h = [W]::Windows($p.Id)[0]
}
function End { Stop-Process $script:p -Force -ErrorAction SilentlyContinue; Start-Sleep 2 }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru; Start-Sleep 3

function Pic { $b = New-Object System.Drawing.Bitmap 1920, 1080; [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0, 0, 0, 0, $b.Size); $b }
Add-Type -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives, System.Runtime.InteropServices, System.Runtime @"
public class Df { public static string Box(System.Drawing.Bitmap a, System.Drawing.Bitmap b, int fx, int fy) {
  var r = new System.Drawing.Rectangle(0, 0, a.Width, a.Height); var f = System.Drawing.Imaging.PixelFormat.Format32bppRgb;
  var x = a.LockBits(r, System.Drawing.Imaging.ImageLockMode.ReadOnly, f); var y = b.LockBits(r, System.Drawing.Imaging.ImageLockMode.ReadOnly, f);
  int l = 9999, t = 9999, rr = -1, bb = -1; for (int j = fy; j < a.Height; j++) for (int i = fx; i < a.Width; i++) { int o = j * x.Stride + i * 4;
    if ((System.Runtime.InteropServices.Marshal.ReadInt32(x.Scan0, o) & 0xF0F0F0) != (System.Runtime.InteropServices.Marshal.ReadInt32(y.Scan0, o) & 0xF0F0F0)) { if (i < l) l = i; if (i > rr) rr = i; if (j < t) t = j; if (j > bb) bb = j; } }
  a.UnlockBits(x); b.UnlockBits(y); return l + "," + t + "," + rr + "," + bb; } }
"@
[Sc]::Size(1920, 1080); Start-Sleep 2
function Opens($what, $lx, $ly, [bool]$right, $nearX, $nearY) {
  $o = New-Object W+P; [void][W]::ClientToScreen($h, [ref]$o); $k = [Sc]::GetDpiForWindow($h) / 96; $x = [int]($lx * $k); $y = [int]($ly * $k)
  [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); [void][W]::SetCursorPos($o.X + $x, $o.Y + $y); Start-Sleep 1; $a = Pic
  if ($right) { [W]::Right($h, $x, $y) } else { [W]::Click($h, $x, $y) }; Start-Sleep 2; $b = Pic
  $d = [Df]::Box($a, $b, [int]($o.X + 60 * $k), [int]($o.Y + 95 * $k)).Split(",") | ForEach-Object { [int]$_ }
  $dx = $d[0] - ($o.X + [int]($nearX * $k)); $dy = $d[1] - ($o.Y + [int]($nearY * $k))
  "  $what, scale ${k}: opened at $($d -join ','), that is $dx,$dy from where it belongs"
  if ([math]::Abs($dx) -gt 30 * $k -or [math]::Abs($dy) -gt 30 * $k) { $script:bad += "$what at $k" }
  [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep 1
}
Add-Type 'using System;using System.Runtime.InteropServices;public class Kb{[DllImport("user32.dll")]public static extern void keybd_event(byte k,byte s,uint f,IntPtr e);}'
function Wheel($n) { [Kb]::keybd_event(17, 0, 0, 0); foreach ($i in 1..[math]::Abs($n)) { [W]::mouse_event(0x800, 0, 0, [uint32]([BitConverter]::ToUInt32([BitConverter]::GetBytes([int](120 * [math]::Sign($n))), 0)), 0); Start-Sleep -Milliseconds 150 }; [Kb]::keybd_event(17, 0, 2, 0); Start-Sleep 2 }

# Tabs that were hidden (or a window that was small) while the scale changed.
function Fresh { Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"tab_pics":false,"bookmarks_bar":false}'
  Set-Content "$cfg\session.json" "{`"tabs`":[{`"url`":`"$u/dot`",`"title`":`"one`"},{`"url`":`"$u/dot?2`",`"title`":`"two`"}],`"active`":0,`"place`":{`"x`":40,`"y`":30,`"w`":1200,`"h`":800,`"max`":false}}"
  $script:p = Start-Process $exe -PassThru; Start-Sleep 16; $script:h = [W]::Windows($p.Id)[0] }
function Tab($n) { $k = [Sc]::GetDpiForWindow($h) / 96; [W]::Click($h, [int]((150, 370)[$n] * $k), [int](18 * $k)); Start-Sleep 3 }
foreach ($way in "hidden", "minimised") { foreach ($pair in (100, 150), (150, 100), (125, 175)) {
  [Sc]::Scale($pair[0]); Start-Sleep 3; Fresh; Tab 1; Tab 0
  if ($way -eq "minimised") { [void][Sc]::ShowWindow($h, 6); Start-Sleep 2 }
  [Sc]::Scale($pair[1]); Start-Sleep 4
  if ($way -eq "minimised") { [void][Sc]::ShowWindow($h, 9); Start-Sleep 3 }
  Try-Click "$way $($pair -join ' to '), first tab"; Tab 1; Try-Click "$way $($pair -join ' to '), other tab"; Shot "$way-$($pair[1])"
  [void][Sc]::MoveWindow($h, 200, 60, 1400, 900, $true); Start-Sleep 2; Try-Click "$way $($pair -join ' to '), other tab, moved"
  End
} }
Stop-Process $srv -Force
if ($bad) { throw "Clicks land somewhere else: $(($bad | Select-Object -Unique) -join '; ')" }
