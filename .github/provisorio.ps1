param([string]$Programa)
$ErrorActionPreference = 'Stop'
$env:KJH_TEST = '1'; $env:KJH_HOME = "$env:RUNNER_TEMP\kjh-icones"; New-Item -ItemType Directory $env:KJH_HOME -Force | Out-Null
$Programa = (Resolve-Path $Programa).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class M {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint b, IntPtr c, uint d);
}
'@
function Partes { $ids = @(Get-Process kjh-clean).Id; foreach ($w in [Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [Windows.Automation.Condition]::TrueCondition)) { if ($w.Current.ProcessId -in $ids) { $w.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | % { [pscustomobject]@{ Nome = $_.Current.Name; R = $_.Current.BoundingRectangle } } } } }
function Tela { $t = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object Drawing.Bitmap $t.Width, $t.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose(); $b }
$ruim = @()
function Medir($nome, $anima, $leve, $amplia, $deve) {
    [M]::SystemParametersInfo(0x1043, 0, [IntPtr]$anima, 0) | Out-Null
    [IO.File]::WriteAllText("$env:KJH_HOME\config.toml", "[general]`nwelcomed = true`n[look]`ntheme = `"dark`"`nlight = $leve`n[bar]`nmagnify = $amplia`n")
    [M]::SetCursorPos(200, 200); Start-Process $Programa; Start-Sleep 7
    $r = (Partes | ? Nome -match '^(Start|Iniciar)$' | select -First 1).R
    $x = [int]($r.X + $r.Width / 2); $y = [int]($r.Y + $r.Height / 2)
    $a = Tela; [M]::SetCursorPos($x, $y); [M]::mouse_event(1, 1, 0, 0, [IntPtr]::Zero); Start-Sleep 2; $b = Tela
    # Um icone que cresce passa do alto do lugar dele.
    $n = 0; foreach ($i in ($x - 26)..($x + 26)) { foreach ($j in ([int]$r.Y - 8)..([int]$r.Y + 3)) { $p = $a.GetPixel($i, $j); $q = $b.GetPixel($i, $j); if ([math]::Abs($p.R - $q.R) + [math]::Abs($p.G - $q.G) + [math]::Abs($p.B - $q.B) -gt 60) { $n++ } } }
    $b.Save("fotos\$($nome -replace ' ', '-').png"); $a.Dispose(); $b.Dispose()
    $ok = ($n -gt 25) -eq $deve; Write-Host "VER $nome : $ok ($n pontos, $r)"; if (-not $ok) { $script:ruim += $nome }
    [M]::SetCursorPos(200, 200); Start-Process $Programa '--quit' -Wait
}
Medir 'com animacoes' 1 'false' 'true' $true
Medir 'sem animacoes' 0 'false' 'true' $true
Medir 'modo leve' 1 'true' 'true' $true
Medir 'opcao desligada' 1 'false' 'false' $false
if ($ruim) { throw ($ruim -join ' | ') }
