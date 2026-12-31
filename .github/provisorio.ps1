param([string]$Exe = 'Spotify', [switch]$Set, [switch]$Minimize)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -ReferencedAssemblies 'Accessibility' -TypeDefinition @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices; using Accessibility;
[ComImport, Guid("6d5140c1-7436-11ce-8034-00aa006009fa"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface ISvc { [PreserveSig] int QueryService(ref Guid s, ref Guid i, out IntPtr o); }
public static class W {
  delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, E e, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("oleacc.dll")] static extern int AccessibleObjectFromWindow(IntPtr h, uint id, ref Guid g, [MarshalAs(UnmanagedType.IUnknown)] out object o);
  [DllImport("oleacc.dll")] static extern int AccessibleChildren(IAccessible a, int s, int n, [Out, MarshalAs(UnmanagedType.LPArray, SizeParamIndex=2)] object[] c, out int got);
  public static List<IntPtr> Kids(IntPtr p) { var r = new List<IntPtr>(); EnumChildWindows(p, (h,l) => { r.Add(h); return true; }, IntPtr.Zero); return r; }
  public static string Cls(IntPtr h) { var s = new StringBuilder(200); GetClassName(h, s, 200); return s.ToString(); }
  public static object Acc(IntPtr h) { Guid g = new Guid("618736e0-3c3d-11cf-810c-00aa00389b71"); object o; int r = AccessibleObjectFromWindow(h, 0xFFFFFFFC, ref g, out o); return r == 0 ? o as IAccessible : null; }
  // O mesmo pedido que um leitor de tela faz para o Chromium montar os controles.
  public static string Wake(object a) {
    var ia2 = new Guid("E89F726E-C4F4-4c19-BB19-B647D7FA8478"); IntPtr p;
    var s = a as ISvc; if (s == null) return "sem servico";
    int r = s.QueryService(ref ia2, ref ia2, out p); if (r == 0 && p != IntPtr.Zero) Marshal.Release(p);
    return "ia2=0x" + r.ToString("X");
  }
  public static int Nodes;
  public static object[] Sliders(object top) { var root = (IAccessible)top;
    Nodes = 0; var r = new List<IAccessible>(); var q = new Stack<IAccessible>(); q.Push(root);
    while (q.Count > 0 && Nodes < 15000) {
      var a = q.Pop(); Nodes++;
      try {
        object role = a.get_accRole(0); if (role is int && (int)role == 51) r.Add(a);
        int n = a.accChildCount; if (n <= 0) continue;
        var c = new object[n]; int got; AccessibleChildren(a, 0, n, c, out got);
        for (int i = 0; i < got; i++) { var k = c[i] as IAccessible; if (k != null) q.Push(k); }
      } catch { }
    }
    return r.ToArray();
  }
  public static string Name(object a) { try { return ((IAccessible)a).get_accName(0); } catch { return "?"; } }
  public static string Val(object a) { try { return ((IAccessible)a).get_accValue(0); } catch { return "?"; } }
  public static string Put(object a, string v) { try { ((IAccessible)a).set_accValue(0, v); return "ok"; } catch (Exception e) { return e.Message; } }
}
'@
$ae = [System.Windows.Automation.AutomationElement]
$rv = [System.Windows.Automation.RangeValuePattern]::Pattern
$isSlider = New-Object System.Windows.Automation.PropertyCondition($ae::ControlTypeProperty, [System.Windows.Automation.ControlType]::Slider)
$win = Get-Process $Exe -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $win) { 'SEM JANELA'; exit }
$h = $win.MainWindowHandle
"janela: $h $([W]::Cls($h)) minimizada: $([W]::IsIconic($h))"
"opcao de acessibilidade na linha de comando: $((Get-CimInstance Win32_Process -Filter "ProcessId=$($win.Id)").CommandLine -match 'accessib')"
$kids = [W]::Kids($h)
$kids | ForEach-Object { "  filha: $_ $([W]::Cls($_)) visivel=$([W]::IsWindowVisible($_))" }
function Uia($label) {
  foreach ($x in @($h) + @($kids)) { try {
    $t = [Diagnostics.Stopwatch]::StartNew(); $e = $ae::FromHandle($x)
    $n = $e.FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition).Count
    $s = @($e.FindAll('Descendants', $isSlider)); "UIA ${label} ${x}: elementos=$n deslizantes=$($s.Count) em $($t.ElapsedMilliseconds) ms"
    foreach ($q in $s) { $v = $q.GetCurrentPattern($rv).Current; "    '$($q.Current.Name)' valor=$($v.Value) min=$($v.Minimum) max=$($v.Maximum)" }
  } catch { "UIA ${label} ${x}: erro $($_.Exception.Message)" } }
}
function Look($label) { "${label}: na frente=$([W]::GetForegroundWindow() -eq $h) minimizada=$([W]::IsIconic($h)) interna visivel=$(@([W]::Kids($h) | Where-Object { [W]::Cls($_) -eq 'Chrome_RenderWidgetHostHWND' } | ForEach-Object { [W]::IsWindowVisible($_) }) -join ',')" }
Look 'como estava'; Uia 'escondida'
[void][W]::ShowWindow($h, 6); Start-Sleep 1; [void][W]::ShowWindow($h, 9); Start-Sleep 2
$kids = [W]::Kids($h); Look 'trazida para a frente'; Uia 'antes'
$web = @($kids | Where-Object { [W]::Cls($_) -eq 'Chrome_RenderWidgetHostHWND' }); if (-not $web) { $web = @($h) }
$acc = @()
foreach ($x in $web) { $a = [W]::Acc($x); if ($a) { "acordar ${x}: nome='$([W]::Name($a))' $([W]::Wake($a))"; $acc += $a } else { "acordar ${x}: nada" } }
$sl = @()
foreach ($try in 1..5) {
  Start-Sleep 1; $t = [Diagnostics.Stopwatch]::StartNew(); $sl = @(); $n = 0
  foreach ($x in $web) { $a = [W]::Acc($x); if ($a) { [void][W]::Wake($a); $sl += @([W]::Sliders($a)); $n += [W]::Nodes } }
  "MSAA ${try}: elementos=$n deslizantes=$($sl.Count) em $($t.ElapsedMilliseconds) ms"; if ($sl.Count) { break }
}
$sl | ForEach-Object { "    '$([W]::Name($_))' valor='$([W]::Val($_))'" }
Look 'fim da leitura'; Uia 'depois'
if (-not $Set) { exit }
function Vol {
  $r = @(); foreach ($x in $web) { try { $r += @($ae::FromHandle($x).FindAll('Descendants', $isSlider) | Where-Object { $_.Current.Name -match 'volume' }) } catch { } }
  if ($r.Count -eq 1) { $r[0].GetCurrentPattern($rv) }
}
$p = Vol; if (-not $p) { 'VOLUME NAO ACHADO COM CERTEZA'; exit }
$start = $p.Current.Value; $max = $p.Current.Maximum
$to = if ($start -gt $max / 2) { $start - $max / 10 } else { $start + $max / 10 }
function Go($label) {
  try {
    $t = [Diagnostics.Stopwatch]::StartNew(); $p.SetValue($to); $w = $t.ElapsedMilliseconds; $r = @()
    foreach ($ms in 100, 400, 1000, 2000) { Start-Sleep -Milliseconds $ms; $n = Vol; $r += "$([math]::Round($p.Current.Value, 3))/$(if ($n) { [math]::Round($n.Current.Value, 3) } else { 'nada' })" }
    "${label}: antes=$start pedido=$to (em $w ms) lido velho/novo: $($r -join '  ')"
  } catch { "${label}: erro $($_.Exception.Message)" }
  finally { try { $p.SetValue($start); Start-Sleep 1 } catch { "${label}: NAO DEVOLVEU $start" } }
}
Add-Type -AssemblyName System.Windows.Forms
function Title { (Get-Process -Id $win.Id).MainWindowTitle }
function One($label, $v) { try { $p.SetValue($v); Start-Sleep 1; "${label}: pedido=$v lido=$($p.Current.Value) pagina='$(Title)'" } catch { "${label}: ERRO $($_.Exception.Message)" } }
$f = New-Object Windows.Forms.Form; $f.WindowState = 'Maximized'; $f.TopMost = $true; $f.Show(); [Windows.Forms.Application]::DoEvents(); Start-Sleep 4; [Windows.Forms.Application]::DoEvents()
Look 'coberta'; One 'coberta' 0.4; $f.Close(); [Windows.Forms.Application]::DoEvents(); Start-Sleep 2; "descoberta: $($p.Current.Value)"
[void][W]::ShowWindow($h, 6); Start-Sleep 2; Look 'minimizada'
foreach ($m in 0..7) { One "minuto $m" (0.5 + $m / 20); $n = Vol; "   achado de novo: $([bool]$n)"; if ($m -lt 7) { Start-Sleep 58 } }
[void][W]::ShowWindow($h, 9); Start-Sleep 2; $n = Vol; "reaberta: velho=$($p.Current.Value) novo=$(if ($n) { $n.Current.Value })"
