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
Instalar
Start-Sleep 8
Conferir 'instalar por cima troca o programa aberto' ((Abertos).Count -ge 1 -and -not ((Abertos).Id | Where-Object { $_ -in $antes }))

Start-Process $destino '--quit' -Wait
Start-Sleep 5
Conferir 'fecha quando pedido' ((Abertos).Count -eq 0)
$falha = "$env:LOCALAPPDATA\KJH Clean\crash.txt"
if (Test-Path $falha) { Get-Content $falha; throw 'FALHOU: o programa registrou uma falha' }
Write-Host 'ok: nenhuma falha registrada'
