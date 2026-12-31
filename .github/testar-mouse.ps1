# Usa o mouse de verdade na barra: arrasta as ilhas e clica no canto que mostra a área de trabalho.
# São duas partes independentes, para o GitHub rodar as duas ao mesmo tempo: 'uso' e 'visual'. Sem escolher, roda tudo.
param([Parameter(Mandatory)][string]$Programa, [ValidateSet('tudo', 'uso', 'visual')][string]$Parte = 'tudo')
$ErrorActionPreference = 'Stop'
trap {
    Write-Host "::error::$($_.Exception.Message -replace "`r?`n", ' ')"
    Get-Process kjh-clean -ErrorAction SilentlyContinue | Stop-Process -Force
    if ($janela) { $janela | Stop-Process -Force -ErrorAction SilentlyContinue }
    exit 1
}
if (-not $env:GITHUB_ACTIONS) { throw 'Este teste mexe no mouse. Rode somente no GitHub.' }
$env:KJH_TEST = '1'
$env:KJH_HOME = "$env:RUNNER_TEMP\kjh-mouse"
$Programa = (Resolve-Path $Programa).Path
Add-Type -AssemblyName System.Windows.Forms, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Collections.Generic; using System.Text; using System.Runtime.InteropServices;
public static class Mouse {
  delegate bool Cada(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Cada c, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern int GetWindowTextLengthW(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [StructLayout(LayoutKind.Sequential)] struct P { public int x, y; }
  [DllImport("user32.dll")] static extern bool GetCursorPos(out P p);
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  static Mouse() { SetProcessDPIAware(); }
  public static IntPtr Barra() {
    IntPtr r = IntPtr.Zero;
    EnumWindows((h, l) => { var s = new StringBuilder(64); GetClassNameW(h, s, 64); if (s.ToString() == "KjhClean" && GetWindowTextLengthW(h) > 0) r = h; return true; }, IntPtr.Zero);
    return r;
  }
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr h);
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern void keybd_event(byte v, byte s, uint f, UIntPtr e);
  [StructLayout(LayoutKind.Sequential)] struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  public static int[] Lugar(string t) { R r; GetWindowRect(FindWindowW(null, t), out r); return new[] { r.l, r.t, r.r, r.b }; }
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr z, int x, int y, int l, int a, uint f);
  // Sem mudar o que está na frente do quê.
  public static void Por(string t, int x, int y, int l, int a) { SetWindowPos(FindWindowW(null, t), IntPtr.Zero, x, y, l, a, 0x14); }
  public static void Segurar(byte v, bool sim) { keybd_event(v, 0, sim ? 0u : 2u, UIntPtr.Zero); System.Threading.Thread.Sleep(80); }
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  static string Classe(IntPtr h) { var s = new StringBuilder(64); GetClassNameW(h, s, 64); return s.ToString(); }
  public static string Em(int x, int y) { P p; p.x = x; p.y = y; return Classe(GetAncestor(WindowFromPoint(p), 2)); }
  [StructLayout(LayoutKind.Sequential)] struct CI { public int n, f; public IntPtr c; public P p; }
  [DllImport("user32.dll")] static extern bool GetCursorInfo(ref CI c);
  // 1 é visível; 0, escondido por algum programa.
  public static int Ponteiro() { var c = new CI(); c.n = Marshal.SizeOf(typeof(CI)); GetCursorInfo(ref c); return c.c == IntPtr.Zero ? 0 : c.f; }
  public static string NaFrente() { return Classe(GetForegroundWindow()); }
  // A janela que desenha a barra não tem título. A outra, a de Barra(), é transparente e só recebe os cliques.
  public static bool BarraVisivel() {
    bool r = false;
    EnumWindows((h, l) => { if (Classe(h) == "KjhClean" && GetWindowTextLengthW(h) == 0 && IsWindowVisible(h)) r = true; return true; }, IntPtr.Zero);
    return r;
  }
  public static bool Maximizada(string t) { return IsZoomed(FindWindowW(null, t)); }
  [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr h, int n);
  // Sem moldura nenhuma e do tamanho da tela toda.
  public static bool Cheia(string t, int l, int a) {
    IntPtr h = FindWindowW(null, t); var r = Lugar(t);
    return h != IntPtr.Zero && (GetWindowLongW(h, -16) & 0x00C40000) == 0 && r[0] <= 0 && r[1] <= 0 && r[2] >= l && r[3] >= a;
  }
  public static string Conta(string t) {
    IntPtr h = FindWindowW(null, t);
    return "estilo " + GetWindowLongW(h, -16).ToString("X8") + "/" + GetWindowLongW(h, -20).ToString("X8") + ", lugar " + string.Join(",", Array.ConvertAll(Lugar(t), x => x.ToString()))
      + ", maximizada " + IsZoomed(h) + ", na frente " + (GetForegroundWindow() == h ? "ela" : NaFrente()) + ", barra " + (BarraVisivel() ? "visível" : "escondida");
  }
  [DllImport("user32.dll")] static extern bool SystemParametersInfoW(uint a, uint n, IntPtr v, uint f);
  // Os efeitos de animação do Windows. O 2 avisa os programas abertos.
  public static void Animacoes(bool sim) { SystemParametersInfoW(0x1043, 0, new IntPtr(sim ? 1 : 0), 2); }
  public static void Frente(string t) { SetForegroundWindow(FindWindowW(null, t)); }
  public static void Tecla(byte v) { keybd_event(v, 0, 0, UIntPtr.Zero); keybd_event(v, 0, 2, UIntPtr.Zero); }
  [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  // Nos testes o programa nunca pega o teclado, então a tecla vai direto para a janela dele.
  public static void TeclaNaBarra(byte v) { PostMessageW(Barra(), 0x100, (IntPtr)v, IntPtr.Zero); }
  public static void LetraNaBarra(char c) { PostMessageW(Barra(), 0x102, (IntPtr)c, IntPtr.Zero); }
  public static bool Minimizada(string t) { return IsIconic(FindWindowW(null, t)); }
  public static void Ir(int x, int y) {
    P p; GetCursorPos(out p);
    for (int i = 1; i <= 20; i++) { SetCursorPos(p.x + (x - p.x) * i / 20, p.y + (y - p.y) * i / 20); System.Threading.Thread.Sleep(15); }
  }
  public static void Rodar(int n) { mouse_event(0x0800u, 0, 0, unchecked((uint)(n * 120)), UIntPtr.Zero); System.Threading.Thread.Sleep(80); }
  public static void Direito() { mouse_event(8u, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(80); mouse_event(16u, 0, 0, 0, UIntPtr.Zero); }
  public static void Apertar(bool sim) { mouse_event(sim ? 2u : 4u, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(80); }
}
'@
function Conferir($nome, [scriptblock]$certo, $detalhe) {
    $fim = (Get-Date).AddSeconds(12)
    while (-not (& $certo)) {
        if ((Get-Date) -gt $fim) { throw "FALHOU: $nome ($(if ($detalhe) { & $detalhe }))" }
        Start-Sleep -Milliseconds 200
    }
    Write-Host "ok: $nome"
}
# O que há na barra, da esquerda para a direita, como um leitor de tela vê.
function Partes {
    $raiz = [Windows.Automation.AutomationElement]::FromHandle([Mouse]::Barra())
    $raiz.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { [pscustomobject]@{ Nome = $_.Current.Name; R = $_.Current.BoundingRectangle } } |
        Where-Object { $_.R.Width -gt 0 -and $_.R.Width -lt 800 } | Sort-Object { $_.R.X }
}
function Ordem {
    $t = Get-Content "$env:KJH_HOME\config.toml" -Raw
    ([regex]::Match($t, '(?s)\norder = \[(.*?)\]').Groups[1].Value -replace '[\s"]', '').Trim(',')
}
function Arrastar($de, $ate) {
    $y = [int]($de.Y + $de.Height / 2)
    [Mouse]::Ir([int]($de.X + $de.Width / 2), $y); Start-Sleep -Milliseconds 300
    [Mouse]::Apertar($true); [Mouse]::Ir($ate, $y); Start-Sleep -Milliseconds 400; [Mouse]::Apertar($false)
    Start-Sleep 1
}

# A pílula é a mais alta.
function Pilula { (Partes | Sort-Object { -$_.R.Height } | Select-Object -First 1).R }
function Achar($nome) { Partes | Where-Object Nome -match $nome | Select-Object -First 1 }
function ClicarEm($nome) { $r = (Achar $nome).R; [Mouse]::Ir([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); Start-Sleep -Milliseconds 300; [Mouse]::Apertar($true); [Mouse]::Apertar($false); Start-Sleep 1 }
function Lado { ([regex]::Match((Get-Content "$env:KJH_HOME\config.toml" -Raw), '(?m)^edge = "(\w+)"').Groups[1].Value) }
[Mouse]::NaFrente() | Out-Null # Antes de medir a tela: é aqui que o teste passa a ver os pixels de verdade.
$tela = [Windows.Forms.Screen]::PrimaryScreen.Bounds
Add-Type 'using System; using System.Runtime.InteropServices; public static class Area { [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; } [DllImport("user32.dll")] static extern bool SystemParametersInfoW(uint a, uint n, out R r, uint f); public static R Livre() { R r; SystemParametersInfoW(48, 0, out r, 0); return r; } }'
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe; Start-Sleep 5 }
New-Item -ItemType Directory $env:KJH_HOME -Force | Out-Null

# Primeira parte: arrastar, clicar, janelas em tela cheia, atalhos e configurações.
if ($Parte -ne 'visual') {
[IO.File]::WriteAllText("$env:KJH_HOME\config.toml", "[general]`nwelcomed = true`n[bar]`norder = [`"memory`", `"status`", `"pill`", `"apps`"]`n")
$codigo = "Add-Type -AssemblyName System.Windows.Forms; [Windows.Forms.Application]::Run((New-Object Windows.Forms.Form -Property @{ Text = 'Teste Mouse' }))"
$janela = Start-Process powershell -ArgumentList '-NoProfile', '-Command', "`"$codigo`"" -NoNewWindow -PassThru
$p = Start-Process $Programa -PassThru
Start-Sleep 10
Partes | ForEach-Object { Write-Host "$($_.Nome): $($_.R)" }

$memoria = (Partes | Where-Object Nome -like 'Mem*' | Select-Object -First 1).R
Arrastar $memoria ($tela.Width - 30)
Conferir 'uma ilha vai para o fim da barra' { (Ordem) -eq 'status,pill,apps,memory' } { Ordem }
$antes = Pilula
$y = [int]($antes.Y + $antes.Height / 2)
[Mouse]::Ir([int]$antes.Right - 4, $y); Start-Sleep -Milliseconds 300
[Mouse]::Apertar($true); [Mouse]::Ir([int]$antes.Right + 60, $y); Start-Sleep -Milliseconds 300; [Mouse]::Apertar($false)
Conferir 'puxar a borda alarga a pílula' { (Pilula).Width -gt $antes.Width + 80 } { "$($antes.Width) para $((Pilula).Width)" }
Start-Sleep 1
$pilula = Pilula
Arrastar $pilula 30
Conferir 'a pílula também pode ser arrastada' { (Ordem) -eq 'pill,status,apps,memory' } { Ordem }

# As configurações abrem no meio e podem ser puxadas pelo topo, mas nunca para fora da tela.
# Qualquer ilha fica menor quando a borda é puxada para dentro, e volta quando é puxada para fora.
$antes = (Achar '^Mem').R
function PuxarBorda($dx) {
    $r = (Achar '^Mem').R; $y = [int]($r.Y + $r.Height / 2); $x = [int]$r.X + 4
    [Mouse]::Ir($x, $y); Start-Sleep -Milliseconds 300
    [Mouse]::Apertar($true); [Mouse]::Ir(($x + $dx), $y); Start-Sleep -Milliseconds 300; [Mouse]::Apertar($false)
    Start-Sleep 1
}
PuxarBorda 40
Conferir 'puxar a borda diminui a memória' { (Achar '^Mem').R.Width -lt $antes.Width - 20 } { "$($antes.Width) para $((Achar '^Mem').R.Width)" }
PuxarBorda -40
Conferir 'puxar para fora devolve o tamanho dela' { [math]::Abs((Achar '^Mem').R.Width - $antes.Width) -le 2 } { "$($antes.Width) para $((Achar '^Mem').R.Width)" }
# Uma ilha puxada até outro lado da tela leva a barra inteira.
function Levar($x, $y, $lado = 0) {
    $r = (Achar '^Mem').R
    [Mouse]::Ir([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); Start-Sleep -Milliseconds 300
    [Mouse]::Apertar($true)
    # Antes de sair da barra, passa por cima das vizinhas.
    if ($lado) { [Mouse]::Ir([int]($r.X + $r.Width / 2 + $lado), [int]($r.Y + $r.Height / 2)); Start-Sleep -Milliseconds 300; $script:meio = Ordem }
    [Mouse]::Ir($x, $y); Start-Sleep -Milliseconds 500; [Mouse]::Apertar($false)
    Start-Sleep 3
}
$ordem = Ordem
Levar ([int]($tela.Width / 2)) 6 450
Conferir 'uma ilha leva a barra para cima' { (Lado) -eq 'top' -and (Achar '^Mem').R.Y -lt 60 } { "$(Lado), $((Achar '^Mem').R)" }
Levar ([int]($tela.Width / 2)) ([int]($tela.Height / 2))
Conferir 'solta no meio da tela, a barra não sai do lugar' { (Lado) -eq 'top' } { Lado }
Levar ([int]($tela.Width / 2)) ($tela.Height - 6)
Conferir 'e a traz de volta para baixo' { (Lado) -eq 'bottom' -and (Achar '^Mem').R.Y -gt $tela.Height - 80 } { "$(Lado), $((Achar '^Mem').R)" }
Conferir 'mudar a barra de lado não muda a ordem das ilhas' { (Ordem) -eq $ordem } { "$ordem, no caminho $meio, agora $(Ordem)" }
$r = (Achar '^Mem').R
[Mouse]::Ir([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); [Mouse]::Direito()
Conferir 'o botão direito na barra abre o menu' { Achar '^(Settings|Configurações)$' } { (Partes).Nome -join '; ' }
Start-Sleep 1
$r = (Achar '^(Settings|Configurações)$').R
[Mouse]::Ir([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); [Mouse]::Apertar($true); [Mouse]::Apertar($false)
Conferir 'as configurações abrem' { Achar '^(General|Geral)$' } { (Partes).Nome -join '; ' }
Start-Sleep 1
$antes = (Achar '^(General|Geral)$').R
function Puxar($dx, $dy) {
    $r = (Achar '^(General|Geral)$').R
    $de = @([int]($r.X + 60), [int]($r.Y - 75))
    [Mouse]::Ir($de[0], $de[1]); Start-Sleep -Milliseconds 300
    [Mouse]::Apertar($true); [Mouse]::Ir(($de[0] + $dx), ($de[1] + $dy)); Start-Sleep -Milliseconds 300; [Mouse]::Apertar($false)
    Start-Sleep 1
}
Puxar -40 0
Conferir 'as configurações vão para onde são puxadas' { [math]::Abs((Achar '^(General|Geral)$').R.X - ($antes.X - 40)) -le 3 } { "$antes para $((Achar '^(General|Geral)$').R)" }
Puxar -900 0
Conferir 'as configurações não saem da tela' { $x = (Achar '^(General|Geral)$').R.X; $x -ge 0 -and $x -lt $antes.X - 45 } { "$((Achar '^(General|Geral)$').R)" }
# Ir para outra janela não fecha as configurações.
[Mouse]::Frente('KJH Clean'); Start-Sleep 1
Conferir 'as configurações podem ter o teclado' { [Mouse]::NaFrente() -eq 'KjhClean' } { [Mouse]::NaFrente() }
[Mouse]::Frente('Teste Mouse'); Start-Sleep 1
Conferir 'o teclado vai para a outra janela' { [Mouse]::NaFrente() -ne 'KjhClean' } { [Mouse]::NaFrente() }
Start-Sleep 1
if (-not (Achar '^(General|Geral)$')) { throw 'FALHOU: as configurações fecharam ao ir para outra janela' }
Write-Host 'ok: as configurações ficam abertas ao ir para outra janela'
function Clicar($nome) { $r = (Achar $nome).R; [Mouse]::Ir([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); Start-Sleep -Milliseconds 300; [Mouse]::Apertar($true); [Mouse]::Apertar($false); Start-Sleep 1 }
# Cada desenho do som é escolhido com um clique, e fica guardado.
Clicar '^(Pill and panel|Pílula e painel)$'
Conferir 'a página da pílula tem os desenhos do som' { Achar '^(Dots|Pontos)$' } { (Partes).Nome -join '; ' }
$g = (Achar '^(General|Geral)$').R
[Mouse]::Ir([int]($g.Right + 200), [int]($g.Y + 200)); 1..6 | ForEach-Object { [Mouse]::Rodar(-1) }; Start-Sleep 1
function Desenho { [regex]::Match((Get-Content "$env:KJH_HOME\config.toml" -Raw), '(?m)^dance = "(\w+)"').Groups[1].Value }
# Uma música de mentira, só com o nome, para a pílula mostrar o desenho. Aqui não há som nenhum para medir, como em alguns
# fones, e mesmo assim ele não pode virar um traço reto. Cada um tem as suas partes: cinco barras, nove finas, uma linha ou sete colunas de pontos.
$musica = Start-Process powershell -PassThru -NoNewWindow -ArgumentList '-NoProfile', '-Command', "`"[void][Windows.Media.Playback.MediaPlayer, Windows.Media, ContentType = WindowsRuntime]; `$m = New-Object Windows.Media.Playback.MediaPlayer; `$m.CommandManager.IsEnabled = `$false; `$s = `$m.SystemMediaTransportControls; `$s.IsEnabled = `$true; `$s.IsPlayEnabled = `$true; `$s.IsPauseEnabled = `$true; `$u = `$s.DisplayUpdater; `$u.Type = 'Music'; `$u.MusicProperties.Title = 'Musica de Teste'; `$u.MusicProperties.Artist = 'Ninguem'; `$u.Update(); `$s.PlaybackStatus = 'Playing'; Start-Sleep 600; `$m.Dispose()`""
Conferir 'a pílula mostra a música' { Achar '^Musica de Teste' } { (Partes).Nome -join '; ' }
Add-Type -AssemblyName System.Drawing
function PartesDoSom {
    $r = (Achar '^Musica de Teste').R; $l = 54; $a = 20
    $b = New-Object Drawing.Bitmap $l, $a
    $g = [Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen([int]$r.Right - 62, [int]($r.Y + $r.Height / 2) - 10, 0, 0, $b.Size); $g.Dispose()
    $fundo = $b.GetPixel(0, 10); $fundo = [int]$fundo.R + $fundo.G + $fundo.B
    $longe = New-Object 'int[,]' $l, $a; $mais = 0
    foreach ($x in 0..($l - 1)) { foreach ($y in 0..($a - 1)) { $c = $b.GetPixel($x, $y); $d = [math]::Abs([int]$c.R + $c.G + $c.B - $fundo); $longe[$x, $y] = $d; if ($d -gt $mais) { $mais = $d } } }
    $b.Dispose()
    $n = 0; $dentro = $false; $linhas = @{}; $script:linha = ''; $script:forma = ''
    foreach ($x in 0..($l - 1)) {
        $e = $false; $alto = 0
        foreach ($y in 0..($a - 1)) { if ($longe[$x, $y] * 2 -gt $mais) { $e = $true; $alto++; $linhas[$y] = 1 } }
        $script:forma += "$alto "
        $script:linha += if ($e) { '#' } else { '.' }
        if ($e -and -not $dentro) { $n++ }; $dentro = $e
    }
    $script:altura = $linhas.Count
    $n
}
$partes = @{ thin = 9; curve = 1; dots = 7; bars = 5 }
foreach ($d in @('^(Thin bars|Barras finas)$', 'thin'), @('^(Wave|Onda)$', 'curve'), @('^(Dots|Pontos)$', 'dots'), @('^(Bars|Barras)$', 'bars')) {
    Clicar $d[0]
    Conferir "o clique escolhe o desenho $($d[1])" { (Desenho) -eq $d[1] } { "guardado: $(Desenho), em $((Achar $d[0]).R), $((Partes | ForEach-Object { "$($_.Nome) $($_.R)" }) -join '; ')" }
    Conferir "a pílula troca para o desenho $($d[1])" { (PartesDoSom) -eq $partes[$d[1]] } { "$(PartesDoSom) partes: $linha, altura $altura" }
    Conferir "o desenho $($d[1]) não fica reto" { (PartesDoSom) -and $altura -gt 6 } { "$(PartesDoSom) partes: $linha, altura $altura" }
}
# Ele também se mexe com os efeitos de animação do Windows desligados.
function Formas { @(1..8 | ForEach-Object { [void](PartesDoSom); $forma; Start-Sleep -Milliseconds 150 } | Sort-Object -Unique).Count }
Conferir 'o desenho se mexe' { (Formas) -ge 3 } { "$(Formas) formas, a última: $forma" }
[Mouse]::Animacoes($false); Start-Sleep 2
Conferir 'o desenho se mexe com as animações do Windows desligadas' { (Formas) -ge 3 } { "$(Formas) formas, a última: $forma" }
[Mouse]::Animacoes($true); Start-Sleep 1
$musica | Stop-Process -Force
Clicar '^(General|Geral)$'
# O Iniciar toma o lugar delas, e elas voltam depois dele.
[Mouse]::Tecla(0x5B)
Conferir 'o Iniciar abre no lugar das configurações' { -not (Achar '^(General|Geral)$') } { (Partes).Nome -join '; ' }
Start-Sleep 1
[Mouse]::Tecla(0x5B)
Conferir 'sem o Iniciar, as configurações voltam' { Achar '^(General|Geral)$' } { (Partes).Nome -join '; ' }
Start-Sleep 1
# A pesquisa acha uma opção de outra página, e minimizar guarda o que foi pesquisado.
foreach ($c in 'alt+tab'.ToCharArray()) { [Mouse]::LetraNaBarra($c); Start-Sleep -Milliseconds 100 }
Conferir 'a pesquisa acha uma opção de outra página' { Achar '^Alt\+Tab' } { (Partes).Nome -join '; ' }
Clicar '^(Minimize|Minimizar)$'
Conferir 'as configurações são minimizadas' { -not (Achar '^(General|Geral)$') } { (Partes).Nome -join '; ' }
# Abertas ou minimizadas, elas são um aplicativo da barra: um clique traz de volta e outro minimiza.
$minhas = '^KJH Clean: (Settings|Configurações)'
Conferir 'as configurações ficam na dock' { Achar $minhas } { (Partes).Nome -join '; ' }
ClicarEm $minhas
Conferir 'o ícone da dock traz as configurações de volta' { Achar '^(General|Geral)$' } { (Partes).Nome -join '; ' }
ClicarEm $minhas
Conferir 'e outro clique nele minimiza' { -not (Achar '^(General|Geral)$') -and (Achar $minhas) } { (Partes).Nome -join '; ' }
$r = (Achar '^Mem').R
[Mouse]::Ir([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); [Mouse]::Direito()
Conferir 'o menu abre com elas minimizadas' { Achar '^(Settings|Configurações)$' } { (Partes).Nome -join '; ' }
Start-Sleep 1
Clicar '^(Settings|Configurações)$'
Conferir 'e elas voltam como estavam' { (Achar '^(General|Geral)$') -and (Achar '^Alt\+Tab') } { (Partes).Nome -join '; ' }
Clicar '^(Clear the search|Limpar a pesquisa)$'
Conferir 'limpar a pesquisa volta para a página' { (Achar '^(General|Geral)$') -and -not (Achar '^Alt\+Tab') } { (Partes).Nome -join '; ' }
# Em teste a barra nunca pega o teclado, então o Esc não chegaria até ela.
$r = (Achar '^(Close|Fechar)$').R
[Mouse]::Ir([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); [Mouse]::Apertar($true); [Mouse]::Apertar($false)
Conferir 'as configurações fecham no X' { -not (Achar '^(General|Geral)$') -and -not (Achar $minhas) } { (Partes).Nome -join '; ' }
Start-Sleep 1

Conferir 'a janela de teste está aberta' { -not [Mouse]::Minimizada('Teste Mouse') }
$l = [Mouse]::Lugar('Teste Mouse')
$meio = @([int](($l[0] + $l[2]) / 2), [int](($l[1] + $l[3]) / 2))
function Escondida { [Mouse]::Minimizada('Teste Mouse') -or [Mouse]::Em($meio[0], $meio[1]) -in 'Progman', 'WorkerW' }
$onde = { "no lugar dela: $([Mouse]::Em($meio[0], $meio[1])), na frente: $([Mouse]::NaFrente()), no canto: $([Mouse]::Em($canto[0], $canto[1]))" }
$canto = @(($tela.Width - 3), ($tela.Height - 4))
[Mouse]::Ir($canto[0], $canto[1]); [Mouse]::Apertar($true); [Mouse]::Apertar($false)
Conferir 'o canto da barra mostra a área de trabalho' { Escondida } $onde
Conferir 'a barra continua lá' { (Partes).Count -gt 3 }
Start-Sleep 1
[Mouse]::Apertar($true); [Mouse]::Apertar($false)
Conferir 'outro clique traz as janelas de volta' { -not (Escondida) } $onde

# Uma janela arrastada para fora do Alt+Tab vai para onde foi solta, mesmo que o Alt seja solto antes.
Start-Sleep 1
$lugar = [Mouse]::Lugar('Teste Mouse')
[Mouse]::Segurar(0x12, $true); [Mouse]::Tecla(9); Start-Sleep 2
$previa = Partes | Where-Object { $_.Nome -eq 'Teste Mouse' } | Select-Object -First 1
if (-not $previa) { [Mouse]::Segurar(0x12, $false); throw 'FALHOU: a janela de teste não está no Alt+Tab' }
$r = $previa.R
[Mouse]::Ir([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); Start-Sleep -Milliseconds 300
$alvo = @([int]($tela.Width - 200), 180)
[Mouse]::Apertar($true); [Mouse]::Ir($alvo[0], $alvo[1])
[Mouse]::Segurar(0x12, $false); Start-Sleep -Milliseconds 400
[Mouse]::Apertar($false)
Conferir 'arrastar do Alt+Tab leva a janela' {
    $l = [Mouse]::Lugar('Teste Mouse')
    ($l -join ',') -ne ($lugar -join ',') -and $l[0] -lt $alvo[0] -and $l[2] -gt $alvo[0] -and $l[1] -lt $alvo[1] -and $l[3] -gt $alvo[1]
} { "de $($lugar -join ',') para $([Mouse]::Lugar('Teste Mouse') -join ','), solta em $($alvo -join ',')" }

# Uma janela sem moldura que cobre a tela toda, como a de um jogo.
$cheia = Start-Process powershell -PassThru -NoNewWindow -ArgumentList '-NoProfile', '-Command', "`"Add-Type -AssemblyName System.Windows.Forms; `$f = New-Object Windows.Forms.Form; `$f.Text = 'Janela Cheia'; `$f.FormBorderStyle = 'None'; `$f.StartPosition = 'Manual'; `$f.Bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds; `$f.BackColor = 'Black'; `$f.Add_Shown({ `$f.Activate() }); [Windows.Forms.Application]::Run(`$f)`""
Conferir 'a janela de teste cobre a tela' { [Mouse]::Cheia('Janela Cheia', $tela.Width, $tela.Height) } { [Mouse]::Conta('Janela Cheia') }
Conferir 'a barra some com uma janela em tela cheia' { -not [Mouse]::BarraVisivel() } { [Mouse]::Conta('Janela Cheia') }
$cheia | Stop-Process -Force
Conferir 'a barra volta quando a janela fecha' { [Mouse]::BarraVisivel() }

# Num jogo, a tecla Windows abre o nosso Iniciar, e a barra vem junto. Quem desliga isso tem o do Windows, também com a barra.
$config = "$env:KJH_HOME\config.toml"
Start-Process $Programa '--quit' -Wait
$texto = (Get-Content $config -Raw) -replace '(?m)^exes = \[\]', "exes = [`"powershell.exe`"]"
if ($texto -notmatch 'exes = \["powershell') { $texto += "`n[games]`nexes = [`"powershell.exe`"]`n" }
[IO.File]::WriteAllText($config, $texto)
$p = Start-Process $Programa -PassThru
Conferir 'a barra abre de novo' { [Mouse]::BarraVisivel() }
Start-Sleep 5
# Sem um mouse ligado, o Windows esconde o ponteiro sempre, e só dá para ver de quem é a janela embaixo dele.
[Mouse]::Ir([int]($tela.Width / 2), 40)
Start-Sleep 1
$ve = [Mouse]::Ponteiro() -eq 1
Write-Host "O Windows desta máquina mostra o ponteiro: $ve"
function Nosso { [Mouse]::Em([int]($tela.Width / 2), 40) -eq 'KjhClean' }
$cheia = Start-Process powershell -PassThru -NoNewWindow -ArgumentList '-NoProfile', '-Command', "`"Add-Type -AssemblyName System.Windows.Forms; `$f = New-Object Windows.Forms.Form; `$f.Text = 'Jogo de Teste'; `$f.FormBorderStyle = 'None'; `$f.StartPosition = 'Manual'; `$f.Bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds; `$f.BackColor = 'Black'; `$f.Add_Shown({ [Windows.Forms.Cursor]::Hide(); `$f.Activate() }); [Windows.Forms.Application]::Run(`$f)`""
Conferir 'a barra some no jogo' { [Mouse]::Cheia('Jogo de Teste', $tela.Width, $tela.Height) -and -not [Mouse]::BarraVisivel() } { [Mouse]::Conta('Jogo de Teste') }
Start-Sleep 3
$antes = (Partes).Count
[Mouse]::Ir([int]($tela.Width / 2), 40)
Conferir 'o jogo esconde o mouse' { [Mouse]::Ponteiro() -eq 0 -and -not (Nosso) } { "$([Mouse]::Ponteiro()), $(Nosso)" }
[Mouse]::Tecla(0x5B)
Conferir 'a tecla Windows abre o nosso Iniciar por cima do jogo' { [Mouse]::BarraVisivel() -and (Partes).Count -gt $antes -and [Mouse]::NaFrente() -ne 'Windows.UI.Core.CoreWindow' } { "$([Mouse]::Conta('Jogo de Teste')); $((Partes).Nome -join '; ')" }
Conferir 'e o mouse aparece sem clicar em nada' { (Nosso) -and (-not $ve -or [Mouse]::Ponteiro() -eq 1) } { "$([Mouse]::Ponteiro()), $(Nosso)" }
Start-Sleep 3
Conferir 'e ele fica aberto' { [Mouse]::BarraVisivel() -and (Partes).Count -gt $antes } { [Mouse]::Conta('Jogo de Teste') }
[Mouse]::Tecla(0x5B)
Conferir 'apertar de novo volta ao jogo' { -not [Mouse]::BarraVisivel() } { [Mouse]::Conta('Jogo de Teste') }
Conferir 'e o jogo esconde o mouse de novo' { [Mouse]::Ponteiro() -eq 0 -and -not (Nosso) } { "$([Mouse]::Ponteiro()), $(Nosso)" }
[Mouse]::Tecla(0x5B)
Conferir 'o Iniciar abre outra vez' { [Mouse]::BarraVisivel() }
Start-Sleep 1
[Mouse]::Apertar($true); [Mouse]::Apertar($false)
Conferir 'um clique fora do Iniciar volta ao jogo' { -not [Mouse]::BarraVisivel() } { [Mouse]::Conta('Jogo de Teste') }
$cheia | Stop-Process -Force
Start-Process $Programa '--quit' -Wait
$texto = Get-Content $config -Raw
$texto = if ($texto -match '(?m)^\[games\]') { ($texto -replace '(?m)^win_key = \w+\r?\n(?=exes)', '') -replace '(?m)^exes = \["powershell', "win_key = false`nexes = [`"powershell" } else { throw 'FALHOU: sem a parte dos jogos na configuração' }
[IO.File]::WriteAllText($config, $texto)
$p = Start-Process $Programa -PassThru
Conferir 'a barra abre outra vez' { [Mouse]::BarraVisivel() }
Start-Sleep 5
$cheia = Start-Process powershell -PassThru -NoNewWindow -ArgumentList '-NoProfile', '-Command', "`"Add-Type -AssemblyName System.Windows.Forms; `$f = New-Object Windows.Forms.Form; `$f.Text = 'Jogo de Teste'; `$f.FormBorderStyle = 'None'; `$f.StartPosition = 'Manual'; `$f.Bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds; `$f.BackColor = 'Black'; `$f.Add_Shown({ `$f.Activate() }); [Windows.Forms.Application]::Run(`$f)`""
Conferir 'a barra some no jogo outra vez' { [Mouse]::Cheia('Jogo de Teste', $tela.Width, $tela.Height) -and -not [Mouse]::BarraVisivel() } { [Mouse]::Conta('Jogo de Teste') }
Start-Sleep 3
[Mouse]::Tecla(0x5B)
Conferir 'a tecla Windows mostra a barra por cima do jogo' { [Mouse]::BarraVisivel() } { [Mouse]::Conta('Jogo de Teste') }
Conferir 'e quem abriu foi o Iniciar do Windows, não o nosso' { [Mouse]::NaFrente() -eq 'Windows.UI.Core.CoreWindow' } { [Mouse]::Conta('Jogo de Teste') }
Start-Sleep 3
Conferir 'e ela fica enquanto o Iniciar está aberto' { [Mouse]::BarraVisivel() } { [Mouse]::Conta('Jogo de Teste') }
[Mouse]::Tecla(0x5B)
Conferir 'de volta ao jogo, a barra some' { -not [Mouse]::BarraVisivel() } { [Mouse]::Conta('Jogo de Teste') }
$cheia | Stop-Process -Force
Conferir 'sem o jogo, a barra volta' { [Mouse]::BarraVisivel() }

# Atalhos escolhidos: um do arquivo abre as configurações, e nelas se escolhe outro apertando as teclas.
Start-Process $Programa '--quit' -Wait
[IO.File]::WriteAllText($config, "[general]`nwelcomed = true`n[keys]`nsettings = `"Ctrl+Alt+P`"`n")
$p = Start-Process $Programa -PassThru
Conferir 'a barra abre para os atalhos' { [Mouse]::BarraVisivel() }
Start-Sleep 5
function CtrlAlt($v) { [Mouse]::Segurar(0xA2, $true); [Mouse]::Segurar(0xA4, $true); [Mouse]::Tecla($v); [Mouse]::Segurar(0xA4, $false); [Mouse]::Segurar(0xA2, $false) }
CtrlAlt 0x50
Conferir 'um atalho do arquivo abre as configurações' { Achar '^(Shortcuts|Atalhos)$' } { (Partes).Nome -join '; ' }
ClicarEm '^(Shortcuts|Atalhos)$'
Conferir 'a página de atalhos abre' { Achar '^(Main panel|Painel principal)' } { (Partes).Nome -join '; ' }
ClicarEm '^(Main panel|Painel principal)'
CtrlAlt 0x50
Start-Sleep 1
Conferir 'teclas já em uso não são aceitas' { (Achar '^(Main panel|Painel principal)') -and (Get-Content $config -Raw) -notmatch 'home = "Ctrl' }
CtrlAlt 0x48
Conferir 'as teclas apertadas ficam gravadas' { (Get-Content $config -Raw) -match 'home = "Ctrl\+Alt\+H"' } { Get-Content $config -Raw }
CtrlAlt 0x50
Conferir 'o mesmo atalho fecha as configurações' { -not (Achar '^(Main panel|Painel principal)') } { (Partes).Nome -join '; ' }
$antes = (Partes).Count
CtrlAlt 0x48
Conferir 'o atalho novo abre o painel principal' { (Partes).Count -gt $antes } { (Partes).Nome -join '; ' }
CtrlAlt 0x48

# Um clique na galeria muda a aparência, e outro a traz de volta.
CtrlAlt 0x50
Conferir 'as configurações abrem para os temas' { Achar '^(Appearance|Aparência)$' } { (Partes).Nome -join '; ' }
ClicarEm '^(Appearance|Aparência)$'
Conferir 'a galeria de temas abre' { Achar '^(Midnight|Meia-noite)$' } { (Partes).Nome -join '; ' }
ClicarEm '^(Midnight|Meia-noite)$'
Conferir 'o tema escolhido vale' { (Get-Content $config -Raw) -match 'accent = "#7aa2f7"' } { Get-Content $config -Raw }
# Desfazer e refazer, com os botões.
ClicarEm '^(Undo|Desfazer)\b'
Conferir 'desfazer tira o tema' { (Get-Content $config -Raw) -match 'accent = ""' } { Get-Content $config -Raw }
ClicarEm '^(Redo|Refazer)\b'
Conferir 'refazer põe o tema de volta' { (Get-Content $config -Raw) -match 'accent = "#7aa2f7"' } { Get-Content $config -Raw }
ClicarEm '^Original$'
Conferir 'e o original volta' { (Get-Content $config -Raw) -match 'accent = ""' } { Get-Content $config -Raw }
ClicarEm '^(Shape|Formato)$'
Conferir 'a aba do formato abre' { Achar '^(Bar style|Estilo da barra)\b' } { (Partes).Nome -join '; ' }
# O estilo da barra é escolhido em um menu, e o Desfazer volta ao de fábrica.
Conferir 'de fábrica a barra é em ilhas' { (Get-Content $config -Raw) -match '(?m)^style = "islands"' } { Get-Content $config -Raw }
ClicarEm '^(Bar style|Estilo da barra)\b'
Conferir 'o menu dos estilos abre' { Achar '^(Line|Linha)$' } { (Partes).Nome -join '; ' }
ClicarEm '^(Line|Linha)$'
Conferir 'o estilo escolhido vale' { (Get-Content $config -Raw) -match '(?m)^style = "line"' } { Get-Content $config -Raw }
ClicarEm '^(Undo|Desfazer)\b'
Conferir 'e volta para as ilhas' { (Get-Content $config -Raw) -match '(?m)^style = "islands"' } { Get-Content $config -Raw }
CtrlAlt 0x50

# O editor de ilhas: arrastar para a barra, desistir com Esc e desfazer.
CtrlAlt 0x50
Conferir 'as configurações abrem para as ilhas' { Achar '^(Islands|Ilhas)$' } { (Partes).Nome -join '; ' }
ClicarEm '^(Islands|Ilhas)$'
Conferir 'o editor de ilhas abre' { (Achar '^(World clock|Relógio mundial),') -and (Achar '^(Pill|Pílula),') } { (Partes).Nome -join '; ' }
$ordem = Ordem
function LevarAtePilula {
    $r = (Achar '^(World clock|Relógio mundial),').R; $p = (Achar '^(Pill|Pílula),').R; $y = [int]($p.Y + $p.Height / 2)
    [Mouse]::Ir([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); Start-Sleep -Milliseconds 300
    [Mouse]::Apertar($true); [Mouse]::Ir([int]($p.X + 40), $y); Start-Sleep -Milliseconds 200; [Mouse]::Ir([int]($p.X + 6), $y); Start-Sleep -Milliseconds 300
}
LevarAtePilula
[Mouse]::TeclaNaBarra(0x1B); Start-Sleep -Milliseconds 300; [Mouse]::Apertar($false); Start-Sleep 1
Conferir 'Esc desiste do arraste e não fecha nada' { (Ordem) -eq $ordem -and (Achar '^(Pill|Pílula),') } { "$ordem para $(Ordem)" }
LevarAtePilula
[Mouse]::Apertar($false)
Conferir 'uma ilha solta antes da pílula fica ali' { (Ordem) -match 'clocks,pill' } { "$ordem para $(Ordem)" }
ClicarEm '^(Undo|Desfazer)\b'
Conferir 'desfazer volta à ordem anterior' { (Ordem) -eq $ordem } { "$ordem para $(Ordem)" }
CtrlAlt 0x50

# Tela cheia a partir de um navegador maximizado, como um vídeo.
$edge = @("${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe", "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
$html = "$env:RUNNER_TEMP\cheia.html"
Set-Content $html "<title>Tela Cheia</title><body style='background:black'></body>"
$navegador = Start-Process $edge -PassThru -ArgumentList "--user-data-dir=$env:RUNNER_TEMP\edge-mouse", '--no-first-run', '--no-default-browser-check', '--start-maximized', "--app=file:///$($html -replace '\\', '/')"
Conferir 'o navegador abre maximizado' { [Mouse]::Maximizada('Tela Cheia') }
Start-Sleep 3
Conferir 'a barra continua com uma janela maximizada' { [Mouse]::BarraVisivel() }
# Um clique na página garante que o F11 chegue ao navegador. No GitHub ele às vezes ignora a primeira vez.
foreach ($vez in 1..3) {
    [Mouse]::Frente('Tela Cheia'); [Mouse]::Ir([int]($tela.Width / 2), [int]($tela.Height / 2)); [Mouse]::Apertar($true); [Mouse]::Apertar($false); Start-Sleep 1
    [Mouse]::Tecla(0x7A); Start-Sleep 3
    if ([Mouse]::Cheia('Tela Cheia', $tela.Width, $tela.Height)) { break }
}
Conferir 'o navegador entra em tela cheia' { [Mouse]::Cheia('Tela Cheia', $tela.Width, $tela.Height) } { [Mouse]::Conta('Tela Cheia') }
Conferir 'a barra some em tela cheia' { -not [Mouse]::BarraVisivel() } { [Mouse]::Conta('Tela Cheia') }
Write-Host "em tela cheia, o Windows diz maximizada: $([Mouse]::Maximizada('Tela Cheia'))"
[Mouse]::Tecla(0x7A)
Conferir 'a barra volta depois da tela cheia' { [Mouse]::BarraVisivel() }
$navegador | Stop-Process -Force -ErrorAction SilentlyContinue

Start-Process $Programa '--quit' -Wait

# Em pé, na esquerda: reserva o lado da tela, as ilhas ficam uma embaixo da outra e continuam podendo ser arrastadas.
[IO.File]::WriteAllText("$env:KJH_HOME\config.toml", "[general]`nwelcomed = true`n[bar]`nedge = `"left`"`norder = [`"memory`", `"status`", `"pill`", `"apps`"]`n")
$p = Start-Process $Programa -PassThru
Start-Sleep 8
Conferir 'a barra abre na esquerda' { [Mouse]::BarraVisivel() -and (Partes).Count -gt 3 }
Conferir 'as janelas maximizadas deixam a esquerda livre' { $a = [Area]::Livre(); $a.l -gt 50 -and $a.l -lt 160 -and $a.b -eq $tela.Height } { $a = [Area]::Livre(); "$($a.l),$($a.t),$($a.r),$($a.b)" }
$memoria = (Partes | Where-Object Nome -like 'Mem*' | Select-Object -First 1).R
Conferir 'as ilhas ficam em pé' { $memoria.X -lt 30 -and $memoria.Width -lt 120 -and $memoria.Height -gt $memoria.Width } { "$memoria" }
$x = [int]($memoria.X + $memoria.Width / 2)
[Mouse]::Ir($x, [int]($memoria.Y + $memoria.Height / 2)); Start-Sleep -Milliseconds 300
[Mouse]::Apertar($true); [Mouse]::Ir($x, $tela.Height - 30); Start-Sleep -Milliseconds 400; [Mouse]::Apertar($false)
Conferir 'uma ilha em pé vai para o fim da barra' { (Ordem) -eq 'status,pill,apps,memory' } { Ordem }
Start-Process $Programa '--quit' -Wait
}

# Segunda parte: a luz e os estilos, medidos pelas cores na tela.
if ($Parte -ne 'uso') {
# A luz que segue o mouse: quanto ela custa, parada e em movimento, e se aparece e some.
Add-Type 'using System; using System.Runtime.InteropServices; public static class Efeitos { [DllImport("user32.dll")] static extern bool SystemParametersInfoW(uint a, uint n, IntPtr v, uint f); public static void Ligar() { SystemParametersInfoW(0x1043, 0, (IntPtr)1, 0); } }'
[Efeitos]::Ligar()
Add-Type -AssemblyName System.Drawing
function Gasto { foreach ($n in 'kjh-clean', 'dwm') { (Get-Process $n -ErrorAction SilentlyContinue | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum } }
# Em porcentagem de um núcleo.
function Medir([scriptblock]$fazer) {
    $a = @(Gasto); $t = [Diagnostics.Stopwatch]::StartNew(); & $fazer; $ms = $t.ElapsedMilliseconds; $b = @(Gasto)
    0, 1 | ForEach-Object { [math]::Round(($b[$_] - $a[$_]) / $ms * 100, 1) }
}
function Brilho($r) {
    $b = New-Object Drawing.Bitmap ([int]$r.Width), ([int]$r.Height); $g = [Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen([int]$r.X, [int]$r.Y, 0, 0, $b.Size); $soma = 0; $n = 0
    for ($x = 2; $x -lt $b.Width; $x += 3) { for ($y = 2; $y -lt $b.Height; $y += 3) { $c = $b.GetPixel($x, $y); $soma += ($c.R + $c.G + $c.B) / 3; $n++ } }
    $g.Dispose(); $b.Dispose(); [math]::Round($soma / $n, 1)
}
$luz = @{}
foreach ($ligada in 'false', 'true') {
    [IO.File]::WriteAllText("$env:KJH_HOME\config.toml", "[general]`nwelcomed = true`n[look]`ntheme = `"dark`"`nshine = $ligada`n[bar]`norder = [`"memory`", `"status`", `"pill`", `"apps`"]`n")
    [Mouse]::Ir(300, 200)
    $p = Start-Process $Programa -PassThru
    Start-Sleep 8
    Conferir "a barra abre com a luz em $ligada" { Achar '^Mem' }
    $m = (Achar '^Mem').R; $fim = (Partes | Select-Object -Last 1).R; $y = [int]($m.Y + $m.Height / 2)
    $parada = Medir { Start-Sleep 5 }
    $andando = Medir {
        $ate = (Get-Date).AddSeconds(6)
        while ((Get-Date) -lt $ate) { [Mouse]::Ir([int]$fim.X, $y); [Mouse]::Ir([int]$m.X + 10, $y) }
    }
    $mb = [math]::Round((Get-Process kjh-clean | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB, 1)
    [Mouse]::Ir([int]($m.X + $m.Width / 2), $y); Start-Sleep 1; $em = Brilho $m
    [Mouse]::Ir([int]($fim.X + $fim.Width / 2), $y); Start-Sleep 1; $fora = Brilho $m
    $luz[$ligada] = @{ Parada = $parada; Andando = $andando; MB = $mb; Em = $em; Fora = $fora }
    Start-Process $Programa '--quit' -Wait
}
$conta = foreach ($l in 'false', 'true') { $v = $luz[$l]; "$(if ($l -eq 'true') { 'ligada' } else { 'desligada' }) parada $($v.Parada -join '+')%, andando $($v.Andando -join '+')%, $($v.MB) MB, brilho $($v.Em) e $($v.Fora)" }
Write-Host "::notice::Luz: $($conta -join '; ') (KJH Clean+Windows, de um núcleo, sem placa de vídeo)"
Conferir 'a luz aparece sob o mouse' { $luz['true'].Em -gt $luz['false'].Em + 2 } { $conta -join '; ' }
Conferir 'a luz some quando o mouse vai para outra ilha' { [math]::Abs($luz['true'].Fora - $luz['false'].Fora) -lt 3 } { $conta -join '; ' }
Conferir 'a luz quase não custa no programa' { $luz['true'].MB -lt $luz['false'].MB + 8 -and $luz['true'].Andando[0] -lt $luz['false'].Andando[0] + 8 -and $luz['true'].Parada[0] -lt $luz['false'].Parada[0] + 3 } { $conta -join '; ' }

# Os estilos da barra, sobre um fundo branco: onde há vidro fica escuro, onde não há continua claro.
$codigo = "Add-Type -AssemblyName System.Windows.Forms; `$f = New-Object Windows.Forms.Form -Property @{ Text = 'Fundo Branco'; FormBorderStyle = 'None'; BackColor = 'White'; StartPosition = 'Manual'; ShowInTaskbar = `$false; TopMost = `$true; ShowIcon = `$false }; `$f.SetBounds(0, $($tela.Height - 300), $($tela.Width), 300); [Windows.Forms.Application]::Run(`$f)"
$fundo = Start-Process powershell -ArgumentList '-NoProfile', '-Command', "`"$codigo`"" -NoNewWindow -PassThru
$janela = @($janela) + $fundo
$meio = [int]($tela.Width / 2)
# Aqui as falhas são juntadas, para saber de todas de uma vez.
$falhas = @()
function Ver($nome, [scriptblock]$certo, $detalhe) { try { Conferir $nome $certo $detalhe } catch { $script:falhas += "$($_.Exception.Message)"; Write-Host $_.Exception.Message } }
function Quadro($x, $y, $l, $a) { [pscustomobject]@{ X = $x; Y = $y; Width = $l; Height = $a } }
function Abrir($linhas, $visual = "theme = `"dark`"") {
    [IO.File]::WriteAllText("$env:KJH_HOME\config.toml", "[general]`nwelcomed = true`n[look]`n$visual`n[bar]`norder = [`"memory`", `"status`", `"pill`", `"apps`"]`n$linhas")
    [Mouse]::Ir(300, 200)
    Start-Process $Programa | Out-Null
    Start-Sleep 7
    # Quando a barra reserva o lugar dela, o Windows tira as outras janelas de lá.
    Write-Host "fundo em $([Mouse]::Lugar('Fundo Branco') -join ',')"
    [Mouse]::Por('Fundo Branco', 0, $tela.Height - 300, $tela.Width, 300); Start-Sleep 1
    Write-Host "agora em $([Mouse]::Lugar('Fundo Branco') -join ',')"
}
# O PowerShell que abre essa janela às vezes demora muito mais que o normal para começar.
$ate = (Get-Date).AddSeconds(60)
while ((Get-Date) -lt $ate -and [Mouse]::Lugar('Fundo Branco')[2] -le 0 -and -not $fundo.HasExited) { Start-Sleep -Milliseconds 250 }
Conferir 'o fundo branco aparece' { (Brilho (Quadro ($meio - 50) ($tela.Height - 95) 100 30)) -gt 240 } { "brilho $(Brilho (Quadro ($meio - 50) ($tela.Height - 95) 100 30)), lugar $([Mouse]::Lugar('Fundo Branco') -join ','), em cima $([Mouse]::Em($meio, $tela.Height - 80))" }
# Sem nada para juntar ao painel rápido, a pílula abre um painel só dela.
$sozinho = "stash = false`ntodo = false`nnotifications = false`ncalendar = false`n"
$pesos = @()
foreach ($e in @{ Nome = 'islands'; Vao = $false; Ilha = $true }, @{ Nome = 'strip'; Vao = $true; Ilha = $true }, @{ Nome = 'bare'; Vao = $false; Ilha = $false }, @{ Nome = 'classic'; Vao = $true; Ilha = $true }, @{ Nome = 'line'; Vao = $true; Ilha = $true }) {
    Abrir "style = `"$($e.Nome)`"`n[home]`n$sozinho"
    Ver "a barra abre no estilo $($e.Nome)" { Achar '^Mem' }
    $m = (Achar '^Mem').R; $y = [int]($m.Y + $m.Height / 2)
    $vao = Quadro ([int]$m.Right + 6) ($y - 5) 5 11; $ilha = Quadro ([int]$m.X + 3) ($y - 3) 5 7; $ponta = Quadro 0 ($y - 5) 3 11
    Ver "$($e.Nome): o vidro entre as ilhas" { ((Brilho $vao) -lt 180) -eq $e.Vao } { "brilho $(Brilho $vao)" }
    Ver "$($e.Nome): o vidro da ilha" { ((Brilho $ilha) -lt 180) -eq $e.Ilha } { "brilho $(Brilho $ilha)" }
    Ver "$($e.Nome): o vidro na ponta da tela" { ((Brilho $ponta) -lt 180) -eq ($e.Nome -in 'classic', 'line') } { "brilho $(Brilho $ponta)" }
    $livre = if ($e.Nome -eq 'classic') { 50 } else { 58 }
    Ver "$($e.Nome): as janelas maximizadas param na barra" { $tela.Height - [Area]::Livre().b -eq $livre } { "$($tela.Height - [Area]::Livre().b) em vez de $livre" }
    $pesos += "$($e.Nome) $([math]::Round((Get-Process kjh-clean | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB, 1)) MB"
    # A linha só tem um sombreado entre as ilhas: ali o clique é da janela de trás.
    if ($e.Vao -and $e.Nome -ne 'line') {
        $n = @(Partes).Count
        [Mouse]::Ir([int]$m.Right + 5, $y); [Mouse]::Direito()
        Ver "$($e.Nome): o clique direito entre as ilhas abre o menu" { Achar '^(Settings|Configurações)$' } { (Partes).Nome -join '; ' }
        [Mouse]::Apertar($true); [Mouse]::Apertar($false)
        Ver "$($e.Nome): outro clique fecha o menu" { -not (Achar '^(Settings|Configurações)$') } { (Partes).Nome -join '; ' }
    }
    # O painel que sai da pílula tem vidro em qualquer estilo, e a pílula volta a ser como era.
    $p = Pilula; $topo = Quadro ([int]($p.X + $p.Width / 2) - 150) ([int]$p.Y - 60) 30 12
    [Mouse]::Ir([int]($p.X + 14), $y); [Mouse]::Apertar($true); [Mouse]::Apertar($false)
    Ver "$($e.Nome): o painel abre com vidro" { (Brilho $topo) -lt 180 } { "brilho $(Brilho $topo)" }
    [Mouse]::Ir(300, 200); [Mouse]::TeclaNaBarra(0x1B)
    Ver "$($e.Nome): a barra volta a ser como era" { (Brilho $topo) -gt 180 -and ((Brilho $ilha) -lt 180) -eq $e.Ilha } { "brilho $(Brilho $topo) e $(Brilho $ilha)" }
    Start-Process $Programa '--quit' -Wait
}
Write-Host "::notice::Estilos: $($pesos -join ', ')"

# O vidro cristal deixa ver o branco de trás, o fosco liso não, e o painel tem vidro inteiro em todos.
# O líquido é aberto no meio, e na beirada mostra o papel de parede, que aqui é um azul escuro.
$papel = "$env:RUNNER_TEMP\papel.png"; $b = New-Object Drawing.Bitmap $tela.Width, $tela.Height; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::FromArgb(20, 50, 90)); $g.Dispose(); $b.Save($papel); $b.Dispose()
Add-Type 'using System; using System.Runtime.InteropServices; public static class Papel { [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint n, string v, uint f); }'
Conferir 'o papel de parede azul' { [Papel]::SystemParametersInfoW(20, 0, $papel, 3) }
foreach ($v in @{ Nome = 'flat'; Escuro = $true }, @{ Nome = 'clear'; Escuro = $false }, @{ Nome = 'liquid'; Escuro = $false }) {
    Abrir "[home]`n$sozinho" "theme = `"dark`"`nglass = `"$($v.Nome)`""
    Ver "a barra abre com o vidro $($v.Nome)" { Achar '^Mem' }
    $m = (Achar '^Mem').R; $y = [int]($m.Y + $m.Height / 2); $ilha = Quadro ([int]$m.X + 3) ($y - 3) 5 7
    if ($v.Nome -eq 'liquid') {
        Ver 'liquid: a beirada mostra o papel de parede' { (Brilho $ilha) -lt 120 } { "brilho $(Brilho $ilha)" }
        $ilha = Quadro ([int]$m.X + 16) ($y - 5) ([int]$m.Width - 32) 11
    }
    Ver "$($v.Nome): o vidro da ilha" { ((Brilho $ilha) -lt 160) -eq $v.Escuro } { "brilho $(Brilho $ilha)" }
    $p = Pilula; $topo = Quadro ([int]($p.X + $p.Width / 2) - 150) ([int]$p.Y - 60) 30 12
    [Mouse]::Ir([int]($p.X + 14), $y); [Mouse]::Apertar($true); [Mouse]::Apertar($false)
    Ver "$($v.Nome): o painel abre com vidro inteiro" { (Brilho $topo) -lt 160 } { "brilho $(Brilho $topo)" }
    [Mouse]::Ir(300, 200); [Mouse]::TeclaNaBarra(0x1B)
    Ver "$($v.Nome): a barra volta a ser como era" { (Brilho $topo) -gt 180 -and ((Brilho $ilha) -lt 160) -eq $v.Escuro } { "brilho $(Brilho $topo) e $(Brilho $ilha)" }
    Start-Process $Programa '--quit' -Wait
}
# São dois menus: a hora abre as notificações, as tarefas e o calendário, e a rede abre só o painel rápido.
foreach ($menu in @{ Nome = 'hora'; Botao = '^(Home|Painel principal), '; Tarefas = $true }, @{ Nome = 'rede'; Botao = '^(Quick settings|Configurações rápidas), '; Tarefas = $false }) {
    Abrir ''
    ClicarEm $menu.Botao
    Ver "menu $($menu.Nome): as tarefas" { [bool](Achar '^(To do|Tarefas)') -eq $menu.Tarefas } { (Partes).Nome -join '; ' }
    Ver "menu $($menu.Nome): o Bluetooth" { [bool](Achar '^Bluetooth: ') -ne $menu.Tarefas } { (Partes).Nome -join '; ' }
    [Mouse]::TeclaNaBarra(0x1B); Start-Process $Programa '--quit' -Wait
}
# Juntar: uma ilha solta em cima do meio da outra fica no mesmo vidro, e puxada para o lado volta a ficar sozinha.
Abrir "style = `"islands`"`n"
$m = (Achar '^Mem').R; $p = Pilula; $y = [int]($m.Y + $m.Height / 2); $status = [int](($m.Right + $p.X) / 2)
function Vao { $r = (Achar '^Mem').R; Brilho (Quadro ([int]$r.Right + 5) ($y - 5) 3 11) }
Ver 'juntar: as ilhas começam separadas' { (Vao) -gt 180 } { "brilho $(Vao)" }
[Mouse]::Ir([int]($m.X + $m.Width / 2), $y); Start-Sleep -Milliseconds 300
[Mouse]::Apertar($true); [Mouse]::Ir($status, $y); Start-Sleep -Milliseconds 700; [Mouse]::Apertar($false); [Mouse]::Ir(300, 200); Start-Sleep 1
Ver 'juntar: soltar em cima da outra junta as duas' { (Vao) -lt 180 } { "brilho $(Vao), $(Ordem)" }
$r = (Achar '^Mem').R
[Mouse]::Ir([int]($r.X + $r.Width / 2), $y); Start-Sleep -Milliseconds 300
[Mouse]::Apertar($true); [Mouse]::Ir([int]($r.X - 40), $y); Start-Sleep -Milliseconds 400; [Mouse]::Apertar($false); [Mouse]::Ir(300, 200); Start-Sleep 1
Ver 'juntar: puxar para o lado separa' { (Vao) -gt 180 } { "brilho $(Vao), $(Ordem)" }
$r = (Achar '^Mem').R; [Mouse]::Ir([int]($r.X + $r.Width / 2), $y); Start-Sleep -Milliseconds 300; [Mouse]::Direito(); Start-Sleep 1
ClicarEm '^(Join with|Juntar com) '; [Mouse]::Ir(300, 200)
Ver 'juntar: o menu também junta' { (Vao) -lt 180 } { "brilho $(Vao); $((Partes).Nome -join '; ')" }
Start-Process $Programa '--quit' -Wait

# O reflexo: logo abaixo dos ícones não há nada, e com ele há a imagem deles.
function Tinta {
    $r = (Achar '^(Start|Iniciar)$').R; $b = New-Object Drawing.Bitmap 220, 2; $g = [Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen([int]$r.X, [int]($r.Y + $r.Height / 2) + 12, 0, 0, $b.Size); $n = 0
    for ($x = 0; $x -lt 220; $x++) { for ($y = 0; $y -lt 2; $y++) { $c = $b.GetPixel($x, $y); if ([math]::Min($c.R, [math]::Min($c.G, $c.B)) -lt 235) { $n++ } } }
    $g.Dispose(); $b.Dispose(); $n
}
$tinta = @{}
foreach ($v in 'false', 'true') {
    Abrir "style = `"bare`"`nreflect = $v`n"
    Ver "reflexo em $($v): a barra abre" { Achar '^(Start|Iniciar)$' } { (Partes).Nome -join '; ' }
    $tinta[$v] = Tinta; Start-Process $Programa '--quit' -Wait
}
Ver 'o reflexo aparece embaixo dos ícones' { $tinta['true'] -gt $tinta['false'] + 15 } { "$($tinta['false']) para $($tinta['true'])" }

# Escondendo sozinha, o vidro de ponta a ponta vai e volta com as ilhas. Mais grossa, ela reserva mais espaço.
Abrir "style = `"classic`"`nhide = `"always`"`nthick = 60.0`n"
$ponta = Quadro 2 ($tela.Height - 30) 8 11
Ver 'a barra clássica se esconde inteira' { (Brilho $ponta) -gt 200 } { "brilho $(Brilho $ponta)" }
[Mouse]::Ir($meio, $tela.Height - 1)
Ver 'a barra clássica volta inteira' { (Brilho $ponta) -lt 180 } { "brilho $(Brilho $ponta)" }
Start-Process $Programa '--quit' -Wait
Abrir "style = `"classic`"`nthick = 60.0`n"
Ver 'a barra mais grossa reserva mais espaço' { $tela.Height - [Area]::Livre().b -eq 64 } { "$($tela.Height - [Area]::Livre().b)" }
Start-Process $Programa '--quit' -Wait
# A linha se enche com o foco, da esquerda para a direita, e some junto com a barra.
function Vermelho($x) {
    $b = New-Object Drawing.Bitmap 12, 6; $g = [Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen([int]$x, $tela.Height - 7, 0, 0, $b.Size); $mais = 0
    for ($i = 0; $i -lt 12; $i++) { for ($j = 0; $j -lt 6; $j++) { $c = $b.GetPixel($i, $j); $mais = [math]::Max($mais, $c.R - ($c.G + $c.B) / 2) } }
    $g.Dispose(); $b.Dispose(); $mais
}
Abrir "style = `"line`"`n[home]`nfocus_minutes = 1`n" "theme = `"dark`"`naccent = `"#ff2020`""
Ver 'a linha começa vazia' { (Vermelho 60) -lt 60 } { "vermelho $(Vermelho 60)" }
ClicarEm '^(Quick settings|Configurações rápidas), '
ClicarEm '^(Focus|Foco|Start focus|Iniciar foco)'
[Mouse]::Ir(300, 200); [Mouse]::TeclaNaBarra(0x1B); Start-Sleep 18
Ver 'a linha se enche com o foco' { (Vermelho 60) -gt 120 } { "vermelho $(Vermelho 60); $((Partes).Nome -join '; ')" }
Ver 'o resto da linha espera' { (Vermelho ($tela.Width - 60)) -lt 60 } { "vermelho $(Vermelho ($tela.Width - 60))" }
Start-Process $Programa '--quit' -Wait
Abrir "style = `"line`"`nhide = `"always`"`n"
$ponta = Quadro 2 ($tela.Height - 30) 8 11
Ver 'a linha se esconde com a barra' { (Brilho $ponta) -gt 200 } { "brilho $(Brilho $ponta)" }
[Mouse]::Ir($meio, $tela.Height - 1)
Ver 'a linha volta com a barra' { (Brilho $ponta) -lt 180 } { "brilho $(Brilho $ponta)" }
Start-Process $Programa '--quit' -Wait
# A cor do vidro, na barra de verdade: uma escura e uma clara.
foreach ($t in @{ Tema = 'dark'; Cor = '#000000'; De = 0; A = 12 }, @{ Tema = 'light'; Cor = '#ffd3e2'; De = 205; A = 235 }) {
    Abrir "" "theme = `"$($t.Tema)`"`nglass = `"solid`"`nshadow = `"off`"`ntint = 0.95`nground = `"$($t.Cor)`""
    $m = (Achar '^Mem').R; $cor = Quadro ([int]$m.X + 3) ([int]($m.Y + $m.Height / 2) - 3) 5 7
    Ver "a cor do vidro $($t.Cor) aparece na barra" { $b = Brilho $cor; $b -ge $t.De -and $b -le $t.A } { "brilho $(Brilho $cor)" }
    Start-Process $Programa '--quit' -Wait
}
# Uma notificação sobe perto do relógio, avisa quanto falta e some.
# O foco do teste anterior continuaria aqui: ele cala as notificações e, no fim, mostra um cartão dele.
Remove-Item "$env:KJH_HOME\timer.json" -ErrorAction SilentlyContinue
Abrir "`n[alerts]`nseconds = 20`n"
Add-Type -AssemblyName System.Drawing
$icone = New-Object Windows.Forms.NotifyIcon -Property @{ Icon = [Drawing.SystemIcons]::Information; Visible = $true; Text = 'Teste' }
Start-Sleep 2
$icone.ShowBalloonTip(5000, 'Maya', 'Vamos almoçar às 12:30?', 'Info')
Ver 'a notificação aparece' { Achar 'Maya' } { (Partes).Nome -join '; ' }
Ver 'ela fica acima da barra' { (Achar '^(Dismiss|Dispensar)').R.Bottom -lt $tela.Height - 60 } { "$((Achar '^(Dismiss|Dispensar)').R)" }
Ver 'o contador aparece ao lado' { Achar '^(Notifications|Notificações), [1-9]' } { (Partes).Nome -join '; ' }
ClicarEm '^(Dismiss|Dispensar)'
Ver 'o X tira a notificação' { -not (Achar 'Maya') } { (Partes).Nome -join '; ' }
$icone.Dispose()
Start-Process $Programa '--quit' -Wait
# O Iniciar abre logo acima do botão dele, não cobre a barra e começa só com os fixados.
$procurar = '^(Search apps, files|Pesquisar aplicativos)'
# O foco de antes já acabou: o aviso dele mudaria a barra bem na hora do clique.
Remove-Item "$env:KJH_HOME\timer.json" -ErrorAction SilentlyContinue
Abrir ''
$botao = (Achar '^(Start|Iniciar)$').R
ClicarEm '^(Start|Iniciar)$'; Start-Sleep 1
Ver 'o Iniciar abre' { Achar $procurar } { (Partes).Nome -join '; ' }
$campo = (Achar $procurar).R
if ($campo) {
    # O menu aberto tem o mesmo nome do botão, que é o menor.
    $agora = (Partes | Where-Object Nome -match '^(Start|Iniciar)$' | Sort-Object { $_.R.Width } | Select-Object -First 1).R; $x = $botao.X + $botao.Width / 2
    Ver 'o Iniciar fica sobre o botão dele' { $campo.X - 30 -le $x -and $x -le $campo.Right + 30 } { "campo $campo, saiu de $botao" }
    Ver 'a barra não sai do lugar' { [math]::Abs($agora.X - $botao.X) -lt 6 } { "$botao para $agora" }
}
Ver 'os fixados do Iniciar do Windows foram lidos' { (Get-Content "$env:KJH_HOME\start-layout.json" -Raw -ErrorAction SilentlyContinue) -match 'pinnedList' }
$poucos = (Partes).Count; ClicarEm '^(All apps|Todos os aplicativos)$'; Start-Sleep 1
Ver 'um clique mostra todos os aplicativos' { (Partes).Count -gt $poucos + 3 } { "$poucos para $((Partes).Count)" }
Start-Process $Programa '--quit' -Wait
# Um fixado solto no meio de outro vira uma pasta com ele, e solto ao lado troca de lugar.
Abrir "start_pins = ['C:\Windows\notepad.exe', 'C:\Windows\regedit.exe', 'C:\Windows\hh.exe']`n"
$bloco = '^(Notepad|Bloco de [Nn]otas)$'; $registro = '^(regedit|Registry Editor|Editor do Registro)$'
function Fixados { ([regex]::Match((Get-Content "$env:KJH_HOME\config.toml" -Raw), '(?s)\nstart_pins = \[(.*?)\]').Groups[1].Value -replace '\s+', ' ').Trim() }
function LevarFixado($nome, $ate, $parte) {
    $a = (Achar $nome).R; $b = (Achar $ate).R
    [Mouse]::Ir([int]($a.X + $a.Width / 2), [int]($a.Y + $a.Height / 2)); Start-Sleep -Milliseconds 300; [Mouse]::Apertar($true)
    [Mouse]::Ir([int]($b.X + $b.Width * $parte), [int]($b.Y + $b.Height / 2)); Start-Sleep -Milliseconds 400; [Mouse]::Apertar($false); Start-Sleep 1
}
ClicarEm '^(Start|Iniciar)$'; Start-Sleep 1
Ver 'pastas: os fixados aparecem no Iniciar' { (Achar $bloco) -and (Achar $registro) } { (Partes).Nome -join '; ' }
if ((Achar $bloco) -and (Achar $registro)) {
    $antes = Fixados
    LevarFixado $bloco $registro 0.95
    Ver 'pastas: soltar ao lado muda a ordem' { (Fixados) -ne $antes -and (Get-Content "$env:KJH_HOME\config.toml" -Raw) -notmatch 'start-folder:1' } { "$antes para $(Fixados)" }
    LevarFixado $bloco $registro 0.5
    Ver 'pastas: soltar no meio cria a pasta' { (Get-Content "$env:KJH_HOME\config.toml" -Raw) -match 'start-folder:1' } { (Partes).Nome -join '; ' }
    ClicarEm '^(Folder|Pasta)$'
    Ver 'pastas: um clique abre a pasta' { (Achar '^(Back|Voltar)$') -and (Achar $bloco) } { (Partes).Nome -join '; ' }
    [Mouse]::TeclaNaBarra(0x1B); Start-Sleep 1
    Ver 'pastas: Esc volta para os fixados' { (Achar '^(Folder|Pasta)$') -and -not (Achar '^(Back|Voltar)$') } { (Partes).Nome -join '; ' }
}
Start-Process $Programa '--quit' -Wait
# Em blocos: o Iniciar mostra o mês e as tarefas, uma tarefa é escrita ali mesmo, e digitar depois volta a pesquisar.
Abrir "[hub]`non = true`n"
ClicarEm '^(Start|Iniciar)$'; Start-Sleep 1
Ver 'blocos: fixados, mês e tarefas no Iniciar' { (Achar '^(Later|Próximo)$') -and (Achar '^(Add a to-do|Adicionar uma tarefa)$') } { (Partes).Nome -join '; ' }
ClicarEm '^(Add a to-do|Adicionar uma tarefa)$'
'regar'.ToCharArray() | ForEach-Object { [Mouse]::LetraNaBarra($_) }; Start-Sleep -Milliseconds 300; [Mouse]::TeclaNaBarra(0x0D); Start-Sleep 1
Ver 'blocos: a tarefa escrita aparece na lista' { Achar '^regar$' } { (Partes).Nome -join '; ' }
Start-Process $Programa '--quit' -Wait
Abrir "[hub]`non = true`ntiles = [{ block = 'mixer', w = 2, h = 2 }, { block = 'notes', w = 2, h = 2 }, { block = 'places', w = 2, h = 1 }]`n"
ClicarEm '^(Start|Iniciar)$'; Start-Sleep 1
Ver 'blocos: volume, notificações e pastas do Windows' { (Achar '^Volume$') -and (Achar '^(Documents|Documentos)$') -and (Achar '^Downloads$') } { (Partes).Nome -join '; ' }
Start-Process $Programa '--quit' -Wait
# Arrumar: um bloco é arrastado para o lugar de outro, puxado pelo canto, tirado, e tudo volta com desfazer.
Abrir "[hub]`non = true`ntiles = [{ block = 'todo', w = 2, h = 2 }, { block = 'calendar', w = 2, h = 2 }]`n"
function Blocos { [regex]::Matches(((Get-Content "$env:KJH_HOME\config.toml" -Raw) -replace '\s+', ' '), 'block = "(\w+)" w = (\d) h = (\d)') | ForEach-Object { "$($_.Groups[1].Value)$($_.Groups[2].Value)x$($_.Groups[3].Value)" } | Join-String -Separator ' ' }
function Levar($de, $ate) {
    [Mouse]::Ir($de[0], $de[1]); Start-Sleep -Milliseconds 300; [Mouse]::Apertar($true)
    [Mouse]::Ir($ate[0], $ate[1]); Start-Sleep -Milliseconds 400; [Mouse]::Apertar($false); Start-Sleep 1
}
ClicarEm '^(Start|Iniciar)$'; Start-Sleep 1
ClicarEm '^(Arrange the blocks|Arrumar os blocos)$'; Start-Sleep 1
$t = (Achar '^(To do|Tarefas)$').R; $k = (Achar '^(Calendar|Calendário)$').R
Ver 'arrumar: os blocos podem ser pegos' { $t.Width -gt 200 -and $k.Width -gt 200 } { (Partes).Nome -join '; ' }
if ($t.Width -gt 200 -and $k.Width -gt 200) {
    $meio = { param($r) @([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)) }
    Levar (& $meio $t) (& $meio $k)
    Ver 'arrumar: arrastar troca os blocos de lugar' { (Blocos) -eq 'calendar2x2 todo2x2' } { Blocos }
    $t = (Achar '^(To do|Tarefas)$').R
    Levar @([int]($t.Right - $t.Height * 0.07), [int]($t.Bottom - $t.Height * 0.07)) @([int]($t.X + $t.Width * 0.5), [int]($t.Bottom - $t.Height * 0.07))
    Ver 'arrumar: puxar o canto muda o tamanho' { (Blocos) -eq 'calendar2x2 todo1x2' } { Blocos }
    ClicarEm '^(Undo|Desfazer)$'; Start-Sleep 1
    Ver 'arrumar: desfazer volta um passo' { (Blocos) -eq 'calendar2x2 todo2x2' } { Blocos }
    ClicarEm '^(Remove|Remover), (Calendar|Calendário)$'; Start-Sleep 1
    Ver 'arrumar: o x tira o bloco' { (Blocos) -eq 'todo2x2' } { Blocos }
    ClicarEm '^Volume$'; Start-Sleep 1
    Ver 'arrumar: um botão adiciona o que falta' { (Blocos) -eq 'todo2x2 mixer2x2' } { Blocos }
    [Mouse]::TeclaNaBarra(0x1B); Start-Sleep 1
    Ver 'arrumar: Esc termina e o Iniciar continua aberto' { (Achar '^(Arrange the blocks|Arrumar os blocos)$') -and -not (Achar '^(Done|Pronto)$') } { (Partes).Nome -join '; ' }
}
Start-Process $Programa '--quit' -Wait
# Com os widgets livres, o da memória fica onde é solto, cresce pela lateral e volta para a barra.
Abrir "free = true`n"
$m = (Achar '^Mem').R; $de = @([int]($m.X + $m.Width / 2), [int]($m.Y + $m.Height / 2)); $alvo = @([int]($tela.Width * 0.3), [int]($tela.Height * 0.3))
function Meio { $r = (Achar '^Mem').R; @([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)) }
function LevarMemoria($para) {
    $c = Meio
    [Mouse]::Ir($c[0], $c[1]); Start-Sleep -Milliseconds 300; [Mouse]::Apertar($true)
    [Mouse]::Ir($para[0], $para[1]); Start-Sleep -Milliseconds 400; [Mouse]::Apertar($false); Start-Sleep 1
}
LevarMemoria $alvo
Ver 'um widget fica onde é solto' { $c = Meio; [math]::Abs($c[0] - $alvo[0]) -le 3 -and [math]::Abs($c[1] - $alvo[1]) -le 3 } { "$(Meio) em vez de $alvo" }
Ver 'a barra fica no lugar dela' { (Pilula).Y -gt $tela.Height - 80 -and (Lado) -ne 'top' } { "$(Pilula)" }
$antes = (Achar '^Mem').R
[Mouse]::Ir([int]$antes.Right - 2, $alvo[1]); Start-Sleep -Milliseconds 300
[Mouse]::Apertar($true); [Mouse]::Ir([int]$antes.Right + 58, $alvo[1]); Start-Sleep -Milliseconds 300; [Mouse]::Apertar($false); Start-Sleep 1
Ver 'puxar a lateral aumenta o widget todo' { $r = (Achar '^Mem').R; [math]::Abs($r.Width - $antes.Width - 120) -le 8 -and $r.Height -gt $antes.Height * 1.4 } { "$antes para $((Achar '^Mem').R)" }
$c = Meio; [Mouse]::Ir($c[0], $c[1]); [Mouse]::Direito()
Ver 'o menu do widget devolve ele para a barra' { Achar '^(Put back on the bar|Devolver para a barra)$' } { (Partes).Nome -join '; ' }
[Mouse]::TeclaNaBarra(0x1B); Start-Sleep 1
LevarMemoria @([int]($tela.Width * 0.2), ($tela.Height - 20))
Ver 'arrastar de volta prende o widget na barra' { $r = (Achar '^Mem').R; $r.Y -gt $tela.Height - 80 -and [math]::Abs($r.Width - $m.Width) -le 2 } { "$((Achar '^Mem').R)" }
Start-Process $Programa '--quit' -Wait
# Solta na própria barra: cada ilha fica onde é deixada, longe das outras, e o widget muda de tamanho.
Abrir "apart = true`n"
$fila = (Pilula); $chao = [int]($m.Y + $m.Height / 2)
LevarMemoria @([int]($tela.Width * 0.12), $chao)
Ver 'uma ilha fica no ponto da barra onde é solta' { $c = Meio; [math]::Abs($c[0] - $tela.Width * 0.12) -le 3 -and [math]::Abs($c[1] - $chao) -le 2 } { "$(Meio)" }
Ver 'as outras ficam onde estavam' { [math]::Abs((Pilula).X - $fila.X) -le 2 } { "$fila para $(Pilula)" }
$antes = (Achar '^Mem').R
[Mouse]::Ir([int]$antes.Right - 2, $chao); Start-Sleep -Milliseconds 300
[Mouse]::Apertar($true); [Mouse]::Ir([int]$antes.Right + 10, $chao); Start-Sleep -Milliseconds 300; [Mouse]::Apertar($false); Start-Sleep 1
Ver 'puxar a lateral aumenta o widget na barra' { $r = (Achar '^Mem').R; [math]::Abs($r.Width - $antes.Width - 24) -le 6 -and $r.Height -gt $antes.Height } { "$antes para $((Achar '^Mem').R)" }
$c = Meio; [Mouse]::Ir($c[0], $c[1]); [Mouse]::Direito()
Ver 'o menu devolve a ilha para a fila' { Achar '^(Put back in the row|Devolver para a fila)$' } { (Partes).Nome -join '; ' }
[Mouse]::TeclaNaBarra(0x1B); Start-Process $Programa '--quit' -Wait
# A dock no centro: o meio entre o Iniciar e o último aplicativo é o meio da tela, com tudo de um lado só.
Abrir "along = `"dock`"`n"
Ver 'a barra abre com a dock no centro' { Achar '^(Start|Iniciar)$' } { (Partes).Nome -join '; ' }
Ver 'as outras ilhas não empurram a dock' {
    $s = (Achar '^(Start|Iniciar)$').R; $y = $s.Y + $s.Height / 2
    $v = @(Partes | Where-Object { [math]::Abs($_.R.Width - $s.Width) -le 1 -and [math]::Abs($_.R.Y + $_.R.Height / 2 - $y) -le 1 -and $_.R.X -ge $s.X })
    [math]::Abs(($s.X + $v[-1].R.Right) / 2 - $tela.Width / 2) -le 2
} { (Partes | ForEach-Object { "$($_.Nome): $($_.R)" }) -join '; ' }
Start-Process $Programa '--quit' -Wait
if ($falhas) { throw "$($falhas -join ' | ')" }
}
$janela | Stop-Process -Force -ErrorAction SilentlyContinue
$global:LASTEXITCODE = 0
