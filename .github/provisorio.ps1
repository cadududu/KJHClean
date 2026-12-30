param([string]$Programa)
$ErrorActionPreference = 'Stop'
$env:KJH_TEST = '1'; $env:KJH_HOME = "$env:RUNNER_TEMP\kjh-notas"; New-Item -ItemType Directory $env:KJH_HOME -Force | Out-Null
$Programa = (Resolve-Path $Programa).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Foto($n) {
    $t = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object Drawing.Bitmap $t.Width, $t.Height; $g = [Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\fotos\$n.png"); $g.Dispose(); $b.Dispose()
}
foreach ($c in @(@('clock', 'false'), @('top-left', 'true'), @('top', 'true'), @('top-right', 'true'), @('bottom-left', 'false'), @('bottom', 'false'), @('bottom-right', 'true'))) {
    [IO.File]::WriteAllText("$env:KJH_HOME\config.toml", "[general]`nwelcomed = true`n[alerts]`nseconds = 6`nperch = `"$($c[0])`"`nglow = $($c[1])`n")
    Start-Process $Programa; Start-Sleep 5
    $i = New-Object Windows.Forms.NotifyIcon; $i.Icon = [Drawing.SystemIcons]::Information; $i.Text = 'Teste'; $i.Visible = $true
    [Windows.Forms.Application]::DoEvents(); Start-Sleep 1
    $i.ShowBalloonTip(5000, 'Maya', 'Nos vemos às sete, no lugar de sempre.', 'None'); [Windows.Forms.Application]::DoEvents()
    foreach ($k in 1..5) { Start-Sleep -Milliseconds 350; Foto "$($c[0])-$k" }
    Start-Sleep 3; Foto "$($c[0])-fim"
    $i.Dispose(); Start-Process $Programa '--quit' -Wait
}
