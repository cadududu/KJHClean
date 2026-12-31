# Acha o controle de uma janela que esta minimizada ou coberta, deixando-a invisivel enquanto procura.
param([string]$Exe = 'chrome', [int]$Alpha = 0)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class V {
  delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, E e, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern IntPtr GetWindowLongPtr(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern IntPtr SetWindowLongPtr(IntPtr h, int i, IntPtr v);
  [DllImport("user32.dll")] public static extern bool SetLayeredWindowAttributes(IntPtr h, uint k, byte a, uint f);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  public static IntPtr Page(IntPtr p) { IntPtr r = IntPtr.Zero; EnumChildWindows(p, (h,l) => { var s = new StringBuilder(99); GetClassName(h, s, 99); if (s.ToString() == "Chrome_RenderWidgetHostHWND") r = h; return true; }, IntPtr.Zero); return r; }
}
'@
$ae = [System.Windows.Automation.AutomationElement]; $rv = [System.Windows.Automation.RangeValuePattern]::Pattern
$c = New-Object System.Windows.Automation.PropertyCondition($ae::ControlTypeProperty, [System.Windows.Automation.ControlType]::Slider)
$h = (Get-Process $Exe | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1).MainWindowHandle
function Vol { $q = [V]::Page($h); if ($q -eq 0) { return }; $r = @($ae::FromHandle($q).FindAll('Descendants', $c) | ForEach-Object { $_.GetCurrentPattern($rv) } | Where-Object { $_.Current.Minimum -eq 0 -and $_.Current.Maximum -eq 1 }); if ($r.Count -eq 1) { $r[0] } }
function Try-Hidden($label) {
  $f = [V]::GetForegroundWindow(); $was = [V]::IsIconic($h)
  foreach ($i in 1..3) { $p = Vol; Start-Sleep -Milliseconds 400 }
  "${label}: minimizada=$was achado antes=$([bool]$p)"
  $t = [Diagnostics.Stopwatch]::StartNew(); $ex = [V]::GetWindowLongPtr($h, -20)
  [void][V]::SetWindowLongPtr($h, -20, [IntPtr]($ex.ToInt64() -bor 0x80000)); $ok = [V]::SetLayeredWindowAttributes($h, 0, $Alpha, 2)
  if ($was) { [void][V]::ShowWindow($h, 4) }
  [void][V]::SetWindowPos($h, [IntPtr](-1), 0, 0, 0, 0, 0x13)
  $found = $null; while (-not $found -and $t.ElapsedMilliseconds -lt 4000) { Start-Sleep -Milliseconds 50; $found = Vol }
  $ms = $t.ElapsedMilliseconds; $front = [V]::GetForegroundWindow() -eq $f; $vis = [V]::IsWindowVisible([V]::Page($h))
  [void][V]::SetWindowPos($h, [IntPtr](-2), 0, 0, 0, 0, 0x13)
  if ($was) { [void][V]::ShowWindow($h, 7) } else { [void][V]::SetWindowPos($h, [IntPtr]1, 0, 0, 0, 0, 0x13) }
  Start-Sleep -Milliseconds 400
  [void][V]::SetWindowLongPtr($h, -20, $ex)
  "${label}: camada=$ok achado=$([bool]$found) em $ms ms, pagina visivel=$vis, foco igual=$front, minimizada no fim=$([V]::IsIconic($h)) estilo igual=$([V]::GetWindowLongPtr($h, -20) -eq $ex)"
  if ($found) { $old = $found.Current.Value; $new = if ($old -gt 0.5) { $old - 0.1 } else { $old + 0.1 }; $found.SetValue($new); Start-Sleep 1; "${label}: valor antes=$old pedido=$new"; $found.SetValue($old); Start-Sleep 1; "${label}: titulo depois de mudar='$((Get-Process $Exe | Where-Object { $_.MainWindowHandle -eq $h }).MainWindowTitle)' foco igual=$([V]::GetForegroundWindow() -eq $f)" }
}
[void][V]::ShowWindow($h, 7); Start-Sleep 1
Try-Hidden 'nunca vista'
