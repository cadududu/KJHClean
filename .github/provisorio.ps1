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

$toca = @'
param($Id, $Titulo, $Artista, $Album, $Depois)
Add-Type -Namespace N -Name A -MemberDefinition '[DllImport("shell32.dll", CharSet=CharSet.Unicode)] public static extern int SetCurrentProcessExplicitAppUserModelID(string s);'
[N.A]::SetCurrentProcessExplicitAppUserModelID($Id) | Out-Null
[Windows.Media.Playback.MediaPlayer,Windows.Media.Playback,ContentType=WindowsRuntime] | Out-Null
$m = New-Object Windows.Media.Playback.MediaPlayer; $m.CommandManager.IsEnabled = $false
$s = $m.SystemMediaTransportControls
$s.IsEnabled = $true; $s.IsPlayEnabled = $true; $s.IsPauseEnabled = $true; $s.PlaybackStatus = 'Playing'
$d = $s.DisplayUpdater; $d.Type = 'Music'; $d.MusicProperties.Title = $Titulo; $d.MusicProperties.Artist = $Artista; $d.MusicProperties.AlbumTitle = $Album; $d.Update()
if ($Depois) { Start-Sleep ([int]$Depois); $d.MusicProperties.Title = 'Do navegador'; $d.MusicProperties.AlbumTitle = 'Um album'; $d.Update() }
Start-Sleep 150
'@
[IO.File]::WriteAllText("$env:RUNNER_TEMP\toca.ps1", $toca)
function Tocar { Start-Process powershell -ArgumentList (@('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$env:RUNNER_TEMP\toca.ps1") + $args) -NoNewWindow -PassThru }
function Partes { $ids = @(Get-Process kjh-clean).Id; foreach ($w in [Windows.Automation.AutomationElement]::RootElement.FindAll('Children', [Windows.Automation.Condition]::TrueCondition)) { if ($w.Current.ProcessId -in $ids) { $w.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | % { $_.Current.Name } } } }
function Abrir($p) { [IO.File]::WriteAllText("$env:KJH_HOME\config.toml", "[general]`nwelcomed = true`n[home]`nplayers = `"$p`"`n"); Start-Process $Programa; Start-Sleep 7 }
$ruim = @()
function Ver($nome, $achar, $deve) { $v = (Partes) -join '; '; $ok = ($v -match $achar) -eq $deve; Write-Host "VER $nome : $ok"; if (-not $ok) { Write-Host "  $v"; $script:ruim += $nome } }
$n = Tocar 'Chrome' 'Netflix' '""' '""' 45
Start-Sleep 6
[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager,Windows.Media.Control,ContentType=WindowsRuntime] | Out-Null
Abrir 'music'; Ver 'a Netflix nao aparece' 'Netflix' $false
$s = Tocar 'Spotify.exe' 'Musica' 'Artista' '""'; Start-Sleep 7; Ver 'o Spotify aparece' 'Musica . Artista' $true
$s | Stop-Process -Force; Start-Sleep 3; Ver 'o Spotify fechado some, sem voltar a Netflix' 'Musica|Netflix' $false
Start-Process $Programa '--quit' -Wait
Start-Sleep 25
Abrir 'music'; Ver 'musica no navegador aparece' 'Do navegador' $true
Start-Process $Programa '--quit' -Wait
Abrir 'spotify'; Ver 'so Spotify deixa o navegador fora' 'Do navegador' $false
Start-Process $Programa '--quit' -Wait
$n | Stop-Process -Force; $n = Tocar 'Chrome' 'Netflix' '""' '""'; Start-Sleep 5
Abrir 'all'; Ver 'tudo mostra a Netflix' 'Netflix' $true
Start-Process $Programa '--quit' -Wait
$n | Stop-Process -Force
if ($ruim) { throw ($ruim -join ' | ') }
