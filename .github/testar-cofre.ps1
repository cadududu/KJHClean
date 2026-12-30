# Cria, tranca e abre o cofre de senhas na tela de verdade, como um leitor de tela faria, sem mouse nem teclado.
param([Parameter(Mandatory)][string]$Programa)
$ErrorActionPreference = 'Stop'
trap {
    Write-Host "::error::$($_.Exception.Message -replace "`r?`n", ' ')"
    Get-Process kjh-clean -ErrorAction SilentlyContinue | Stop-Process -Force
    exit 1
}
if (-not $env:GITHUB_ACTIONS) { throw 'Este teste troca a barra de tarefas. Rode somente no GitHub.' }
$env:KJH_TEST = '1'
$env:KJH_HOME = "$env:RUNNER_TEMP\kjh-cofre"
$Programa = (Resolve-Path $Programa).Path
$cofre = "$env:KJH_HOME\senhas.kjh"
$mestra = 'frase mestra do teste'
$guardada = 'girassol-Trilha-42'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class Tela {
  delegate bool Cada(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Cada c, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern int GetWindowTextLengthW(IntPtr h);
  public static IntPtr Barra() {
    IntPtr r = IntPtr.Zero;
    EnumWindows((h, l) => { var s = new StringBuilder(64); GetClassNameW(h, s, 64); if (s.ToString() == "KjhClean" && GetWindowTextLengthW(h) > 0) r = h; return true; }, IntPtr.Zero);
    return r;
  }
}
'@
function Partes {
    $h = [Tela]::Barra()
    if ($h -eq [IntPtr]::Zero) { return }
    try { [Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) } catch { }
}
function Nomes { (Partes | ForEach-Object { $_.Current.Name }) -join '; ' }
# Espera até a parte aparecer. O nome é o começo do que o leitor de tela diz.
function Achar([string]$nome, [int]$segundos = 15) {
    $fim = (Get-Date).AddSeconds($segundos)
    do {
        $p = Partes | Where-Object { $_.Current.Name -eq $nome -or $_.Current.Name.StartsWith("$nome,") } | Select-Object -Last 1
        if ($p) { return $p }
        Start-Sleep -Milliseconds 200
    } while ((Get-Date) -lt $fim)
    throw "Não apareceu '$nome'. Na tela: $(Nomes)"
}
function Apertar([string]$nome) { (Achar $nome).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke(); Start-Sleep -Milliseconds 400 }
function Escrever([string]$nome, [string]$texto) { (Achar $nome).GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue($texto); Start-Sleep -Milliseconds 200 }
function Ver([string]$o, [scriptblock]$sim) {
    $fim = (Get-Date).AddSeconds(10)
    while (-not (& $sim)) {
        if ((Get-Date) -gt $fim) { throw "Falhou: $o. Na tela: $(Nomes)" }
        Start-Sleep -Milliseconds 200
    }
    Write-Host "certo: $o"
}
function Abrir { Start-Process $Programa; Apertar 'Passwords' }
function Tem([string]$texto) {
    $b = [IO.File]::ReadAllBytes($cofre)
    [Text.Encoding]::UTF8.GetString($b).Contains($texto) -or [Text.Encoding]::Unicode.GetString($b).Contains($texto)
}

Remove-Item $env:KJH_HOME -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory $env:KJH_HOME | Out-Null
[IO.File]::WriteAllText("$env:KJH_HOME\config.toml", "[general]`nwelcomed = true`nlanguage = `"english`"`n[bar]`norder = [`"safe`", `"status`", `"pill`", `"apps`"]`n")

Abrir
foreach ($par in @(@('curta', 'curta'), @($mestra, "$mestra."))) {
    Escrever 'Master password' $par[0]
    Escrever 'Repeat the master password' $par[1]
    Apertar 'Create the safe'
    Start-Sleep 3
    if (Test-Path $cofre) { throw 'O cofre foi criado com uma senha mestra que não podia' }
}
Write-Host 'certo: senha curta ou repetida errado não cria o cofre'
Escrever 'Master password' $mestra
Escrever 'Repeat the master password' $mestra
$relogio = [Diagnostics.Stopwatch]::StartNew()
Apertar 'Create the safe'
Achar 'Add a password' 40 | Out-Null
Write-Host "certo: cofre criado em $([int]$relogio.ElapsedMilliseconds) ms"

Apertar 'Add a password'
Escrever 'Website or app' 'Banco do Teste'
Escrever 'User or e-mail' 'ana.do.teste'
Escrever 'Password' $guardada
Apertar 'Keep in the safe'
Achar 'Copy the password' | Out-Null
Ver 'a senha não é dita ao leitor de tela' { -not (Nomes).Contains($guardada) }
Ver 'nada legível no arquivo' { -not ((Tem $guardada) -or (Tem 'Banco do Teste') -or (Tem 'ana.do.teste') -or (Tem $mestra)) }
if (Get-ChildItem $env:KJH_HOME -Recurse -File | Where-Object { $_.FullName -ne $cofre -and (Select-String -LiteralPath $_.FullName -SimpleMatch $guardada, $mestra, 'Banco do Teste' -Quiet) }) { throw 'Uma senha foi parar em outro arquivo' }

Apertar 'Back'
Apertar 'Lock the safe'
Achar 'Open the safe' | Out-Null
Ver 'trancado, nada aparece' { -not (Nomes).Contains('Banco do Teste') }
Escrever 'Master password' 'outra senha qualquer'
Apertar 'Open the safe'
Start-Sleep 4
Ver 'a senha errada não abre' { (Nomes).Contains('Open the safe') -and -not (Nomes).Contains('Banco do Teste') }

# Depois de abrir o programa de novo, o cofre está trancado e ainda tem o que foi guardado.
Get-Process kjh-clean | Stop-Process -Force
Start-Sleep 2
Abrir
Achar 'Open the safe' | Out-Null
Escrever 'Master password' $mestra
Apertar 'Open the safe'
Apertar 'Banco do Teste'
Write-Host 'certo: a senha certa abre o que foi guardado'
Apertar 'Edit'
Escrever 'User or e-mail' 'outra.pessoa'
Apertar 'Suggest a strong password'
Apertar 'Keep in the safe'
Apertar 'Back'
Achar 'Banco do Teste, outra.pessoa' | Out-Null
Write-Host 'certo: editar muda o que foi guardado'
foreach ($nome in 'Loja', 'Escola', 'Correio', 'Jornal') {
    Apertar 'Add a password'
    Escrever 'Website or app' $nome
    Escrever 'Password' $guardada
    Apertar 'Keep in the safe'
    Apertar 'Back'
}
Escrever 'Search the safe' 'banco'
Ver 'a pesquisa deixa só o que combina' { (Nomes).Contains('Banco do Teste') -and -not (Nomes).Contains('Jornal') }
Apertar 'Banco do Teste'
$antes = (Get-FileHash $cofre).Hash
Apertar 'Delete'
if ((Get-FileHash $cofre).Hash -ne $antes) { throw 'Excluiu sem perguntar' }
Apertar 'Delete for good'
Achar 'Add a password' | Out-Null
Ver 'excluir pergunta antes e tira da lista' { -not (Nomes).Contains('Banco do Teste') }

# Trocar a senha mestra: a antiga deixa de abrir, e a nova abre o que já havia.
$nova = 'outra frase mestra'
Apertar 'Master password and copies'
Escrever 'Current master password' 'nao era essa'
Escrever 'New master password' $nova
Escrever 'Repeat the master password' $nova
$antes = (Get-FileHash $cofre).Hash
Apertar 'Change the master password'
Start-Sleep 4
if ((Get-FileHash $cofre).Hash -ne $antes) { throw 'Trocou a senha mestra sem a senha atual' }
Escrever 'Current master password' $mestra
Escrever 'New master password' $nova
Escrever 'Repeat the master password' $nova
Apertar 'Change the master password'
Achar 'Add a password' | Out-Null
Apertar 'Lock the safe'
Escrever 'Master password' $mestra
Apertar 'Open the safe'
Start-Sleep 4
Ver 'a senha mestra antiga não abre mais' { (Nomes).Contains('Open the safe') }
Escrever 'Master password' $nova
Apertar 'Open the safe'
Achar 'Jornal' | Out-Null
Write-Host 'certo: a senha mestra nova abre o que já estava guardado'
Get-Process kjh-clean -ErrorAction SilentlyContinue | Stop-Process -Force
& $Programa --restore | Out-Null
exit 0
