# Muda o volume com a janela minimizada, reabre, confere se valeu e devolve o valor de antes.
param([string]$Exe = 'Spotify')
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W {
  delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, E e, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  public static IntPtr Page(IntPtr p) { IntPtr r = IntPtr.Zero; EnumChildWindows(p, (h,l) => { var s = new StringBuilder(99); GetClassName(h, s, 99); if (s.ToString() == "Chrome_RenderWidgetHostHWND") r = h; return true; }, IntPtr.Zero); return r; }
}
'@
$ae = [System.Windows.Automation.AutomationElement]; $rv = [System.Windows.Automation.RangeValuePattern]::Pattern
$c = New-Object System.Windows.Automation.PropertyCondition($ae::ControlTypeProperty, [System.Windows.Automation.ControlType]::Slider)
$h = (Get-Process $Exe | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1).MainWindowHandle
function Vol { $r = @($ae::FromHandle([W]::Page($h)).FindAll('Descendants', $c) | ForEach-Object { $_.GetCurrentPattern($rv) } | Where-Object { $_.Current.Minimum -eq 0 -and $_.Current.Maximum -eq 1 }); if ($r.Count -eq 1) { $r[0] } }
[void][W]::ShowWindow($h, 6); Start-Sleep 1; [void][W]::ShowWindow($h, 9); Start-Sleep 1
foreach ($i in 1..6) { $p = Vol; if ($p) { break }; Start-Sleep 1 }
if (-not $p) { 'NAO ACHADO'; exit }
$start = $p.Current.Value; $to = if ($start -gt 0.5) { $start - 0.1 } else { $start + 0.1 }
try {
  [void][W]::ShowWindow($h, 6); Start-Sleep 3
  $p.SetValue($to); Start-Sleep 5; "minimizada: antes=$start pedido=$to lido=$($p.Current.Value)"
  [void][W]::ShowWindow($h, 9); foreach ($i in 1..4) { Start-Sleep -Milliseconds 700; "reaberta: velho=$($p.Current.Value) novo=$((Vol).Current.Value)" }
} finally { $p.SetValue($start); Start-Sleep 1; "devolvido: $($p.Current.Value) (era $start)" }
