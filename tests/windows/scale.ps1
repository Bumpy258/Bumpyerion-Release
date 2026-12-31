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
function Run($max) {
  Set-Content "$cfg\settings.json" '{"seen_rev":9999,"update_mode":"off","free_alerts":[],"tab_pics":false}'
  Set-Content "$cfg\session.json" "{`"tabs`":[{`"url`":`"$u/dot`",`"title`":`"dot`"}],`"active`":0,`"place`":{`"x`":40,`"y`":30,`"w`":1200,`"h`":800,`"max`":$max}}"
  $script:p = Start-Process $exe -PassThru; Start-Sleep 16; $script:h = [W]::Windows($p.Id)[0]
}
function End { Stop-Process $script:p -Force -ErrorAction SilentlyContinue; Start-Sleep 2 }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
$srv = Start-Process python -ArgumentList "tests\windows\server.py" -PassThru; Start-Sleep 3
[Sc]::Size(1920, 1080); Start-Sleep 2; [Sc]::Scale(100); Start-Sleep 3
Run "false"; Try-Click "100"; [void][Sc]::MoveWindow($h, 200, 120, 1200, 800, $true); Start-Sleep 2; Try-Click "100 moved"
[Sc]::Scale(150); Start-Sleep 5; Try-Click "changed to 150 while open"; Shot "scale-1"
[Sc]::Scale(125); Start-Sleep 5; Try-Click "changed to 125 while open"; End
foreach ($s in 125, 150) {
  [Sc]::Scale($s); Start-Sleep 3
  Run "false"; Try-Click "$s"; Shot "scale-$s"; [void][Sc]::MoveWindow($h, 200, 120, 1500, 850, $true); Start-Sleep 2; Try-Click "$s moved"
  [void][Sc]::ShowWindow($h, 3); Start-Sleep 2; Try-Click "$s big"; [void][Sc]::ShowWindow($h, 9); Start-Sleep 2; Try-Click "$s back"; End
  Run "true"; Try-Click "$s starts big"; End
}
[Sc]::Size(1366, 768); Start-Sleep 2; [Sc]::Scale(125); Start-Sleep 3; Run "false"; Try-Click "small screen"; End; Run "true"; Try-Click "small screen, big window"; End
Stop-Process $srv -Force
if ($bad) { throw "Clicks land somewhere else: $(($bad | Select-Object -Unique) -join '; ')" }
