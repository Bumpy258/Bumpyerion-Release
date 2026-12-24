# Mouse and window helpers for the Windows tests.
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
