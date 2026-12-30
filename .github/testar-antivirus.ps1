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

# Às vezes a máquina do GitHub começa com o Defender parado. Parado ele não examina nada, e isso não pode parecer um vírus nem um "tudo certo".
$fim = (Get-Date).AddMinutes(3)
while (-not (Get-MpComputerStatus -ErrorAction SilentlyContinue).AMServiceEnabled) {
    if ((Get-Date) -gt $fim) { throw 'O Defender está parado nesta máquina, então o programa não foi examinado. Rode o teste de novo.' }
    Start-Service WinDefend -ErrorAction SilentlyContinue
    Start-Sleep 5
}
& $defender -SignatureUpdate | Out-Host
Get-MpComputerStatus | Format-List AMServiceEnabled, AMRunningMode, AntivirusSignatureVersion, AntivirusSignatureLastUpdated | Out-Host

# Um arquivo de teste inofensivo que todo antivírus reconhece. Se nem ele for achado, o teste não vale nada.
Set-Content $isca -NoNewline -Value ('X5O!P%@AP[4\PZX54(P^)7CC)7}$' + 'EICAR-STANDARD-ANTIVIRUS-TEST-FILE' + '!$H+H*')
$achado = & $defender -Scan -ScanType 3 -File $isca -DisableRemediation | Out-String
Write-Host $achado
# O código 2 também quer dizer que o exame falhou, por isso o nome da isca precisa aparecer.
if ((Test-Path $isca) -and $achado -notmatch 'EICAR') { throw 'O Defender não está funcionando nesta máquina' }
Remove-Item $isca -ErrorAction SilentlyContinue

Copy-Item $Programa $arquivo
Set-Content $arquivo -Stream Zone.Identifier -Value "[ZoneTransfer]`r`nZoneId=3"
& $defender -Scan -ScanType 3 -File $arquivo -DisableRemediation | Out-Host
if ($LASTEXITCODE -ne 0) { throw 'O Defender apontou o programa. Ele não pode ser publicado.' }
if (-not (Test-Path $arquivo)) { throw 'O Defender apagou o programa' }
Write-Host 'ok: o Defender não encontrou nada'
$global:LASTEXITCODE = 0
