# Exercita o Alt+Tab com teclas de verdade e anota o que acontece. Sem -Exigir, não aprova nem reprova: serve de referência.
# -So escolhe as etapas pelo nome. -DeVerdade roda sem o modo de teste, com a barra no lugar da do Windows.
# Mexe no teclado, no mouse e na resolução. Rode somente nas máquinas descartáveis do GitHub.
param([Parameter(Mandatory)][string]$Programa, [Parameter(Mandatory)][string]$Pasta, [string]$So = '.', [switch]$Exigir, [switch]$DeVerdade)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'Este teste mexe na tela e no teclado. Rode somente no GitHub.' }
$env:KJH_TEST = if ($DeVerdade) { $null } else { '1' }
$script:diferentes = 0
$env:KJH_HOME = "$env:RUNNER_TEMP\kjh-alternador"
New-Item $env:KJH_HOME, $Pasta -ItemType Directory -Force | Out-Null
$Programa = (Resolve-Path $Programa).Path
$Pasta = (Resolve-Path $Pasta).Path
$saida = "$Pasta\alternador.txt"
$registro = "$env:RUNNER_TEMP\eventos.txt"
Set-Content "$env:KJH_HOME\config.toml" "[general]`nwelcomed = true`n[games]`nexes = [`"jogo.exe`"]`n"

