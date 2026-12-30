# Instala uma cópia que se diz muito antiga e confere se ela se troca sozinha pela versão publicada.
param([Parameter(Mandatory)][string]$Programa)
$ErrorActionPreference = 'Stop'
trap {
    Write-Host "::error::$($_.Exception.Message -replace "`r?`n", ' ')"
    Get-Process kjh-clean, KJH-Clean-Instalar -ErrorAction SilentlyContinue | Stop-Process -Force
    exit 1
}
if (-not $env:GITHUB_ACTIONS) { throw 'Este teste instala o programa. Rode somente no GitHub.' }
$env:KJH_TEST = '1'
$destino = "$env:LOCALAPPDATA\Programs\KJH Clean\kjh-clean.exe"
function Versao { (& $destino --version | Out-String).Trim() }
function Conferir($nome, $certo) { if (-not $certo) { throw "FALHOU: $nome" }; Write-Host "ok: $nome" }

# Sem -Wait, que espera também os programas abertos por ele: a barra instalada fica aberta para sempre.
$p = Start-Process $Programa '--install' -PassThru -NoNewWindow
$null = $p.Handle
Conferir 'a versão antiga se instala' ($p.WaitForExit(60000) -and $p.ExitCode -eq 0)
Start-Sleep 8
Conferir 'a versão antiga está instalada e aberta' ((Versao) -eq 'KJH Clean 0.0.1' -and (Get-Process kjh-clean -ErrorAction SilentlyContinue))
$p = Start-Process $destino '--update' -PassThru -NoNewWindow
$null = $p.Handle
Conferir 'o pedido de atualização termina' $p.WaitForExit(120000)
Conferir 'sem erro' ($p.ExitCode -eq 0)
$fim = (Get-Date).AddSeconds(60)
while ((Versao) -eq 'KJH Clean 0.0.1' -and (Get-Date) -lt $fim) { Start-Sleep 1 }
Start-Sleep 8
$lista = (Invoke-WebRequest 'https://github.com/cadududu/KJHClean/releases/latest/download/SHA256.txt' -UseBasicParsing).Content
if ($lista -is [byte[]]) { $lista = [Text.Encoding]::UTF8.GetString($lista) }
Conferir "agora é $(Versao), igual à publicada" ($lista.ToLower().Contains((Get-FileHash $destino).Hash.ToLower()))
Conferir 'a versão nova está aberta' (Get-Process kjh-clean -ErrorAction SilentlyContinue | Where-Object Path -eq $destino)
Start-Process $destino '--quit' -Wait
$global:LASTEXITCODE = 0
