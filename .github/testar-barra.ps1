# Esconde a barra do Windows de verdade e confere se ela sempre volta. Feito para as máquinas descartáveis do GitHub.
param([Parameter(Mandatory)][string]$Programa)
$ErrorActionPreference = 'Stop'
# O motivo aparece na página do teste, e nada fica aberto segurando a máquina.
trap {
    Write-Host "::error::$($_.Exception.Message -replace "`r?`n", ' ')"
    Get-Process kjh-clean, KJH-Clean-Instalar -ErrorAction SilentlyContinue | Stop-Process -Force
    exit 1
}
if (-not $env:GITHUB_ACTIONS) { throw 'Este teste mexe na barra de tarefas. Rode somente no GitHub.' }
$env:KJH_TEST = '1'
$env:KJH_HOME = "$env:RUNNER_TEMP\kjh-barra"
$nota = "$env:KJH_HOME\taskbar.txt"
$Programa = (Resolve-Path $Programa).Path
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class Barra {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string t);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [StructLayout(LayoutKind.Sequential)] struct D { public int size; public IntPtr h; public uint m, e; public int l, t, r, b; public IntPtr p; }
  [DllImport("shell32.dll")] static extern IntPtr SHAppBarMessage(uint m, ref D d);
  // -1: não existe. 0: escondida. 1: visível.
  public static int Ver() {
    IntPtr h = IntPtr.Zero;
    while ((h = FindWindowExW(IntPtr.Zero, h, "Shell_TrayWnd", null)) != IntPtr.Zero) {
      uint pid; GetWindowThreadProcessId(h, out pid);
      try { if (System.Diagnostics.Process.GetProcessById((int)pid).ProcessName.ToLower() == "explorer") return IsWindowVisible(h) ? 1 : 0; } catch (ArgumentException) { }
    }
    return -1;
  }
  public static long Estado() { var d = new D(); d.size = Marshal.SizeOf(d); return (long)SHAppBarMessage(4, ref d); }
}
'@
function Conferir($nome, [scriptblock]$certo, $segundos = 20) {
    $fim = (Get-Date).AddSeconds($segundos)
    while (-not (& $certo)) {
        if ((Get-Date) -gt $fim) {
            Get-Process kjh-clean, explorer -ErrorAction SilentlyContinue | Format-Table Id, ProcessName, StartTime | Out-Host
            throw "FALHOU: $nome (barra $([Barra]::Ver()), estado $([Barra]::Estado()), nota $(Test-Path $nota))"
        }
        Start-Sleep -Milliseconds 200
    }
    Write-Host "ok: $nome"
}
function Abrir($opcoes) {
    $a = @{ FilePath = $Programa; PassThru = $true }
    if ($opcoes) { $a.ArgumentList = $opcoes }
    Start-Process @a
}
function Voltou { [Barra]::Ver() -eq 1 -and [Barra]::Estado() -eq $script:estado -and -not (Test-Path $nota) }
function Escondida { [Barra]::Ver() -eq 0 -and (Test-Path $nota) }

if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
Conferir 'o Windows tem uma barra visível' { [Barra]::Ver() -eq 1 } 60
$estado = [Barra]::Estado()

$p = Abrir '--try'
Start-Sleep 6
Conferir '--try não mexe na barra' { -not $p.HasExited -and (Voltou) }
Start-Process $Programa '--quit' -Wait
Conferir '--try fecha' { $p.HasExited }

$p = Abrir
Conferir 'a barra é escondida' { Escondida }
Start-Process $Programa '--quit' -Wait
Conferir 'volta ao fechar' { Voltou }

$p = Abrir
Conferir 'escondida de novo' { Escondida }
Start-Sleep 3
Stop-Process $p -Force
Conferir 'volta quando o programa é encerrado à força' { Voltou }

$p = Abrir
Conferir 'escondida de novo' { Escondida }
Start-Sleep 3
$velho = (Get-Process explorer).Id
Stop-Process -Name explorer -Force
Start-Sleep 5
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
Conferir 'o Explorer reiniciou' { [Barra]::Ver() -ge 0 -and -not ((Get-Process explorer).Id | Where-Object { $_ -in $velho }) } 60
Conferir 'a barra do Explorer novo também é escondida' { Escondida }
Start-Sleep 5
Conferir 'e o programa continua aberto' { -not $p.HasExited -and (Escondida) }
Start-Process $Programa '--quit' -Wait
Conferir 'volta depois de o Explorer reiniciar' { Voltou }

$p = Abrir
Conferir 'escondida de novo' { Escondida }
Start-Sleep 3
Get-Process kjh-clean, explorer | Stop-Process -Force
Start-Sleep 5
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
Conferir 'com tudo encerrado junto, o Explorer volta' { [Barra]::Ver() -ge 0 } 60
Start-Process $Programa '--restore' -Wait
Conferir '--restore desfaz tudo' { Voltou }

$p = Abrir
Conferir 'escondida de novo' { Escondida }
Start-Sleep 3
Get-Process kjh-clean | Stop-Process -Force
Start-Sleep 3
Conferir 'fica anotado que há algo a devolver' { Test-Path $nota }
Start-Process $Programa '--restore' -Wait
Conferir '--restore sozinho traz a barra de volta' { Voltou }
if (Test-Path "$env:KJH_HOME\crash.txt") { Get-Content "$env:KJH_HOME\crash.txt"; throw 'FALHOU: o programa registrou uma falha' }
