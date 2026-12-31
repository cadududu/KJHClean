# Procura o controle de volume de uma janela Chromium pela acessibilidade do Windows.
# Sem -Set, só lê. Com -Set, muda, confere e devolve o valor de antes.
param([string]$Exe = 'Spotify', [switch]$Set, [switch]$Minimize)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
}
'@
$ae = [System.Windows.Automation.AutomationElement]
$rv = [System.Windows.Automation.RangeValuePattern]::Pattern
$isSlider = New-Object System.Windows.Automation.PropertyCondition($ae::ControlTypeProperty, [System.Windows.Automation.ControlType]::Slider)
$win = Get-Process $Exe -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $win) { 'SEM JANELA'; exit }
$h = $win.MainWindowHandle
"janela: $h minimizada: $([W]::IsIconic($h))"
function Sliders {
  $root = $ae::FromHandle($h)
  $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $isSlider)
}
function Show($s) {
  $c = $s.Current; $v = $s.GetCurrentPattern($rv).Current
  "  nome='$($c.Name)' id='$($c.AutomationId)' classe='$($c.ClassName)' valor=$($v.Value) min=$($v.Minimum) max=$($v.Maximum) passo=$($v.SmallChange) soLeitura=$($v.IsReadOnly)"
}
$found = @()
foreach ($try in 1..8) {
  $t = [Diagnostics.Stopwatch]::StartNew(); $found = @(Sliders)
  "tentativa ${try}: $($found.Count) controles em $($t.ElapsedMilliseconds) ms"
  if ($found.Count) { break }; Start-Sleep -Milliseconds 700
}
$found | ForEach-Object { try { Show $_ } catch { "  erro: $($_.Exception.Message)" } }
if (-not $Set) { exit }
# O volume é o controle cujo nome fala de volume; nunca o do tempo da música.
$vol = @($found | Where-Object { $_.Current.Name -match 'volume' })
if ($vol.Count -ne 1) { "VOLUME NAO ACHADO COM CERTEZA ($($vol.Count))"; exit }
$p = $vol[0].GetCurrentPattern($rv)
function Try-Set($label) {
  $before = $p.Current.Value; $max = $p.Current.Maximum
  $to = if ($before -gt $max / 2) { $before - $max / 10 } else { $before + $max / 10 }
  try {
    $p.SetValue($to); Start-Sleep -Milliseconds 400; $got = $p.Current.Value
    "${label}: antes=$before pedido=$to ficou=$got titulo='$((Get-Process -Id $win.Id).MainWindowTitle)'"
  } catch { "${label}: erro $($_.Exception.Message)" }
  finally { try { $p.SetValue($before); Start-Sleep -Milliseconds 400; "${label}: devolvido=$($p.Current.Value)" } catch { "${label}: NAO DEVOLVEU $before" } }
}
Try-Set 'aberta'
if ($Minimize) {
  [void][W]::ShowWindow($h, 6); Start-Sleep 3
  "minimizada: $([W]::IsIconic($h)); controles por busca nova: $(@(Sliders).Count)"
  Try-Set 'minimizada'
  [void][W]::ShowWindow($h, 9)
}
