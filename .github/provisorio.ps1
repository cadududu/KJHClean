param([string]$Programa)
$ErrorActionPreference = 'Stop'
$env:KJH_TEST = '1'; $env:KJH_HOME = "$env:RUNNER_TEMP\kjh-notas"; New-Item -ItemType Directory $env:KJH_HOME -Force | Out-Null
$Programa = (Resolve-Path $Programa).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class A { [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint b, IntPtr c, uint d); }
'@
Write-Host "animacoes: $([A]::SystemParametersInfo(0x1043, 0, [IntPtr]1, 3))"
(New-Object -ComObject Shell.Application).MinimizeAll()
function Foto($n) {
    $t = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object Drawing.Bitmap $t.Width, $t.Height; $g = [Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\fotos\$n.png"); $g.Dispose(); $b.Dispose()
}
foreach ($c in @(@('top-right', 'true'), @('top', 'true'))) {
    [IO.File]::WriteAllText("$env:KJH_HOME\config.toml", "[general]`nwelcomed = true`n[alerts]`nseconds = 6`nperch = `"$($c[0])`"`nglow = $($c[1])`n")
    Start-Process $Programa; Start-Sleep 5
    $i = New-Object Windows.Forms.NotifyIcon; $i.Icon = [Drawing.SystemIcons]::Information; $i.Text = 'Teste'; $i.Visible = $true
    [Windows.Forms.Application]::DoEvents(); Start-Sleep 1
    $i.ShowBalloonTip(5000, 'Maya', 'Nos vemos às sete, no lugar de sempre.', 'None'); [Windows.Forms.Application]::DoEvents()
    foreach ($k in 1..8) { Start-Sleep -Milliseconds 250; Foto "$($c[0])-$k" }
    Start-Sleep 3; Foto "$($c[0])-fim"
    $i.Dispose(); Start-Process $Programa '--quit' -Wait
}
