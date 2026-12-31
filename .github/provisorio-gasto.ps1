$ErrorActionPreference = 'Stop'
$env:KJH_TEST = '1'
Add-Type 'using System; using System.Runtime.InteropServices; public static class C { [DllImport("kernel32.dll")] static extern bool QueryProcessCycleTime(IntPtr h, out ulong c); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); public static ulong De(IntPtr h) { ulong c; QueryProcessCycleTime(h, out c); return c; } }'
$pisca = "$env:RUNNER_TEMP\pisca.ps1"
[IO.File]::WriteAllText($pisca, 'Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$n = New-Object Windows.Forms.NotifyIcon; $i = @([Drawing.SystemIcons]::Error, [Drawing.SystemIcons]::Information); $n.Icon = $i[0]; $n.Text = "pisca"; $n.Visible = $true
$k = 0; $fim = (Get-Date).AddSeconds(40); while ((Get-Date) -lt $fim) { $k++; $n.Icon = $i[$k % 2]; [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 100 }')
$linhas = "[general]`nwelcomed = true`nseconds = true`n[bar]`nhide = `"HIDE`"`norder = [`"memory`", `"tray`", `"status`", `"pill`", `"apps`"]`n"
foreach ($volta in 1, 2) { foreach ($hide in 'always', 'never') { foreach ($v in 'antes', 'depois') {
    $env:KJH_HOME = "$env:RUNNER_TEMP\gasto-$volta-$hide-$v"; New-Item $env:KJH_HOME -ItemType Directory -Force | Out-Null
    [IO.File]::WriteAllText("$env:KJH_HOME\config.toml", $linhas.Replace('HIDE', $hide))
    [C]::SetCursorPos(300, 200) | Out-Null
    $exe = (Resolve-Path "$v\kjh-clean.exe").Path
    $p = Start-Process $exe -PassThru; $h = $p.Handle; Start-Sleep 5; $q = Start-Process powershell -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $pisca -WindowStyle Hidden -PassThru; Start-Sleep 12
    $a = [C]::De($h); $t = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 20; $p.Refresh()
    $trocas = ($p.Threads | Measure-Object).Count
    Write-Host ("GASTO {0} {1} {2}: {3:N1} milhoes de ciclos em 20 s, {4:N0} ms, {5:N1} MB, {6} linhas, saiu {7}" -f $volta, $hide, $v, (([C]::De($h) - $a) / 1e6), ($p.TotalProcessorTime.TotalMilliseconds - $t), ($p.PrivateMemorySize64 / 1MB), $trocas, $p.HasExited)
    Stop-Process $q -Force -ErrorAction SilentlyContinue; Start-Process $exe '--quit' -Wait; Start-Sleep 1
} } }