$fonte = "$env:RUNNER_TEMP\janelas.cs"
Set-Content $fonte @'
using System; using System.Drawing; using System.IO; using System.Windows.Forms; using System.Runtime.InteropServices;
static class P {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr LoadKeyboardLayoutW(string n, uint f);
  [DllImport("user32.dll")] static extern IntPtr ActivateKeyboardLayout(IntPtr h, uint f);
  static string log;
  static void Diz(string s) { for (int i = 0; i < 20; i++) try { File.AppendAllText(log, DateTime.Now.Ticks / 10000 + "|" + s + "\r\n"); return; } catch (IOException) { System.Threading.Thread.Sleep(5); } }
  [STAThread] static void Main(string[] a) {
    log = a[0]; bool cheia = a[1] == "cheia"; Form primeira = null; int abertas = 0;
    ActivateKeyboardLayout(LoadKeyboardLayoutW("00010416", 1), 0);
    Color[] cores = { Color.Red, Color.Blue, Color.Lime, Color.Magenta, Color.Cyan, Color.Yellow };
    for (int i = 2; i < a.Length; i++) {
      var f = new Form { Text = a[i], BackColor = cores[(i - 2) % 6], StartPosition = FormStartPosition.Manual, Left = 20 + i * 12 % 200, Top = 20 + i * 9 % 150, Width = 360, Height = 240, KeyPreview = true };
      if (cheia) { f.FormBorderStyle = FormBorderStyle.None; f.Bounds = Screen.PrimaryScreen.Bounds; }
      string nome = a[i] + "#" + (i - 2);
      f.Activated += (s, e) => Diz("ativou|" + nome);
      f.KeyPress += (s, e) => Diz("digitou|" + e.KeyChar);
      f.FormClosed += (s, e) => { if (--abertas == 0) Application.ExitThread(); };
      abertas++; if (primeira == null) primeira = f; f.Show();
    }
    Application.Run();
  }
}
'@
$exe = "$env:RUNNER_TEMP\janelas.exe"
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe "/out:$exe" /r:System.Windows.Forms.dll /r:System.Drawing.dll $fonte
if ($LASTEXITCODE) { throw 'as janelas de teste não compilaram' }
Copy-Item $exe "$env:RUNNER_TEMP\jogo.exe"

Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class T {
  public delegate bool Cada(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Cada c, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool c);
  [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr z, int x, int y, int l, int a, uint f);
  [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern void keybd_event(byte v, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] static extern short GetAsyncKeyState(int v);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] static extern uint GetGuiResources(IntPtr p, uint f);
  [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
  [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr h, IntPtr d);
  [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr d, int x, int y);
  static T() { SetProcessDPIAware(); }
  public static string Nome(IntPtr h) { var s = new StringBuilder(200); GetWindowTextW(h, s, 200); var c = new StringBuilder(64); GetClassNameW(h, c, 64); return s.Length > 0 ? s.ToString() : "[" + c + "]"; }
  public static IntPtr[] Janelas(string comeco) {
    var v = new List<IntPtr>();
    EnumWindows((h, l) => { if (IsWindowVisible(h) && Nome(h).StartsWith(comeco, StringComparison.Ordinal)) v.Add(h); return true; }, IntPtr.Zero);
    return v.ToArray();
  }
  public static IntPtr Desktop() { return FindWindowW("Progman", null); }
  public static bool Frente(IntPtr h) {
    for (int i = 0; i < 40 && GetForegroundWindow() != h; i++) {
      uint p, a = GetWindowThreadProcessId(GetForegroundWindow(), out p), eu = GetCurrentThreadId();
      AttachThreadInput(eu, a, true); BringWindowToTop(h); SetForegroundWindow(h); AttachThreadInput(eu, a, false);
      Thread.Sleep(25);
    }
    Thread.Sleep(60); return GetForegroundWindow() == h;
  }
  public static void Topo(IntPtr h, bool sim) { SetWindowPos(h, new IntPtr(sim ? -1 : -2), 0, 0, 0, 0, 0x13); }
  public static void Esconder(IntPtr h) { ShowWindow(h, 0); }
  public static void Minimizar(IntPtr h) { ShowWindow(h, 6); }
  public static bool Minimizada(IntPtr h) { return IsIconic(h); }
  public static void Fechar(IntPtr h) { PostMessageW(h, 0x10, IntPtr.Zero, IntPtr.Zero); }
  public static void T0(byte v, bool solta) { keybd_event(v, 0, (solta ? 2u : 0u) | (v == 0xA5 || v >= 0x25 && v <= 0x2E ? 1u : 0u), UIntPtr.Zero); }
  public static void Mouse(int x, int y) { SetCursorPos(x, y); mouse_event(1, 1, 0, 0, UIntPtr.Zero); mouse_event(1, -1, 0, 0, UIntPtr.Zero); }
  public static string Ponteiro() { P p; GetCursorPos(out p); return p.x + "," + p.y; }
  [StructLayout(LayoutKind.Sequential)] struct P { public int x, y; }
  [DllImport("user32.dll")] static extern bool GetCursorPos(out P p);
  public static void Clique() { mouse_event(2, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(40); mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
  public static string Presas() { string s = ""; foreach (int v in new[] { 9, 13, 16, 17, 18, 27, 0x5B, 0x5C }) if (GetAsyncKeyState(v) < 0) s += " " + v.ToString("X2"); return s == "" ? "nenhuma" : s.Trim(); }
  // Milissegundos entre soltar o Alt e a janela ter o foco; -1 se não teve.
  public static double Rapido(IntPtr alvo) {
    T0(0x12, false); T0(9, false); T0(9, true); var t = Stopwatch.StartNew(); T0(0x12, true);
    while (t.ElapsedMilliseconds < 1500) if (GetForegroundWindow() == alvo) return t.Elapsed.TotalMilliseconds;
    return -1;
  }
  // Milissegundos entre o Tab e o primeiro desenho no meio da tela. O Alt continua apertado.
  public static double Desenho(int x, int y) {
    IntPtr d = GetDC(IntPtr.Zero); uint antes = GetPixel(d, x, y);
    T0(0x12, false); var t = Stopwatch.StartNew(); T0(9, false); T0(9, true); double r = -1;
    while (t.ElapsedMilliseconds < 8000) if (GetPixel(d, x, y) != antes) { r = t.Elapsed.TotalMilliseconds; break; }
    ReleaseDC(IntPtr.Zero, d); return r;
  }
  public static string Recursos(int pid) {
    using (var p = Process.GetProcessById(pid)) return "GDI " + GetGuiResources(p.Handle, 0) + ", USER " + GetGuiResources(p.Handle, 1) + ", identificadores " + p.HandleCount + ", threads " + p.Threads.Count + ", memória privada " + (p.PrivateMemorySize64 / 1048576.0).ToString("F1") + " MB";
  }
  public static double Cpu(int pid) { using (var p = Process.GetProcessById(pid)) return p.TotalProcessorTime.TotalMilliseconds; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct DM {
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string n; public short a, b, size, extra; public int fields, px, py, o, fo; public short c, d, yr, tt, co;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string f; public short lp; public int bpp, w, h, fl, hz, i1, i2, i3, i4, i5, i6, i7, i8;
  }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(ref DM m, uint f);
  public static int Tela(int w, int h) { var m = new DM(); m.size = (short)Marshal.SizeOf(typeof(DM)); m.w = w; m.h = h; m.fields = 0x180000; return ChangeDisplaySettingsW(ref m, 0); }
}
'@
function Anotar($t) { Write-Host $t; Add-Content $saida $t -Encoding utf8 }
function Caso($nome, $esperado, $observado) { if ("$esperado" -ne "$observado") { $script:diferentes++ }; Anotar ("{0} | {1} | esperado: {2} | observado: {3}" -f $(if ("$esperado" -eq "$observado") { 'igual    ' } else { 'DIFERENTE' }), $nome, $esperado, $observado) }
function Foto($nome) {
    $r = [Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object Drawing.Bitmap $r.Width, $r.Height
    $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $b.Save("$Pasta\$nome.png"); $g.Dispose(); $b.Dispose()
}
function Aperta([byte[]]$v) { foreach ($x in $v) { [T]::T0($x, $false); Start-Sleep -Milliseconds 30 } }
function Solta([byte[]]$v) { foreach ($x in $v) { [T]::T0($x, $true); Start-Sleep -Milliseconds 30 } }
function Toca([byte]$v) { Aperta $v; Solta $v }
function Frente { [T]::Nome([T]::GetForegroundWindow()) }
function Ativacoes($desde) { @(Get-Content $registro -ErrorAction SilentlyContinue | Select-Object -Skip $desde | Where-Object { $_ -match '\|ativou\|' } | ForEach-Object { $_.Split('|')[2] }) }
function Linhas { @(Get-Content $registro -ErrorAction SilentlyContinue).Count }
$grupo = $null
# Abre janelas novas e deixa a primeira na frente, a segunda logo atrás, e assim por diante.
function Abrir([string[]]$nomes) {
    Fechar-Tudo
    $script:grupo = Start-Process $exe -PassThru -ArgumentList (@("`"$registro`"", 'normal') + ($nomes | ForEach-Object { "`"$_`"" }))
    $fim = (Get-Date).AddSeconds(20)
    do { Start-Sleep -Milliseconds 200; $n = @($nomes | Select-Object -Unique | ForEach-Object { [T]::Janelas($_) } | Select-Object -Unique).Count } while ($n -lt $nomes.Count -and (Get-Date) -lt $fim)
    Ordem $nomes
}
function Ordem([string[]]$nomes) { for ($i = $nomes.Count - 1; $i -ge 0; $i--) { if (-not [T]::Frente(([T]::Janelas($nomes[$i]))[0])) { Anotar "aviso: $($nomes[$i]) não veio para a frente" } }; Start-Sleep -Milliseconds 500 }
function Fechar-Tudo { if ($script:grupo -and -not $script:grupo.HasExited) { $script:grupo | Stop-Process -Force; $script:grupo.WaitForExit() }; Start-Sleep -Milliseconds 500 }
function Resumo($v) { $s = @($v | Sort-Object); "mediana {0:F0} ms, p95 {1:F0}, maior {2:F0}, {3} amostras" -f $s[[int][Math]::Floor($s.Count / 2)], $s[[int][Math]::Floor(($s.Count - 1) * 0.95)], $s[-1], $s.Count }
$passo = { param($nome, $f) if ($nome -notmatch $So) { return }; try { & $f } catch { $script:diferentes++; Anotar "ERRO     | $nome | $($_.Exception.Message)" }; Solta 0x09, 0x1B, 0x10, 0xA5, 0x11, 0x12; Start-Sleep -Milliseconds 700 }

$tela = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$cx = [int]($tela.Width / 2); $cy = [int]($tela.Height / 2)
Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.Id -ne $PID } | ForEach-Object { Anotar "janela que já estava aberta: $($_.ProcessName) '$($_.MainWindowTitle)'" }
# O terminal do GitHub também é uma janela, e entraria na conta.
[T]::Janelas('C:\ProgramData\GitHub') | ForEach-Object { [T]::Esconder($_) }
function Digitado($desde) { @(Get-Content $registro | Select-Object -Skip $desde | Where-Object { $_ -match '\|digitou\|' } | ForEach-Object { $_.Split('|')[2] }) -join '' }
# O mesmo com o Alt+Tab do Windows e com o do programa. O do Windows mostra o que era de esperar.
function Comuns($quem) {
    & $passo "$quem, rápido" {
        Abrir 'Um', 'Dois', 'Tres'
        [void][T]::Rapido([T]::Janelas('Dois')[0]); Start-Sleep -Milliseconds 700
        Caso "$quem | Alt+Tab rápido" 'Dois' (Frente)
    }
    & $passo "$quem, sempre visível" {
        Ordem 'Um', 'Dois', 'Tres'
        [T]::Topo(([T]::Janelas('Tres'))[0], $true); Start-Sleep -Milliseconds 500; $antes = Frente
        [void][T]::Rapido([T]::Janelas('Dois')[0]); Start-Sleep -Milliseconds 700
        Caso "$quem | em $antes, com Tres sempre visível: volta para a anterior" 'Dois' (Frente)
        [T]::Topo(([T]::Janelas('Tres'))[0], $false)
    }
    & $passo "$quem, área de trabalho" {
        Ordem 'Um', 'Dois', 'Tres'
        $ok = [T]::Frente([T]::Desktop()); [void][T]::Rapido([T]::Janelas('Um')[0]); Start-Sleep -Milliseconds 700
        Caso "$quem | a partir da área de trabalho (foco nela: $ok): volta para a última janela" 'Um' (Frente)
    }
    & $passo "$quem, AltGr" {
        Ordem 'Um', 'Dois', 'Tres'; $n = Linhas
        foreach ($k in 0x51, 0x57, 0x45) { Aperta 0xA2, 0xA5, $k; Solta $k, 0xA5, 0xA2 }; Toca 0xC1; Start-Sleep -Milliseconds 400
        Anotar "nota     | $quem | AltGr com Q, W, E, e depois a tecla / do ABNT2 | digitou: '$(Digitado $n)'"
        Ordem 'Um', 'Dois', 'Tres'
        Aperta 0x11, 0x12; Toca 0x09; Solta 0x12, 0x11; Start-Sleep -Milliseconds 900; Foto "$quem-ctrl-alt-tab"
        Anotar "nota     | $quem | Ctrl+Alt+Tab e soltar tudo | na frente: $(Frente)"
        Toca 0x1B; Start-Sleep -Milliseconds 500
        Ordem 'Um', 'Dois', 'Tres'
        Aperta 0xA2, 0xA5; Toca 0x09; Solta 0xA5, 0xA2; Start-Sleep -Milliseconds 900
        Anotar "nota     | $quem | AltGr+Tab e soltar tudo | na frente: $(Frente)"
        Toca 0x1B; Start-Sleep -Milliseconds 500
    }
    & $passo "$quem, primeiro desenho" {
        foreach ($q in 3, 12, 30, 50) {
            Abrir (1..$q | ForEach-Object { 'J{0:D2}' -f $_ })
            $v = foreach ($i in 1..3) { [T]::Desenho($cx, $cy); Start-Sleep -Milliseconds 300; Toca 0x1B; Solta 0x12; Start-Sleep -Milliseconds 800 }
            Anotar "medida   | $quem, $q janelas | do Tab ao primeiro desenho no meio da tela: $(($v | ForEach-Object { '{0:F0}' -f $_ }) -join ', ') ms (-1: nada em 8 s)"
        }
    }
    & $passo "$quem, mouse parado" {
        Abrir 'Um', 'Dois', 'Tres'
        [T]::Mouse($cx - 280, $cy + 96); Start-Sleep -Milliseconds 400
        Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 1200; Foto "$quem-mouse-parado"; Solta 0x12; Start-Sleep -Milliseconds 700
        Caso "$quem | mouse parado onde a grade abre: a escolha não muda" 'Dois' (Frente)
        [T]::Mouse(5, 5); Start-Sleep -Milliseconds 400
        Ordem 'Um', 'Dois', 'Tres'
        Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 1200; $lugar = [T]::Ponteiro(); Foto "$quem-mouse-saiu"; Solta 0x12; Start-Sleep -Milliseconds 700
        Caso "$quem | o mouse já saiu de lá (está em $lugar): a escolha não muda" 'Dois' (Frente)
        Ordem 'Um', 'Dois', 'Tres'
        # Um mouse que se move continua escolhendo.
        [T]::Mouse($cx - 280, $cy + 96); Start-Sleep -Milliseconds 400
        Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 1200; [T]::Mouse($cx - 270, $cy + 90); Start-Sleep -Milliseconds 400; Solta 0x12; Start-Sleep -Milliseconds 700
        Caso "$quem | o mouse se move na grade: escolhe a que está embaixo dele" $(if ($quem -eq 'KJH') { 'Tres' } else { 'Dois' }) (Frente)
        [T]::Mouse(5, 5)
    }
}
Comuns 'Windows'
$p = Start-Process $Programa -PassThru
Start-Sleep 8
if ($p.HasExited) { throw 'o programa não abriu' }
Anotar "programa $((& $Programa --version) -join ' ') em $([Environment]::OSVersion.VersionString), tela $($tela.Width)x$($tela.Height), $env:NUMBER_OF_PROCESSORS processadores"
[T]::Mouse(5, 5)

& $passo 'rápido' {
    Abrir 'Um', 'Dois', 'Tres'
    $v = foreach ($i in 1..4) { [void][T]::Rapido([T]::Janelas($(if ($i % 2) { 'Dois' } else { 'Um' }))[0]); Start-Sleep -Milliseconds 300; Frente }
    Caso 'Alt+Tab rápido quatro vezes, entre duas janelas' 'Dois Um Dois Um' ($v -join ' ')
}
& $passo 'mantido' {
    Abrir 'Um', 'Dois', 'Tres'
    Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 700; Foto 'grade-3'; Toca 0x09; Solta 0x12; Start-Sleep -Milliseconds 400
    Caso 'mantido, dois Tab' 'Tres' (Frente)
    Ordem 'Um', 'Dois', 'Tres'
    Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 500; Toca 0x09; Aperta 0x10; Toca 0x09; Solta 0x10; Solta 0x12; Start-Sleep -Milliseconds 400
    Caso 'Tab, Tab, Shift+Tab' 'Dois' (Frente)
    Ordem 'Um', 'Dois', 'Tres'
    Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 500; Toca 0x27; Solta 0x12; Start-Sleep -Milliseconds 400
    Caso 'Tab e seta para a direita' 'Tres' (Frente)
    Ordem 'Um', 'Dois', 'Tres'
    Aperta 0x12, 0x10; Toca 0x09; Solta 0x10; Start-Sleep -Milliseconds 500; Solta 0x12; Start-Sleep -Milliseconds 400
    Caso 'Alt+Shift+Tab começa pela última' 'Tres' (Frente)
}
& $passo 'confirmar' {
    Ordem 'Um', 'Dois', 'Tres'; $n = Linhas
    Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 500; Toca 0x0D; Start-Sleep -Milliseconds 400; Solta 0x12; Start-Sleep -Milliseconds 400
    Caso 'Enter confirma uma vez' 'Dois#1' ((Ativacoes $n) -join ' ')
    Ordem 'Um', 'Dois', 'Tres'; $n = Linhas
    Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 500; Toca 0x1B; Start-Sleep -Milliseconds 400; Solta 0x12; Start-Sleep -Milliseconds 400
    Caso 'Esc cancela' 'Um, 0 ativações, teclas presas: nenhuma' "$(Frente), $((Ativacoes $n).Count) ativações, teclas presas: $([T]::Presas())"
    $n = Linhas; Toca 0x41; Start-Sleep -Milliseconds 300
    Caso 'depois do Esc a digitação chega' 'a' (@(Get-Content $registro | Select-Object -Skip $n | Where-Object { $_ -match '\|digitou\|' } | ForEach-Object { $_.Split('|')[2] }) -join '')
}
& $passo 'minimizada' {
    Ordem 'Um', 'Dois', 'Tres'
    $d = ([T]::Janelas('Dois'))[0]; $t = ([T]::Janelas('Tres'))[0]; [T]::Minimizar($d); Start-Sleep -Milliseconds 400; [void][T]::Frente(([T]::Janelas('Um'))[0])
    Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 500; Toca 0x09; Solta 0x12; Start-Sleep -Milliseconds 700
    Caso 'minimizada é restaurada' 'Dois, minimizada: False' "$(Frente), minimizada: $([T]::Minimizada($d))"
}
& $passo 'fecha durante' {
    Abrir 'Um', 'Dois', 'Tres'
    Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 500; [T]::Fechar(([T]::Janelas('Dois'))[0]); Start-Sleep -Milliseconds 900; Foto 'fechou-a-escolhida'; Solta 0x12; Start-Sleep -Milliseconds 500
    Caso 'a escolhida fecha: vai para a vizinha' 'Tres' (Frente)
    Abrir 'Um', 'Dois', 'Tres'
    Aperta 0x12; Toca 0x09; Toca 0x09; Start-Sleep -Milliseconds 500; [T]::Fechar(([T]::Janelas('Dois'))[0]); Start-Sleep -Milliseconds 900; Solta 0x12; Start-Sleep -Milliseconds 500
    Caso 'fecha outra: a escolha continua' 'Tres' (Frente)
    Abrir 'Um', 'Dois', 'Tres'
    Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 500; $nova = Start-Process $exe -PassThru -ArgumentList "`"$registro`"", 'normal', 'Nova'; Start-Sleep 2; Solta 0x12; Start-Sleep -Milliseconds 500
    Caso 'abre outra: a escolha continua' 'Dois' (Frente); $nova | Stop-Process -Force
}
& $passo 'iguais' {
    Abrir 'Igual', 'Igual', 'Igual'
    $v = [T]::Janelas('Igual'); [void][T]::Rapido($v[1]); Start-Sleep -Milliseconds 300
    Caso 'três janelas com o mesmo título: vai para a segunda' $v[1] ([T]::GetForegroundWindow())
}
& $passo 'busca' {
    Abrir 'Um', 'Dois', 'Tres'
    Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 500; foreach ($k in 0x54, 0x52, 0x45) { Toca $k }; Start-Sleep -Milliseconds 400; Foto 'busca'; Solta 0x12; Start-Sleep -Milliseconds 400
    Caso 'digitar "tre" encontra' 'Tres' (Frente)
    Ordem 'Um', 'Dois', 'Tres'
    Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 500; foreach ($k in 0x58, 0x58, 0x58) { Toca $k }; Start-Sleep -Milliseconds 400; Foto 'busca-vazia'; Toca 0x09; Start-Sleep -Milliseconds 400; Foto 'busca-vazia-tab'; Solta 0x12; Start-Sleep -Milliseconds 400
    Caso 'busca sem resultado e Tab: não troca de janela' 'Um' (Frente)
}
foreach ($q in 0, 1, 2, 3, 5, 12, 30, 50) {
    & $passo "$q janelas" {
        Fechar-Tudo
        if ($q) { Abrir (1..$q | ForEach-Object { 'J{0:D2} com um título bem comprido que não cabe inteiro em nenhuma prévia da grade' -f $_ }) }
        $antes = [T]::GetForegroundWindow()
        $ms = [T]::Desenho($cx, $cy); Start-Sleep -Milliseconds 800; Foto "janelas-$q"
        # Com todas as voltas, volta para a primeira.
        for ($i = 1; $i -lt $q; $i++) { [T]::T0(9, $false); [T]::T0(9, $true); Start-Sleep -Milliseconds 15 }
        Start-Sleep -Milliseconds 300; Solta 0x12; Start-Sleep -Milliseconds 500
        Caso "$q janelas: $q vezes Tab volta à mesma" $antes ([T]::GetForegroundWindow())
        Anotar ("medida   | $q janelas | do Tab ao primeiro desenho no meio da tela: {0:F0} ms | presas: {1}" -f $ms, [T]::Presas())
    }
}
& $passo 'medidas' {
    Abrir 'Um', 'Dois', 'Tres'
    foreach ($rodada in 1..3) {
        $v = foreach ($i in 1..40) { [T]::Rapido([T]::Janelas($(if ($i % 2) { 'Dois' } else { 'Um' }))[0]); Start-Sleep -Milliseconds 60 }
        $falhas = @($v | Where-Object { $_ -lt 0 }).Count
        Anotar "medida   | rodada $rodada, 3 janelas | de soltar o Alt ao foco: $(Resumo ($v | Where-Object { $_ -ge 0 })), $falhas sem foco"
        Ordem 'Um', 'Dois', 'Tres'
        $v = foreach ($i in 1..20) { [T]::Desenho($cx, $cy); Start-Sleep -Milliseconds 150; Toca 0x1B; Solta 0x12; Start-Sleep -Milliseconds 350 }
        Anotar "medida   | rodada $rodada, 3 janelas | do Tab ao primeiro desenho: $(Resumo ($v | Where-Object { $_ -ge 0 })), $(@($v | Where-Object { $_ -lt 0 }).Count) sem desenho"
    }
}
& $passo 'cem vezes' {
    Abrir (1..12 | ForEach-Object { 'J{0:D2}' -f $_ })
    Start-Sleep 5; $c = [T]::Cpu($p.Id); Start-Sleep 10; $repouso = [T]::Cpu($p.Id) - $c
    foreach ($i in 0..100) {
        if ($i % 25 -eq 0) { Start-Sleep 2; Anotar "recursos | depois de $i aberturas com 12 janelas | $([T]::Recursos($p.Id))" }
        if ($i -lt 100) { Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 300; Toca 0x1B; Solta 0x12; Start-Sleep -Milliseconds 200 }
    }
    Start-Sleep 10; Anotar "recursos | 10 segundos depois | $([T]::Recursos($p.Id))"
    $c = [T]::Cpu($p.Id); Start-Sleep 10
    Anotar ("medida   | processador em 10 s parado | antes {0:F0} ms, depois de 100 aberturas {1:F0} ms" -f $repouso, ([T]::Cpu($p.Id) - $c))
}
& $passo 'jogo' {
    Abrir 'Um', 'Dois', 'Tres'
    Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 500
    $jogo = Start-Process "$env:RUNNER_TEMP\jogo.exe" -PassThru -ArgumentList "`"$registro`"", 'cheia', 'Jogo'; Start-Sleep 2; [void][T]::Frente(([T]::Janelas('Jogo'))[0]); Start-Sleep 3
    Foto 'jogo-durante'; Solta 0x12; Start-Sleep -Milliseconds 700; Foto 'jogo-depois-de-soltar'
    Anotar "nota     | um jogo toma a tela com o alternador aberto | na frente: $(Frente), presas: $([T]::Presas())"
    $jogo | Stop-Process -Force; Start-Sleep 4; Foto 'jogo-fechado'
    Ordem 'Um', 'Dois', 'Tres'; Abrir 'Quatro', 'Cinco', 'Seis'
    [void][T]::Rapido([T]::Janelas('Cinco')[0]); Start-Sleep -Milliseconds 400
    Caso 'depois do jogo, o Alt+Tab usa a lista nova' 'Cinco' (Frente)
}
& $passo 'resolução' {
    Abrir 'Um', 'Dois', 'Tres'
    Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 500
    $r = [T]::Tela(800, 600); Start-Sleep 4; Foto 'tela-mudou'
    Toca 0x09; Start-Sleep -Milliseconds 500; Foto 'tela-mudou-tab'; Solta 0x12; Start-Sleep -Milliseconds 500
    Anotar "nota     | a tela muda com o alternador aberto (resultado $r) | na frente: $(Frente); o alternador tem de continuar à vista em tela-mudou.png"
    [void][T]::Tela($tela.Width, $tela.Height); Start-Sleep 3
}
Comuns 'KJH'
& $passo 'clique' {
    Abrir 'Um', 'Dois', 'Tres'
    Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 700
    [T]::Mouse($cx - 280, $cy + 96); Start-Sleep -Milliseconds 300; [T]::Clique(); Start-Sleep -Milliseconds 700
    Caso 'clique na terceira' 'Tres' (Frente)
    # Outra vem para a frente antes de soltar o Alt: a escolha já foi feita, e soltar não pode desfazer isso.
    [void][T]::Frente(([T]::Janelas('Um'))[0]); Solta 0x12; Start-Sleep -Milliseconds 700
    Caso 'soltar o Alt depois do clique não ativa de novo' 'Um' (Frente)
    Ordem 'Um', 'Dois', 'Tres'
    Aperta 0x12; Toca 0x09; Start-Sleep -Milliseconds 700
    [T]::Mouse($cx - 280, $cy + 96); Start-Sleep -Milliseconds 300; [T]::Clique(); Start-Sleep -Milliseconds 700; $n = Frente; Toca 0x09; Start-Sleep -Milliseconds 1000; Foto 'tab-depois-do-clique'; Solta 0x12; Start-Sleep -Milliseconds 700
    Anotar "nota     | clique ($n) e Tab de novo sem soltar o Alt | na frente: $(Frente); a grade tem de estar à vista na foto"
}
Anotar "fim: o programa $(if ($p.HasExited) { 'FECHOU SOZINHO' } else { 'continua aberto' }), crash.txt: $(Test-Path "$env:KJH_HOME\crash.txt"), presas: $([T]::Presas())"
Fechar-Tudo
Start-Process $Programa '--quit' -Wait
if ($Exigir -and $script:diferentes) { Write-Host "::error::Alt+Tab: $script:diferentes casos diferentes do esperado"; exit 1 }
$global:LASTEXITCODE = 0
