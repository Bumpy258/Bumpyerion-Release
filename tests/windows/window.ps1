# Mouse and window helpers for the Windows tests.
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Collections.Generic;
public class W {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [StructLayout(LayoutKind.Sequential)] public struct P { public int X, Y; }
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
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
  public static void Right(IntPtr h, int x, int y) {
    P p = new P(); p.X = x; p.Y = y; ClientToScreen(h, ref p); SetForegroundWindow(h); SetCursorPos(p.X, p.Y);
    System.Threading.Thread.Sleep(300); mouse_event(8, 0, 0, 0, IntPtr.Zero); mouse_event(16, 0, 0, 0, IntPtr.Zero);
  }
  [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
  [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc, int x, int y);
  // Watch one point of a window: each colour it gets, and after how many ms.
  public static string Film(IntPtr h, int x, int y, int ms) {
    P p = new P(); p.X = x; p.Y = y; ClientToScreen(h, ref p); IntPtr dc = GetDC(IntPtr.Zero);
    var w = System.Diagnostics.Stopwatch.StartNew(); uint last = 0xFFFFFFFF; string s = "";
    while (w.ElapsedMilliseconds < ms) { uint c = GetPixel(dc, p.X, p.Y); if (c != last) { last = c; s += w.ElapsedMilliseconds + "ms:" + ((c & 255) << 16 | c & 0xFF00 | c >> 16 & 255).ToString("x6") + " "; } }
    return s;
  }
  [DllImport("user32.dll")] static extern bool EnumWindows(CB cb, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int hh, uint f);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr a, IntPtr b);
  delegate bool CB(IntPtr h, IntPtr l);
  // The windows of a program, the one in front first.
  public static IntPtr[] Windows(int pid) {
    var l = new List<IntPtr>();
    EnumWindows((h, x) => { uint p; GetWindowThreadProcessId(h, out p); var s = new System.Text.StringBuilder(99); GetWindowText(h, s, 99); if (p == pid && IsWindowVisible(h) && s.ToString() == "Bumpyerion") l.Add(h); return true; }, IntPtr.Zero);
    return l.ToArray();
  }
  // Another window of the program, by its title.
  public static IntPtr Titled(int pid, string title) {
    IntPtr hit = IntPtr.Zero;
    EnumWindows((h, x) => { uint p; GetWindowThreadProcessId(h, out p); var s = new System.Text.StringBuilder(99); GetWindowText(h, s, 99); if (p == pid && IsWindowVisible(h) && s.ToString() == title) hit = h; return true; }, IntPtr.Zero);
    return hit;
  }
  // Drag with the mouse from a point in one window to a point in another (or the same) one.
  public static void Drag(IntPtr a, int x, int y, IntPtr b, int tx, int ty) {
    P p = new P(); p.X = x; p.Y = y; ClientToScreen(a, ref p); P q = new P(); q.X = tx; q.Y = ty; ClientToScreen(b, ref q);
    SetForegroundWindow(a); System.Threading.Thread.Sleep(400); SetCursorPos(p.X, p.Y); System.Threading.Thread.Sleep(300); mouse_event(2, 0, 0, 0, IntPtr.Zero);
    for (int i = 1; i <= 20; i++) { SetCursorPos(p.X + (q.X - p.X) * i / 20, p.Y + (q.Y - p.Y) * i / 20); mouse_event(1, 0, 0, 0, IntPtr.Zero); System.Threading.Thread.Sleep(60); }
    System.Threading.Thread.Sleep(400); mouse_event(4, 0, 0, 0, IntPtr.Zero);
  }
  // Like Drag, but stops before letting go.
  public static void Pull(IntPtr a, int x, int y, int tx, int ty) {
    P p = new P(); p.X = x; p.Y = y; ClientToScreen(a, ref p); P q = new P(); q.X = tx; q.Y = ty; ClientToScreen(a, ref q);
    SetForegroundWindow(a); System.Threading.Thread.Sleep(400); SetCursorPos(p.X, p.Y); System.Threading.Thread.Sleep(300); mouse_event(2, 0, 0, 0, IntPtr.Zero);
    for (int i = 1; i <= 20; i++) { SetCursorPos(p.X + (q.X - p.X) * i / 20, p.Y + (q.Y - p.Y) * i / 20); mouse_event(1, 0, 0, 0, IntPtr.Zero); System.Threading.Thread.Sleep(60); }
  }
  public static void MoveTo(int x, int y) { SetCursorPos(x, y); mouse_event(1, 0, 0, 0, IntPtr.Zero); }
  public static void LetGo() { mouse_event(4, 0, 0, 0, IntPtr.Zero); }
  // Visible windows inside h, front to back, as "width x height".
  // Not those that wait outside the window.
  public static string[] Order(IntPtr h) {
    var l = new List<string>();
    for (IntPtr c = GetWindow(h, 5); c != IntPtr.Zero; c = GetWindow(c, 2)) {
      R r; GetWindowRect(c, out r); if (IsWindowVisible(c) && r.Rt - r.L > 50 && r.L > -4000) l.Add((r.Rt - r.L) + "x" + (r.B - r.T));
    }
    return l.ToArray();
  }
}
"@
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
# What is on the screen there, as text: one character for every 4 x 4 pixels, darker to brighter.
function Look($x, $y, $w, $h) {
  $b = New-Object System.Drawing.Bitmap $w, $h; $g = [System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x, $y, 0, 0, $b.Size)
  $rows = for ($r = 0; $r -lt $h; $r += 4) { $s = ""; for ($c = 0; $c -lt $w; $c += 4) { $m = 0; foreach ($i in 0..3) { foreach ($j in 0..3) { if ($c + $i -lt $w -and $r + $j -lt $h) { $p = $b.GetPixel($c + $i, $r + $j); $m = [Math]::Max($m, [Math]::Max($p.R, [Math]::Max($p.G, $p.B))) } } }; $s += " .:-=+*#%@"[[int]($m / 28.4)] }; $s }
  $rows
}
