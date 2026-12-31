# Mede quanto o som do Spotify demora a mudar quando o controle dele muda, com a janela aberta e minimizada.
# Zera o volume de dentro por instantes e devolve. Nada e gravado: so o nivel do som (0 a 1) e lido.
param([string]$Exe = 'Spotify')
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Text; using System.Diagnostics; using System.Threading; using System.Runtime.InteropServices;
[ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IEn { [PreserveSig] int Enum(int f, int m, out IntPtr c);  [PreserveSig] int Def(int f, int r, out IDev d); }
[ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDev { [PreserveSig] int Activate(ref Guid i, int c, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o); }
[ComImport, Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IMan { [PreserveSig] int A();  [PreserveSig] int B();  [PreserveSig] int Sessions(out ISes s); }
[ComImport, Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ISes { [PreserveSig] int Count(out int n);  [PreserveSig] int Get(int i, [MarshalAs(UnmanagedType.IUnknown)] out object s); }
[ComImport, Guid("bfb7ff88-7239-4fc9-8fa2-07c950be9c6d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ICon { [PreserveSig] int State(out int s);  [PreserveSig] int b();  [PreserveSig] int c();  [PreserveSig] int d();  [PreserveSig] int e();  [PreserveSig] int f();  [PreserveSig] int g();  [PreserveSig] int h();  [PreserveSig] int i();  [PreserveSig] int j();  [PreserveSig] int k();  [PreserveSig] int Pid(out uint p); }
[ComImport, Guid("C02216F6-8C67-4B5B-9D00-D008E73E0064"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IMet { [PreserveSig] int Peak(out float p); }
[ComImport, Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IVol { [PreserveSig] int Set(float v, ref Guid g);  [PreserveSig] int Get(out float v);  [PreserveSig] int SetMute(bool m, ref Guid g);  [PreserveSig] int GetMute(out bool m); }
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class En { }
public static class W {
  delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, E e, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  public static IntPtr Page(IntPtr p) { IntPtr r = IntPtr.Zero; EnumChildWindows(p, (h,l) => { var s = new StringBuilder(99); GetClassName(h, s, 99); if (s.ToString() == "Chrome_RenderWidgetHostHWND") r = h; return true; }, IntPtr.Zero); return r; }
  static IMet met, own; static IVol vol;
  // O nivel da saida inteira, depois de todos os volumes; e o volume do Spotify no mixer.
  public static string Mixer() { if (vol == null) return "-"; float v; vol.Get(out v); return v.ToString("0.000"); }
  public static string Own() { if (own == null) return "-"; float p; own.Peak(out p); return p.ToString("0.000"); }
  public static string Sound(string exe) {
    IDev d; if (((IEn)new En()).Def(0, 1, out d) != 0 || d == null) return "sem saida de som";
    var g = new Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"); object o; d.Activate(ref g, 23, IntPtr.Zero, out o);
    ISes s; ((IMan)o).Sessions(out s); int n; s.Count(out n); string r = "";
    for (int i = 0; i < n; i++) { object c; s.Get(i, out c); uint p; int st; ((ICon)c).Pid(out p); ((ICon)c).State(out st);
      string name = ""; try { name = Process.GetProcessById((int)p).ProcessName; } catch { }
      if (!name.Equals(exe, StringComparison.OrdinalIgnoreCase)) continue;
      float v; bool m; ((IVol)c).Get(out v); ((IVol)c).GetMute(out m); r += "[mixer=" + v + " mudo=" + m + " estado=" + st + "]"; if (st == 1 || own == null) { own = (IMet)c; vol = (IVol)c; } }
    var mg = new Guid("C02216F6-8C67-4B5B-9D00-D008E73E0064"); object mo; d.Activate(ref mg, 23, IntPtr.Zero, out mo); met = (IMet)mo;
    return r == "" ? "sem sessao" : r;
  }
  // Maior nivel em cada 100 ms.
  public static string Levels(int ms) { if (met == null) return "-"; var s = new StringBuilder(); var t = Stopwatch.StartNew(); while (t.ElapsedMilliseconds < ms) { float top = 0; long to = t.ElapsedMilliseconds + 100; while (t.ElapsedMilliseconds < to) { float p; met.Peak(out p); if (p > top) top = p; Thread.Sleep(5); } s.Append(top.ToString("0.000 ")); } return s.ToString(); }
}
'@
$ae = [System.Windows.Automation.AutomationElement]; $rv = [System.Windows.Automation.RangeValuePattern]::Pattern
$c = New-Object System.Windows.Automation.PropertyCondition($ae::ControlTypeProperty, [System.Windows.Automation.ControlType]::Slider)
$w = Get-Process $Exe -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
"som: $([W]::Sound($Exe))"
if (-not $w) { 'SEM JANELA (na bandeja?)'; exit }
$h = $w.MainWindowHandle
"como estava: minimizada=$([W]::IsIconic($h)) pagina visivel=$([W]::IsWindowVisible([W]::Page($h)))"
function Vol { $q = [W]::Page($h); if ($q -eq 0) { return }; $r = @($ae::FromHandle($q).FindAll('Descendants', $c) | ForEach-Object { $_.GetCurrentPattern($rv) } | Where-Object { $_.Current.Minimum -eq 0 -and $_.Current.Maximum -eq 1 }); if ($r.Count -eq 1) { $r[0] } }
$n = Vol; "achado sem mexer na janela: $([bool]$n) valor=$(if ($n) { $n.Current.Value })"
[void][W]::ShowWindow($h, 6); Start-Sleep 1; [void][W]::ShowWindow($h, 9); Start-Sleep 1
foreach ($i in 1..6) { $p = Vol; if ($p) { break }; Start-Sleep 1 }
if (-not $p) { 'NAO ACHADO'; exit }
$start = $p.Current.Value; "volume de dentro: $start"
function Round($label) {
  "$label antes:     $([W]::Levels(600))"
  $p.SetValue(0); "$label em zero:   $([W]::Levels(2500)) | sessao=$([W]::Own()) mixer=$([W]::Mixer())"
  $p.SetValue($start); "$label devolvido: $([W]::Levels(2500))"
}
try {
  Round 'aberta'
  [void][W]::ShowWindow($h, 6); Start-Sleep 3
  Round 'minimizada'
  $p.SetValue(0); Start-Sleep 2; [void][W]::ShowWindow($h, 9); "reaberta, em zero: $([W]::Levels(1500))"
  [void][W]::ShowWindow($h, 6)
} finally { $p.SetValue($start); Start-Sleep 1; "fim: $($p.Current.Value) (era $start)" }
