# Aperta Alt+Tab de verdade e confere as prévias pelas cores na tela, também com programas e o Explorer travados.
param([Parameter(Mandatory)][string]$Programa)
$ErrorActionPreference = 'Stop'
$abertos = @()
trap {
    Write-Host "::error::$($_.Exception.Message -replace "`r?`n", ' ')"
    [Tela]::Continuar()
    Get-Process kjh-clean -ErrorAction SilentlyContinue | Stop-Process -Force
    $abertos | Stop-Process -Force -ErrorAction SilentlyContinue
    exit 1
}
if (-not $env:GITHUB_ACTIONS) { throw 'Este teste mexe na tela e no teclado. Rode somente no GitHub.' }
$env:KJH_TEST = '1'
$env:KJH_HOME = "$env:RUNNER_TEMP\kjh-janelas"
$Programa = (Resolve-Path $Programa).Path
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System; using System.Diagnostics; using System.Runtime.InteropServices;
public static class Tela {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll", SetLastError = true)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
  [DllImport("user32.dll")] public static extern void keybd_event(byte v, byte s, uint f, UIntPtr e);
  [DllImport("ntdll.dll")] static extern int NtSuspendProcess(IntPtr p);
  [DllImport("ntdll.dll")] static extern int NtResumeProcess(IntPtr p);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  public static bool Existe(string t) { return FindWindowW(null, t) != IntPtr.Zero; }
  public static void Minimizar(string t) { ShowWindow(FindWindowW(null, t), 6); }
  public static void Frente(string t) { SetForegroundWindow(FindWindowW(null, t)); }
  static Process parado;
  // Quantos milissegundos o programa leva para responder; -1 se não responde.
  public static long Resposta() {
    IntPtr h = FindWindowW("KjhCleanHost2", null), r; var t = Stopwatch.StartNew();
    return h != IntPtr.Zero && SendMessageTimeoutW(h, 0, IntPtr.Zero, IntPtr.Zero, 0, 3000, out r) != IntPtr.Zero ? t.ElapsedMilliseconds : -1;
  }
  public static void Parar() { parado = Process.GetProcessesByName("explorer")[0]; NtSuspendProcess(parado.Handle); }
  public static void Continuar() { if (parado != null) { NtResumeProcess(parado.Handle); parado = null; } }
}
'@
function Janela($cor, $x, $y, $l, $a, $extra) {
    $c = "Add-Type -AssemblyName System.Windows.Forms; `$f = New-Object Windows.Forms.Form -Property @{ Text = 'Teste $cor'; BackColor = '$cor'; StartPosition = 'Manual'; Left = $x; Top = $y; Width = $l; Height = $a }; $extra; [Windows.Forms.Application]::Run(`$f)"
    $p = Start-Process powershell -ArgumentList '-NoProfile', '-Command', "`"$c`"" -NoNewWindow -PassThru
    $script:abertos += $p
}
# Pontos de cada cor, fora do lugar onde as janelas de teste estão.
function Cores {
    $r = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object Drawing.Bitmap $r.Width, $r.Height
    $g = [Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen(0, 0, 0, 0, $b.Size)
    $n = @{ Vermelha = 0; Azul = 0; Verde = 0; Rosa = 0; Ciano = 0; Amarela = 0 }
    for ($y = 0; $y -lt $r.Height; $y += 4) {
        for ($x = 0; $x -lt $r.Width; $x += 4) {
            if ($y -lt 130 -and $x -lt 420) { continue }
            $c = $b.GetPixel($x, $y)
            if ($c.R -gt 200 -and $c.G -lt 60 -and $c.B -lt 60) { $n.Vermelha++ }
            if ($c.B -gt 200 -and $c.G -lt 60 -and $c.R -lt 60) { $n.Azul++ }
            if ($c.G -gt 200 -and $c.R -lt 60 -and $c.B -lt 60) { $n.Verde++ }
            if ($c.R -gt 200 -and $c.B -gt 200 -and $c.G -lt 60) { $n.Rosa++ }
            if ($c.G -gt 200 -and $c.B -gt 200 -and $c.R -lt 60) { $n.Ciano++ }
            if ($c.R -gt 200 -and $c.G -gt 200 -and $c.B -lt 60) { $n.Amarela++ }
        }
    }
    $g.Dispose(); $b.Dispose()
    $n
}
function Tecla($v, $solta) { [Tela]::keybd_event($v, 0, $(if ($solta) { 2 } else { 0 }), [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 }
function Conferir($nome, $certo, $detalhe) {
    if (-not $certo) { throw "FALHOU: $nome ($detalhe)" }
    Write-Host "ok: $nome ($detalhe)"
}
function Responde($quando) {
    $pior = 0
    foreach ($i in 1..15) {
        $t = [Tela]::Resposta()
        if ($t -lt 0) { throw "FALHOU: a barra travou $quando" }
        $pior = [Math]::Max($pior, $t)
        Start-Sleep -Milliseconds 200
    }
    Conferir "a barra responde $quando" ($pior -lt 1000) "no máximo $pior ms"
}

Janela Red 0 0 200 120
# Aparece e depois é minimizada.
Janela Blue 300 200 500 350 "`$t = New-Object Windows.Forms.Timer -Property @{ Interval = 3000 }; `$t.add_Tick({ `$t.Stop(); `$f.WindowState = 'Minimized' }); `$t.Start()"
# Para de responder depois de aparecer.
Janela Lime 210 0 200 120 "`$t = New-Object Windows.Forms.Timer -Property @{ Interval = 2000 }; `$t.add_Tick({ Start-Sleep 300 }); `$t.Start()"
# Páginas em um navegador de verdade: ele para de desenhar o que está coberto, como Spotify, Discord e Claude.
$edge = @("${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe", "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
function Pagina($nome, $cor) {
    $html = "$env:RUNNER_TEMP\$nome.html"
    Set-Content $html "<title>Pagina $nome</title><body style='background:$cor'></body>"
    $script:abertos += Start-Process $edge -PassThru -ArgumentList "--user-data-dir=$env:RUNNER_TEMP\edge", '--no-first-run', '--no-default-browser-check', '--window-position=100,180', '--window-size=500,350', "--app=file:///$($html -replace '\\', '/')"
    $fim = (Get-Date).AddSeconds(40)
    while (-not [Tela]::Existe("Pagina $nome")) { if ((Get-Date) -gt $fim) { throw "a página $nome não abriu" }; Start-Sleep -Milliseconds 300 }
    Start-Sleep 2
}
Pagina Amarela yellow
[Tela]::Minimizar('Pagina Amarela')
Pagina Ciano cyan
Pagina Rosa magenta
Janela Gray 40 140 700 460
Start-Sleep 5
# Minimizada quando já estava coberta: a pior situação.
[Tela]::Minimizar('Pagina Ciano')
Start-Sleep 4
$p = Start-Process $Programa -PassThru
Start-Sleep 8
Conferir 'o programa abriu' (-not $p.HasExited) $p.Id
Responde 'com um programa travado aberto'
$antes = Cores
Tecla 0x12; Tecla 0x09; Tecla 0x09 $true
Start-Sleep 2
$durante = Cores
Responde 'com o Alt+Tab aberto'
Tecla 0x1B; Tecla 0x1B $true; Tecla 0x12 $true
Start-Sleep 1
$texto = "antes $($antes | ConvertTo-Json -Compress), durante $($durante | ConvertTo-Json -Compress)" -replace '"', ''
Write-Host "::notice::Alt+Tab: $texto"
foreach ($c in @{ Vermelha = 'de uma janela normal' }, @{ Rosa = 'de um navegador coberto' }, @{ Azul = 'de uma janela minimizada' }, @{ Verde = 'de um programa travado' }) {
    $cor = @($c.Keys)[0]
    Conferir "o Alt+Tab mostra a prévia $($c[$cor])" ($durante[$cor] -gt $antes[$cor] + 300) $texto
}

[Tela]::Parar()
Responde 'com o Explorer travado'
[Tela]::Continuar()
Start-Process $Programa '--quit' -Wait
$abertos | Stop-Process -Force -ErrorAction SilentlyContinue
$global:LASTEXITCODE = 0
