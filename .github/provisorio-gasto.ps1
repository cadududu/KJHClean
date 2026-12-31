$ErrorActionPreference = 'Stop'
$env:KJH_TEST = '1'
Add-Type 'using System; using System.Text; using System.Runtime.InteropServices; public static class C {
 delegate bool Cada(IntPtr h, IntPtr l); [DllImport("user32.dll")] static extern bool EnumWindows(Cada c, IntPtr l);
 [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] static extern int GetWindowTextLengthW(IntPtr h); [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
 [DllImport("kernel32.dll")] static extern bool QueryProcessCycleTime(IntPtr h, out ulong c); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
 public static ulong De(IntPtr h) { ulong c; QueryProcessCycleTime(h, out c); return c; }
 public static bool Barra() { bool r = false; EnumWindows((h, l) => { var s = new StringBuilder(64); GetClassNameW(h, s, 64); if (s.ToString() == "KjhClean" && GetWindowTextLengthW(h) == 0 && IsWindowVisible(h)) r = true; return true; }, IntPtr.Zero); return r; } }'
$jogo = "$env:RUNNER_TEMP\jogo.ps1"
[IO.File]::WriteAllText($jogo, 'Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.Text = "Jogo"; $f.FormBorderStyle = "None"; $f.StartPosition = "Manual"; $f.Bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $f.BackColor = "Black"; $f.Add_Shown({ $f.Activate() }); [Windows.Forms.Application]::Run($f)')
$simples = "[general]`nwelcomed = true`n"
$medidas = "[general]`nwelcomed = true`nseconds = true`n[bar]`norder = [`"memory`", `"cpu`", `"network`", `"rings`", `"status`", `"pill`", `"apps`"]`n"
$casos = [ordered]@{ parada = $simples; medidas = $medidas; escondida = $medidas.Replace('[bar]', "[bar]`nhide = `"always`""); jogo = $medidas + "[games]`nexes = [`"powershell.exe`"]`n" }
foreach ($volta in 1, 2, 3) { foreach ($caso in $casos.Keys) { foreach ($v in 'antes', 'depois') {
    $env:KJH_HOME = "$env:RUNNER_TEMP\g-$volta-$caso-$v"; New-Item $env:KJH_HOME -ItemType Directory -Force | Out-Null
    [IO.File]::WriteAllText("$env:KJH_HOME\config.toml", $casos[$caso])
    [C]::SetCursorPos(300, 200) | Out-Null
    $exe = (Resolve-Path "$v\kjh-clean.exe").Path
    $r = [Diagnostics.Stopwatch]::StartNew(); $p = Start-Process $exe -PassThru; $h = $p.Handle
    while (-not [C]::Barra() -and $r.ElapsedMilliseconds -lt 15000) { Start-Sleep -Milliseconds 5 }
    $abriu = $r.ElapsedMilliseconds; Start-Sleep 12
    $q = $null; if ($caso -eq 'jogo') { $q = Start-Process powershell -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $jogo -NoNewWindow -PassThru; Start-Sleep 8 }
    $a = [C]::De($h); Start-Sleep 20; $p.Refresh()
    Write-Host ("GASTO {0} {1} {2}: {3:N1} milhoes de ciclos em 20 s, {4:N1} MB, abriu em {5} ms, barra {6}, saiu {7}" -f $volta, $caso, $v, (([C]::De($h) - $a) / 1e6), ($p.PrivateMemorySize64 / 1MB), $abriu, [C]::Barra(), $p.HasExited)
    if ($q) { Stop-Process $q -Force -ErrorAction SilentlyContinue }
    Start-Process $exe '--quit' -Wait; Start-Sleep 1
} } }
