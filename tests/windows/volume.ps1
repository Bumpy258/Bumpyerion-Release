# The volume sliders of programs in the Windows volume mixer.
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Collections.Generic; using System.Diagnostics;
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMEnum { }
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IMMEnum { [PreserveSig] int EnumAudioEndpoints(int f, int m, out IntPtr c);  [PreserveSig] int GetDefaultAudioEndpoint(int f, int r, out IMMDev d); }
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IMMDev { [PreserveSig] int Activate(ref Guid g, int c, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o); }
[Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IMan { [PreserveSig] int A();  [PreserveSig] int B();  [PreserveSig] int GetSessionEnumerator(out IEnumS e); }
[Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IEnumS { [PreserveSig] int GetCount(out int n);  [PreserveSig] int GetSession(int i, out ICtl2 c); }
[Guid("bfb7ff88-7239-4fc9-8fa2-07c950be9c6d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ICtl2 { [PreserveSig] int a();  [PreserveSig] int b();  [PreserveSig] int c();  [PreserveSig] int d();  [PreserveSig] int e();  [PreserveSig] int f();  [PreserveSig] int g();  [PreserveSig] int h();  [PreserveSig] int i();  [PreserveSig] int j();  [PreserveSig] int k();  [PreserveSig] int GetProcessId(out uint p); }
[Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IVol { [PreserveSig] int SetMasterVolume(float v, ref Guid g);  [PreserveSig] int GetMasterVolume(out float v); }
public class Vol {
  static List<IVol> Of(string name) {
    var l = new List<IVol>(); IMMDev d; if (((IMMEnum)new MMEnum()).GetDefaultAudioEndpoint(0, 1, out d) != 0 || d == null) return l;
    var g = typeof(IMan).GUID; object o; d.Activate(ref g, 23, IntPtr.Zero, out o); IEnumS e; ((IMan)o).GetSessionEnumerator(out e); int n; e.GetCount(out n);
    for (int i = 0; i < n; i++) { ICtl2 c; e.GetSession(i, out c); uint p; c.GetProcessId(out p); try { if (Process.GetProcessById((int)p).ProcessName == name) l.Add((IVol)c); } catch { } }
    return l;
  }
  public static int Set(string name, float v) { var g = Guid.Empty; var l = Of(name); foreach (var x in l) x.SetMasterVolume(v, ref g); return l.Count; }
  // The volume over some time. -1: it has no slider now.
  public static string Watch(string name, int ms) { var w = Stopwatch.StartNew(); string s = ""; while (w.ElapsedMilliseconds < ms) { var l = Of(name); float v = -1; if (l.Count > 0) l[0].GetMasterVolume(out v); s += v.ToString("0.00", System.Globalization.CultureInfo.InvariantCulture) + " "; System.Threading.Thread.Sleep(l.Count > 0 ? 60 : 5); } return s.Trim(); }
}
"@
