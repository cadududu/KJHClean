# Congela a barra de verdade e confere se o guardião percebe, devolve a barra do Windows e abre o programa de novo.
# Leva uns quatro minutos: o guardião só reabre o que já funcionava havia dois minutos, e só desiste depois de um bom silêncio.
param([Parameter(Mandatory)][string]$Programa)
$ErrorActionPreference = 'Stop'
trap {
    Write-Host "::error::$($_.Exception.Message -replace "`r?`n", ' ')"
    Get-Process kjh-clean -ErrorAction SilentlyContinue | Stop-Process -Force
    exit 1
}
if (-not $env:GITHUB_ACTIONS) { throw 'Este teste congela o programa. Rode somente no GitHub.' }
$env:KJH_TEST = '1'
$env:KJH_HOME = "$env:RUNNER_TEMP\kjh-gelo"
$nota = "$env:KJH_HOME\taskbar.txt"
$falha = "$env:KJH_HOME\crash.txt"
$Programa = (Resolve-Path $Programa).Path
Add-Type @'
using System; using System.Diagnostics; using System.Runtime.InteropServices;
public static class Gelo {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string t);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("ntdll.dll")] static extern int NtSuspendProcess(IntPtr p);
  [DllImport("ntdll.dll")] static extern int NtResumeProcess(IntPtr p);
  public static void Congelar(int pid) { NtSuspendProcess(Process.GetProcessById(pid).Handle); }
  public static void Descongelar(int pid) { NtResumeProcess(Process.GetProcessById(pid).Handle); }
  // O processo que tem a barra; o guardião não tem janela nenhuma.
  public static int Barra() { uint pid = 0; IntPtr h = FindWindowExW(IntPtr.Zero, IntPtr.Zero, "KjhCleanHost2", null); if (h != IntPtr.Zero) GetWindowThreadProcessId(h, out pid); return (int)pid; }
  public static bool Windows() {
    IntPtr h = IntPtr.Zero;
    while ((h = FindWindowExW(IntPtr.Zero, h, "Shell_TrayWnd", null)) != IntPtr.Zero) {
      uint pid; GetWindowThreadProcessId(h, out pid);
      try { if (Process.GetProcessById((int)pid).ProcessName.ToLower() == "explorer") return IsWindowVisible(h); } catch (ArgumentException) { }
    }
    return false;
  }
}
'@
function Conferir($nome, [scriptblock]$certo, $segundos = 20) {
    $inicio = Get-Date
    while (-not (& $certo)) {
        if (((Get-Date) - $inicio).TotalSeconds -gt $segundos) { throw "FALHOU: $nome (barra no processo $([Gelo]::Barra()), a do Windows visível: $([Gelo]::Windows()), nota $(Test-Path $nota))" }
        Start-Sleep -Milliseconds 300
    }
    Write-Host "ok: $nome ($([int]((Get-Date) - $inicio).TotalSeconds) s)"
}
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
Conferir 'o Windows tem uma barra visível' { [Gelo]::Windows() } 60
New-Item $env:KJH_HOME -ItemType Directory -Force | Out-Null
[IO.File]::WriteAllText("$env:KJH_HOME\config.toml", "[general]`nwelcomed = true`n")
$abriu = Get-Date
$p = Start-Process $Programa -PassThru
Conferir 'a barra abre e esconde a do Windows' { [Gelo]::Barra() -eq $p.Id -and -not [Gelo]::Windows() }
Start-Sleep 5

# Um engasgo curto não é um travamento.
[Gelo]::Congelar($p.Id); Start-Sleep 12; [Gelo]::Descongelar($p.Id)
Start-Sleep ([Math]::Max(1, 125 - ((Get-Date) - $abriu).TotalSeconds))
Conferir 'depois de um engasgo de 12 segundos, continua a mesma' { [Gelo]::Barra() -eq $p.Id -and -not $p.HasExited -and -not (Test-Path $falha) }

[Gelo]::Congelar($p.Id)
Conferir 'congelada, ela é encerrada' { $p.HasExited } 60
Conferir 'e o motivo fica anotado' { (Test-Path $falha) -and (Get-Content $falha -Raw) -match 'stopped answering' }
Conferir 'o programa abre de novo sozinho' { $n = [Gelo]::Barra(); $n -ne 0 -and $n -ne $p.Id -and -not [Gelo]::Windows() } 40
Start-Sleep 5

# Congelar logo de novo não vira um círculo: fica a barra do Windows.
$novo = [Gelo]::Barra()
[Gelo]::Congelar($novo)
Conferir 'se congela logo depois, a barra do Windows volta' { [Gelo]::Windows() -and -not (Test-Path $nota) } 60
Start-Sleep 8
Conferir 'e o programa não insiste' { [Gelo]::Barra() -eq 0 -and [Gelo]::Windows() }
$global:LASTEXITCODE = 0
