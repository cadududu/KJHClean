# Instala de verdade e confere. Feito para as máquinas descartáveis do GitHub: não rode no seu computador.
param([Parameter(Mandatory)][string]$Programa)
$ErrorActionPreference = 'Stop'
# O motivo aparece na página do teste, e nada fica aberto segurando a máquina.
trap {
    Write-Host "::error::$($_.Exception.Message -replace "`r?`n", ' ')"
    Get-Process kjh-clean, KJH-Clean-Instalar -ErrorAction SilentlyContinue | Stop-Process -Force
    exit 1
}
if (-not $env:GITHUB_ACTIONS) { throw 'Este teste instala o programa. Rode somente no GitHub.' }
$env:KJH_TEST = '1'
$destino = "$env:LOCALAPPDATA\Programs\KJH Clean\kjh-clean.exe"
$instalador = "$env:RUNNER_TEMP\KJH-Clean-Instalar.exe"

function Conferir($nome, $certo) {
    if (-not $certo) { throw "FALHOU: $nome" }
    Write-Host "ok: $nome"
}
function Instalar {
    # Sem passar pelo Explorer, que perguntaria "tem certeza?" a uma máquina sem ninguém na frente.
    $p = Start-Process $instalador -PassThru -NoNewWindow
    $null = $p.Handle
    Conferir 'o instalador termina' $p.WaitForExit(60000)
    Conferir 'o instalador não dá erro' ($p.ExitCode -eq 0)
}
function Abertos { @(Get-Process kjh-clean -ErrorAction SilentlyContinue | Where-Object Path -eq $destino) }

# Olha o tempo todo se alguma barra do Windows aparece, mesmo que por um instante.
Add-Type @'
using System; using System.Threading; using System.Diagnostics; using System.Runtime.InteropServices;
public static class Barras {
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] static extern bool GetLayeredWindowAttributes(IntPtr h, out uint k, out byte a, out uint f);
  static bool Aparece(IntPtr h) { uint k, f; byte a; return IsWindowVisible(h) && !(GetLayeredWindowAttributes(h, out k, out a, out f) && (f & 2) != 0 && a == 0); }
  static volatile bool fim; static Thread t; static int vezes; static bool antes;
  public static int Quantas(bool visiveis) {
    int n = 0;
    foreach (var c in new[] { "Shell_TrayWnd", "Shell_SecondaryTrayWnd" }) {
      IntPtr h = IntPtr.Zero;
      while ((h = FindWindowEx(IntPtr.Zero, h, c, null)) != IntPtr.Zero) {
        uint p; GetWindowThreadProcessId(h, out p); string nome = "";
        try { nome = Process.GetProcessById((int)p).ProcessName; } catch { }
        if (nome == "explorer" && (!visiveis || Aparece(h))) n++;
      }
    }
    return n;
  }
  public static void Comecar() { fim = false; vezes = 0; antes = false; t = new Thread(() => { while (!fim) { bool v = Quantas(true) > 0; if (v && !antes) vezes++; antes = v; Thread.Sleep(1); } }); t.Start(); }
  public static int Parar() { fim = true; t.Join(); return vezes; }
}
'@

Copy-Item $Programa $instalador
# Como o navegador marca o que vem da internet.
Set-Content -Path $instalador -Stream Zone.Identifier -Value "[ZoneTransfer]`r`nZoneId=3"

Instalar
Conferir 'o programa foi copiado inteiro' ((Get-FileHash $destino).Hash -eq (Get-FileHash $Programa).Hash)
Conferir 'a cópia não pede confirmação toda vez' (-not (Get-Item $destino -Stream Zone.Identifier -ErrorAction SilentlyContinue))
Conferir 'há um atalho no Iniciar' (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\KJH Clean.lnk")
$registro = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\KJH Clean'
Conferir 'aparece em Aplicativos instalados' ("KJH Clean $($registro.DisplayVersion)" -eq (& $destino --version | Out-String).Trim())
Start-Sleep 8
Conferir 'o programa abriu e continua aberto' ((Abertos).Count -ge 1)

# De novo, por cima da versão que está aberta.
$antes = (Abertos).Id
Conferir 'há uma barra do Windows, e ela está escondida' ([Barras]::Quantas($false) -ge 1 -and [Barras]::Quantas($true) -eq 0)
[Barras]::Comecar()
Instalar
Start-Sleep 8
$vezes = [Barras]::Parar()
Conferir "a barra do Windows não pisca durante a troca (apareceu $vezes vezes)" ($vezes -eq 0)
Conferir 'instalar por cima troca o programa aberto' ((Abertos).Count -ge 1 -and -not ((Abertos).Id | Where-Object { $_ -in $antes }))

# Uma troca que não dá certo: a versão aberta sai, mas o arquivo está preso. A barra do Windows tem que voltar.
$preso = [IO.File]::Open($destino, 'Open', 'Read', 'Read')
$p = Start-Process $instalador -PassThru -NoNewWindow
$null = $p.Handle
Conferir 'a troca que falha termina com erro' ($p.WaitForExit(60000) -and $p.ExitCode -ne 0)
$preso.Close()
Start-Sleep 3
Conferir 'depois dela a barra do Windows volta' ((Abertos).Count -eq 0 -and [Barras]::Quantas($true) -ge 1)
Instalar
Start-Sleep 8
Conferir 'e a próxima instalação funciona' ((Abertos).Count -ge 1 -and [Barras]::Quantas($true) -eq 0)

Start-Process $destino '--quit' -Wait
Start-Sleep 5
Conferir 'ao fechar, a barra do Windows volta' ([Barras]::Quantas($true) -ge 1)
Conferir 'fecha quando pedido' ((Abertos).Count -eq 0)
$falha = "$env:LOCALAPPDATA\KJH Clean\crash.txt"
if (Test-Path $falha) { Get-Content $falha; throw 'FALHOU: o programa registrou uma falha' }
Write-Host 'ok: nenhuma falha registrada'
