# Films a part of the screen around a click. Every zone may only go from how it was to how it will be, once and together.
Add-Type -ReferencedAssemblies System.Drawing.Common, System.Drawing.Primitives, System.Runtime, System.Collections, System.Runtime.InteropServices, System.Diagnostics.Process, System.Threading.Thread, System.Console @"
using System; using System.Runtime.InteropServices; using System.Collections.Generic; using System.Diagnostics;
public class Swap {
  [StructLayout(LayoutKind.Sequential)] struct P { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] struct BI { public int size, w, h; public short planes, bits; public int comp, img, xp, yp, used, imp, c0; }
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref P p);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, uint x, uint y, uint d, IntPtr e);
  [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
  [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr h);
  [DllImport("gdi32.dll")] static extern IntPtr CreateDIBSection(IntPtr dc, ref BI b, uint u, out IntPtr bits, IntPtr s, uint o);
  [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc, IntPtr o);
  [DllImport("gdi32.dll")] static extern bool BitBlt(IntPtr d, int x, int y, int w, int h, IntPtr s, int sx, int sy, uint op);
  static IntPtr scr, mem, bits; static int W, H;
  static void Setup(int w, int h) { if (mem != IntPtr.Zero && W == w && H == h) return; W = w; H = h; scr = GetDC(IntPtr.Zero); mem = CreateCompatibleDC(scr); var b = new BI(); b.size = 40; b.w = w; b.h = -h; b.planes = 1; b.bits = 32; SelectObject(mem, CreateDIBSection(scr, ref b, 0, out bits, IntPtr.Zero, 0)); }
  // Every 6th point of the picture.
  static int[] Grab(int x, int y) { BitBlt(mem, 0, 0, W, H, scr, x, y, 0x00CC0020); var r = new int[(W / 6) * (H / 6)]; for (int j = 0, n = 0; j < H / 6; j++) for (int i = 0; i < W / 6; i++) r[n++] = Marshal.ReadInt32(bits, (j * 6 * W + i * 6) * 4) & 0xFFFFFF; return r; }
  static bool Same(int a, int b) { return Math.Abs((a & 255) - (b & 255)) < 40 && Math.Abs((a >> 8 & 255) - (b >> 8 & 255)) < 40 && Math.Abs((a >> 16) - (b >> 16)) < 40; }
  // zones: x, y, w, h each, inside the window. For each: when it changed, and what it showed that is neither before nor after.
  public static string Film(IntPtr h, int cx, int cy, int ms, int ww, int hh, int[] zones, string[] names, bool right = false) {
    P o = new P(); ClientToScreen(h, ref o); Setup(ww, hh); SetCursorPos(o.X + cx, o.Y + cy); System.Threading.Thread.Sleep(900);
    var pics = new List<int[]>(); var at = new List<long>(); pics.Add(Grab(o.X, o.Y)); at.Add(0);
    mouse_event(right ? 8u : 2u, 0, 0, 0, IntPtr.Zero); mouse_event(right ? 16u : 4u, 0, 0, 0, IntPtr.Zero); var w = Stopwatch.StartNew();
    while (w.ElapsedMilliseconds < ms) { pics.Add(Grab(o.X, o.Y)); at.Add(w.ElapsedMilliseconds); }
    var last = pics[pics.Count - 1]; string s = pics.Count + " pictures"; int cols = ww / 6;
    for (int z = 0; z < names.Length; z++) {
      int x0 = zones[z * 4] / 6, y0 = zones[z * 4 + 1] / 6, x1 = x0 + zones[z * 4 + 2] / 6, y1 = y0 + zones[z * 4 + 3] / 6; string was = "", line = "";
      for (int f = 0; f < pics.Count; f++) {
        int a = 0, b = 0, c = 0; var seen = new Dictionary<int, int>();
        for (int y = y0; y < y1; y++) for (int x = x0; x < x1; x++) { int v = pics[f][y * cols + x]; c++; if (Same(v, pics[0][y * cols + x])) a++; if (Same(v, last[y * cols + x])) b++; int k = v & 0xF0F0F0; int q; seen.TryGetValue(k, out q); seen[k] = q + 1; }
        string now = b >= c * .985 ? "new" : a >= c * .985 ? "old" : null;
        if (now == null) { int top = 0, n = 0; foreach (var e in seen) if (e.Value > n) { n = e.Value; top = e.Key; } now = "ODD(" + top.ToString("x6") + " " + n * 100 / c + "%)"; }
        if (now.Split('(')[0] != was) { was = now.Split('(')[0]; line += " " + at[f] + ":" + now; }
      }
      s += "\n      " + names[z] + line;
    }
    return s;
  }
}
"@
