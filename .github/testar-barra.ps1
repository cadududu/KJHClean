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
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class Barra {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string t);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [StructLayout(LayoutKind.Sequential)] struct D { public int size; public IntPtr h; public uint m, e; public int l, t, r, b; public IntPtr p; }
  [DllImport("shell32.dll")] static extern IntPtr SHAppBarMessage(uint m, ref D d);
  [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] static extern int SetWindowLong(IntPtr h, int i, int v);
  [DllImport("user32.dll")] static extern bool GetLayeredWindowAttributes(IntPtr h, out uint k, out byte a, out uint f);
  [DllImport("user32.dll")] static extern bool SetLayeredWindowAttributes(IntPtr h, uint k, byte a, uint f);
  static IntPtr Dela() {
    IntPtr h = IntPtr.Zero;
    while ((h = FindWindowExW(IntPtr.Zero, h, "Shell_TrayWnd", null)) != IntPtr.Zero) {
      uint pid; GetWindowThreadProcessId(h, out pid);
      try { if (System.Diagnostics.Process.GetProcessById((int)pid).ProcessName.ToLower() == "explorer") return h; } catch (ArgumentException) { }
    }
    return h;
  }
  // Do jeito que o Explorer a fez: sem nada nosso.
  public static bool Comum() { return (GetWindowLong(Dela(), -20) & 0x80000) == 0; }
  public static bool Transparente() { uint k, f; byte a; return GetLayeredWindowAttributes(Dela(), out k, out a, out f) && (f & 2) != 0 && a == 0; }
  public static void Transparencia(bool sim) {
    IntPtr h = Dela(); int e = GetWindowLong(h, -20);
    if (sim) { SetWindowLong(h, -20, e | 0x80000); SetLayeredWindowAttributes(h, 0, 0, 2); }
    else { SetLayeredWindowAttributes(h, 0, 255, 2); SetWindowLong(h, -20, e & ~0x80000); }
  }
  // -1: não existe. 0: não se vê. 1: visível.
  public static int Ver() { IntPtr h = Dela(); return h == IntPtr.Zero ? -1 : IsWindowVisible(h) && !Transparente() ? 1 : 0; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
  // O mesmo aviso que o Windows dá ao desligar.
  public static void Desligar() {
    IntPtr h = FindWindowW("KjhCleanHost2", null), r;
    SendMessageTimeoutW(h, 0x11, IntPtr.Zero, IntPtr.Zero, 0, 5000, out r);
    SendMessageTimeoutW(h, 0x16, (IntPtr)1, IntPtr.Zero, 0, 5000, out r);
  }
  // Por quantos milésimos de segundo se vê alguma barra do Explorer.
  static volatile bool fim; static System.Threading.Thread olho; static long visto;
  public static void Olhar() {
    fim = false; visto = 0;
    olho = new System.Threading.Thread(() => {
      var c = System.Diagnostics.Stopwatch.StartNew(); long antes = 0;
      while (!fim) { bool v = Ver() == 1; long t = c.ElapsedMilliseconds; if (v) visto += t - antes; antes = t; System.Threading.Thread.Sleep(1); }
    });
    olho.Start();
  }
  public static long Visto() { fim = true; olho.Join(); return visto; }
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
function Voltou { [Barra]::Ver() -eq 1 -and [Barra]::Comum() -and [Barra]::Estado() -eq $script:estado -and -not (Test-Path $nota) }
function Escondida { [Barra]::Ver() -eq 0 -and (Test-Path $nota) }

if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
Conferir 'o Windows tem uma barra visível' { [Barra]::Ver() -eq 1 } 60
$estado = [Barra]::Estado()

# O que se vê na faixa da barra, ponto por ponto, e quanto disso mudou.
function Foto {
    $t = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $f = New-Object Drawing.Bitmap $t.Width, 40
    $g = [Drawing.Graphics]::FromImage($f)
    $g.CopyFromScreen(0, $t.Height - 40, 0, 0, $f.Size)
    $g.Dispose()
    $f
}
function Mudou($a, $b) {
    $n = 0; $total = 0
    for ($x = 0; $x -lt $a.Width; $x += 4) { for ($y = 0; $y -lt 40; $y += 4) { $total++; if ($a.GetPixel($x, $y).ToArgb() -ne $b.GetPixel($x, $y).ToArgb()) { $n++ } } }
    [int](100 * $n / $total)
}
Start-Sleep 3
$antes = Foto
[Barra]::Transparencia($true)
Start-Sleep 1
$durante = Foto
[Barra]::Transparencia($false)
Start-Sleep 2
$depois = Foto
Write-Host "::notice::Transparência: some $(Mudou $antes $durante)% da faixa, e depois $(Mudou $antes $depois)% ficou diferente"
Conferir 'transparente, a barra do Windows não aparece na tela' { (Mudou $antes $durante) -ge 50 }
Conferir 'e depois ela volta igual' { (Mudou $antes $depois) -le 10 }

# Quem só experimenta não muda nada no próprio perfil.
function Perfil { (Get-ChildItem $env:KJH_HOME -Recurse -File | Sort-Object FullName | ForEach-Object { "$($_.FullName) $((Get-FileHash $_.FullName).Hash)" }) -join "`n" }
$teste = Join-Path ([IO.Path]::GetTempPath()) 'kjh-clean-try-*'
New-Item $env:KJH_HOME -ItemType Directory -Force | Out-Null
[IO.File]::WriteAllText("$env:KJH_HOME\config.toml", "[general]`nwelcomed = true`n[feeds]`nclipboard = true`n")
[IO.File]::WriteAllText("$env:KJH_HOME\marca.txt", 'minha')
$perfil = Perfil
$p = Abrir '--try'
Start-Sleep 6
Conferir 'a experiência usa uma pasta só dela' { Test-Path $teste }
Set-Clipboard 'um texto de mentira'
Start-Sleep 2
Conferir '--try não mexe na barra' { -not $p.HasExited -and (Voltou) }
Start-Process $Programa '--quit' -Wait
Conferir '--try fecha' { $p.HasExited }
Conferir '--try não muda nada no perfil' { (Perfil) -eq $perfil }
Conferir '--try não deixa nada para trás' { -not (Test-Path $teste) }
Remove-Item $env:KJH_HOME -Recurse -Force

$p = Abrir
Conferir 'a barra é escondida' { Escondida }
Conferir 'e está transparente, para não piscar se o Windows a mostrar' { [Barra]::Transparente() }
Start-Process $Programa '--quit' -Wait
Conferir 'volta ao fechar' { Voltou }
Conferir 'com a mesma aparência' { (Mudou $antes (Foto)) -le 10 }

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

# Desligar o Windows devolve a barra, a não ser que a pessoa tenha pedido para iniciar sem ela.
$inicio = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
if (-not (Test-Path $inicio)) { New-Item $inicio -Force | Out-Null }
Set-ItemProperty $inicio 'KJH Clean' "`"$Programa`""
$p = Abrir
Conferir 'escondida de novo' { Escondida }
Start-Sleep 3
[Barra]::Desligar()
Conferir 'ao desligar, a barra volta' { Voltou }
Stop-Process $p -Force -ErrorAction SilentlyContinue
Start-Sleep 3
$config = "$env:KJH_HOME\config.toml"
$texto = if (Test-Path $config) { Get-Content $config -Raw } else { '' }
$texto = if ($texto -match 'clean_start = false') { $texto -replace 'clean_start = false', 'clean_start = true' } else { "[general]`nclean_start = true`n" }
[IO.File]::WriteAllText($config, $texto)
$p = Abrir
Conferir 'escondida de novo' { Escondida }
Start-Sleep 3
[Barra]::Desligar()
Start-Sleep 5
Conferir 'com o início limpo, a barra continua escondida ao desligar' { (Escondida) -and ([Barra]::Estado() -band 1) }
Stop-Process $p -Force -ErrorAction SilentlyContinue
Start-Sleep 5
# Aqui o Windows não desligou de verdade, e o Explorer pode mostrar a janela de novo. O que passa para a próxima
# sessão é o modo de se esconder sozinha e a anotação de que há algo a devolver.
Conferir 'e fica pronta para a próxima sessão' { ([Barra]::Estado() -band 1) -and (Test-Path $nota) -and (Test-Path "$env:KJH_HOME\taskbar-stays-hidden.txt") }
Stop-Process -Name explorer -Force
Start-Sleep 5
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
Conferir 'o Explorer voltou' { [Barra]::Ver() -ge 0 } 60
Write-Host "::notice::Início limpo: com o Explorer novo, estado $([Barra]::Estado()) (1 = se esconde sozinha)"
$p = Abrir
Conferir 'a barra antiga some no início limpo' { (Escondida) -and ([Barra]::Estado() -band 1) }
Start-Process $Programa '--quit' -Wait
Conferir 'e volta como era ao fechar' { Voltou }
# Como o Windows abre o programa: ele já está lá quando o Explorer faz a barra, e ninguém deve vê-la.
$p = Abrir
Conferir 'escondida de novo' { Escondida }
Start-Sleep 3
[Barra]::Desligar()
Start-Sleep 3
Get-Process kjh-clean | Stop-Process -Force
Stop-Process -Name explorer -Force
$p = Abrir '--logon'
[Barra]::Olhar()
Start-Sleep 2
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }
Conferir 'ao entrar no Windows, a barra antiga some' { (Escondida) -and ([Barra]::Estado() -band 1) } 60
Start-Sleep 8
$visto = [Barra]::Visto()
Write-Host "::notice::Ao entrar no Windows, a barra antiga ficou $visto ms à vista"
Conferir 'e quase não se vê antes disso' { $visto -lt 150 } 1
Conferir 'e continua escondida' { -not $p.HasExited -and (Escondida) }
Start-Process $Programa '--quit' -Wait
Conferir 'e volta como era ao fechar' { Voltou }
Remove-ItemProperty $inicio 'KJH Clean'
if (Test-Path "$env:KJH_HOME\crash.txt") { Get-Content "$env:KJH_HOME\crash.txt"; throw 'FALHOU: o programa registrou uma falha' }
