# Passa o programa pelo Microsoft Defender, com as definições mais novas, como se tivesse sido baixado da internet.
param([Parameter(Mandatory)][string]$Programa)
$ErrorActionPreference = 'Stop'
# O motivo aparece na página do teste, e nada fica aberto segurando a máquina.
trap {
    Write-Host "::error::$($_.Exception.Message -replace "`r?`n", ' ')"
    Get-Process kjh-clean, KJH-Clean-Instalar -ErrorAction SilentlyContinue | Stop-Process -Force
    exit 1
}
if (-not $env:GITHUB_ACTIONS) { throw 'Rode somente no GitHub.' }
$defender = "$env:ProgramFiles/Windows Defender/MpCmdRun.exe"
$pasta = New-Item -ItemType Directory "$env:RUNNER_TEMP/antivirus" -Force
$arquivo = Join-Path $pasta.FullName 'KJH-Clean-Instalar.exe'
$isca = Join-Path $pasta.FullName 'isca.txt'

& $defender -SignatureUpdate | Out-Host
Get-MpComputerStatus | Format-List AMServiceEnabled, AMRunningMode, AntivirusSignatureVersion, AntivirusSignatureLastUpdated | Out-Host

# Um arquivo de teste inofensivo que todo antivírus reconhece. Se nem ele for achado, o teste não vale nada.
Set-Content $isca -NoNewline -Value ('X5O!P%@AP[4\PZX54(P^)7CC)7}$' + 'EICAR-STANDARD-ANTIVIRUS-TEST-FILE' + '!$H+H*')
& $defender -Scan -ScanType 3 -File $isca -DisableRemediation | Out-Host
if ((Test-Path $isca) -and $LASTEXITCODE -ne 2) { throw 'O Defender não está funcionando nesta máquina' }
Remove-Item $isca -ErrorAction SilentlyContinue

Copy-Item $Programa $arquivo
Set-Content $arquivo -Stream Zone.Identifier -Value "[ZoneTransfer]`r`nZoneId=3"
& $defender -Scan -ScanType 3 -File $arquivo -DisableRemediation | Out-Host
if ($LASTEXITCODE -ne 0) { throw 'O Defender apontou o programa. Ele não pode ser publicado.' }
if (-not (Test-Path $arquivo)) { throw 'O Defender apagou o programa' }
Write-Host 'ok: o Defender não encontrou nada'
$global:LASTEXITCODE = 0
