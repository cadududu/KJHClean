param([string]$Programa)
$ErrorActionPreference = 'Continue'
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
New-Item -ItemType Directory $env:KJH_HOME -Force | Out-Null
(New-Object -ComObject Shell.Application).MinimizeAll()
function Foto($n) {
    $t = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object Drawing.Bitmap $t.Width, $t.Height; $g = [Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$PWD\fotos\$n.png"); $g.Dispose(); $b.Dispose()
}
Add-Type -AssemblyName System.Drawing
Add-Type 'using System; using System.Runtime.InteropServices; public static class A { [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint b, IntPtr c, uint d); }'

Add-Type 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint b, ref R c, uint d); [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; } public static string Area() { var r = new R(); SystemParametersInfo(0x30, 0, ref r, 0); return r.l + "," + r.t + "," + r.r + "," + r.b; } }'
function Lista($n) { Write-Host "== $n  area $([W]::Area())"; Partes | ForEach-Object { Write-Host "- $($_.Nome) $($_.R)" } }
function BotaoDireito($nome) { $r = (Achar $nome).R; [Mouse]::Ir([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); Start-Sleep -Milliseconds 300; [Mouse]::Direito(); Start-Sleep 1 }
function Levar($nome, $x, $y) { $r = (Achar $nome).R; [Mouse]::Ir([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); Start-Sleep -Milliseconds 300; [Mouse]::Apertar($true); [Mouse]::Ir($x, $y); Start-Sleep -Milliseconds 600; Foto "levando-$x-$y"; [Mouse]::Apertar($false); Start-Sleep 2 }
function Comecar($mais) {
    [IO.File]::WriteAllText("$env:KJH_HOME\config.toml", "[general]`nwelcomed = true`nlanguage = `"portuguese`"`n[bar]`norder = [`"memory`", `"cpu`", `"pill`", `"status`", `"apps`"]`npins = [`"Microsoft.Windows.Explorer`", `"MSEdge`", `"windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel`"]`n$mais")
    Start-Process $Programa; Start-Sleep 7
}
$pasta = "[[bar.folders]]`nid = `"folder:1`"`nname = `"Teste`"`napps = [`"Microsoft.Windows.Explorer`", `"MSEdge`"]`n"
Comecar "unfold = true`n$pasta"
Lista 'pasta fechada'; Foto 'pasta-1'
ClicarEm '^Teste'; Lista 'pasta aberta'; Foto 'pasta-2'
$fora = (Achar '^Configura').R; $r = (Achar 'Edge').R
Levar 'Edge' ([int]($fora.Right + 20)) ([int]($r.Y + $r.Height / 2)); Lista 'edge fora'; Foto 'pasta-3'
Start-Process $Programa '--quit' -Wait
Comecar "unfold = true`n$pasta"
ClicarEm '^Teste'; ClicarEm '^Teste'; Lista 'fechada de novo'; Foto 'pasta-4'
BotaoDireito '^Teste'; Foto 'pasta-menu'; ClicarEm '^Escolher os aplicativos'; Lista 'escolher'; Foto 'escolher-1'
ClicarEm '^Configura'; Foto 'escolher-2'; ClicarEm '^Pronto'; Lista 'escolhido'; Foto 'escolher-3'
Start-Process $Programa '--quit' -Wait
Comecar ''
BotaoDireito 'Edge'; Foto 'app-menu'; ClicarEm '^Criar uma pasta'; Foto 'nova-1'; ClicarEm '^Explor|^File Expl'; Foto 'nova-2'; ClicarEm '^Pronto'; Lista 'nova'; Foto 'nova-3'
Start-Process $Programa '--quit' -Wait
Comecar "free = true`n"
Lista 'fileira antes'
Levar '^Mem' 300 20; Lista 'memoria em cima'; Foto 'cima-1'
$h = (Partes | Where-Object Nome -match '\d+:\d\d' | Select-Object -First 1); Write-Host "relogio $($h.Nome)"
Levar ([regex]::Escape($h.Nome)) 700 15; Lista 'relogio em cima'; Foto 'cima-2'
$n = Start-Process notepad -PassThru -WindowStyle Maximized; Start-Sleep 3; Lista 'maximizada'; Foto 'cima-3'
$h = (Partes | Where-Object Nome -match '\d+:\d\d' | Select-Object -First 1); ClicarEm ([regex]::Escape($h.Nome)); Start-Sleep 1; Foto 'cima-painel'
[Mouse]::TeclaNaBarra(27); Start-Sleep 1
BotaoDireito ([regex]::Escape($h.Nome)); Foto 'cima-menu'; ClicarEm '^Devolver'; Start-Sleep 1; Lista 'volta'; Foto 'cima-4'
Levar '^Mem' 400 400; Lista 'solta no meio'; Foto 'cima-5'
Get-Content "$env:KJH_HOME\config.toml" -Raw | Write-Host
Start-Process $Programa '--quit' -Wait
$n | Stop-Process -Force -ErrorAction SilentlyContinue
