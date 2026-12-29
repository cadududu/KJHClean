param([string]$Programa)
$ErrorActionPreference = 'Stop'
$env:KJH_TEST = '1'; $env:KJH_HOME = "$env:RUNNER_TEMP\kjh-musica"; New-Item -ItemType Directory $env:KJH_HOME -Force | Out-Null
$Programa = (Resolve-Path $Programa).Path
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class M {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint b, IntPtr c, uint d);
  public static void Clicar(int x, int y) { SetCursorPos(x, y); System.Threading.Thread.Sleep(400); mouse_event(2, 0, 0, 0, IntPtr.Zero); System.Threading.Thread.Sleep(80); mouse_event(4, 0, 0, 0, IntPtr.Zero); }
}
'@
Write-Host "animacoes: $([M]::SystemParametersInfo(0x1043, 0, [IntPtr]1, 0))"
$toca = @'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
[Windows.Media.Playback.MediaPlayer,Windows.Media.Playback,ContentType=WindowsRuntime] | Out-Null
[Windows.Media.MediaPlaybackType,Windows.Media,ContentType=WindowsRuntime] | Out-Null
[Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime] | Out-Null
[Windows.Storage.Streams.RandomAccessStreamReference,Windows.Storage.Streams,ContentType=WindowsRuntime] | Out-Null
$t = [WindowsRuntimeSystemExtensions].GetMethods() | ? { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | select -First 1
$f = $t.MakeGenericMethod([Windows.Storage.StorageFile]).Invoke($null, @([Windows.Storage.StorageFile]::GetFileFromPathAsync("$env:RUNNER_TEMP\capa.png"))).Result
$m = New-Object Windows.Media.Playback.MediaPlayer; $m.CommandManager.IsEnabled = $false
$s = $m.SystemMediaTransportControls
$s.IsEnabled = $true; $s.IsPlayEnabled = $true; $s.IsPauseEnabled = $true; $s.IsNextEnabled = $true; $s.IsPreviousEnabled = $true
$s.PlaybackStatus = 'Playing'
$d = $s.DisplayUpdater; $d.Type = 'Music'; $d.MusicProperties.Title = 'Musica de teste'; $d.MusicProperties.Artist = 'Artista'
$d.Thumbnail = [Windows.Storage.Streams.RandomAccessStreamReference]::CreateFromFile($f); $d.Update()
Write-Host "player: $($s.PlaybackStatus) $($d.MusicProperties.Title)"
Start-Sleep 100
'@
$b = New-Object Drawing.Bitmap 600, 600; $g = [Drawing.Graphics]::FromImage($b)
foreach ($i in 0..5) { foreach ($j in 0..5) { $g.FillRectangle((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(40 + $i * 40, 60 + $j * 30, 200 - $i * 25))), $i * 100, $j * 100, 92, 92) } }
$g.Dispose(); $b.Save("$env:RUNNER_TEMP\capa.png"); $b.Dispose()
[IO.File]::WriteAllText("$env:RUNNER_TEMP\toca.ps1", $toca)
$player = Start-Process powershell -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$env:RUNNER_TEMP\toca.ps1" -NoNewWindow -PassThru
Start-Sleep 8
[IO.File]::WriteAllText("$env:KJH_HOME\config.toml", "[general]`nwelcomed = true`n[look]`ntheme = `"dark`"`n[home]`nbackdrop = true`ndrift = true`n")
Start-Process $Programa; Start-Sleep 8
$ids = @(Get-Process kjh-clean).Id
function Partes { foreach ($w in [Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [Windows.Automation.Condition]::TrueCondition)) { if ($w.Current.ProcessId -in $ids) { $w.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | % { [pscustomobject]@{ Nome = $_.Current.Name; R = $_.Current.BoundingRectangle } } } } }
function Tela($n) { $t = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object Drawing.Bitmap $t.Width, $t.Height; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose(); $b.Save("fotos\$n.png"); $b.Dispose() }
Write-Host "BARRA: $((Partes).Nome -join '; ')"
$r = (Partes | ? Nome -match 'Musica de teste' | select -First 1).R
[M]::Clicar([int]($r.X + 20), [int]($r.Y + $r.Height / 2)); Start-Sleep 2
Write-Host "CARTAO: $((Partes).Nome -join '; ')"
$c0 = (Get-Process kjh-clean | Measure-Object CPU -Sum).Sum
Tela 'vivo-0'; Start-Sleep 9; Tela 'vivo-9'; Start-Sleep 9; Tela 'vivo-18'
Write-Host "CPU em 18 s: $((Get-Process kjh-clean | Measure-Object CPU -Sum).Sum - $c0) s; memoria $([math]::Round((Get-Process kjh-clean | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB, 1)) MB"
$player | Stop-Process -Force; Start-Sleep 3
Write-Host "FECHADO: $((Partes).Nome -join '; ')"
Start-Process $Programa '--quit' -Wait
