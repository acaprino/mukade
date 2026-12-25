# La prima volta, da RDP con l'utente dei test: accesso automatico, Claude Code, progetto. Si puo' ripetere.
param([string]$Repository = 'https://github.com/acaprino/mukade.git')
$ErrorActionPreference = 'Stop'
$lavoro = "$HOME\Lavoro"
$progetto = Join-Path $lavoro ([IO.Path]::GetFileNameWithoutExtension($Repository))
$claude = "$HOME\.local\bin\claude.exe"
function Esegui($programma) {
    & $programma @args
    if ($LASTEXITCODE) { throw "$programma $args e' uscito con codice $LASTEXITCODE" }
}

Write-Host "`n1 di 4. Accesso automatico" -ForegroundColor Cyan
$gia = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'
if ($gia.AutoAdminLogon -eq '1' -and $gia.DefaultUserName -eq $env:USERNAME) { Write-Host 'Gia attivo.' }
else {
    $p = Start-Process powershell.exe -Verb RunAs -Wait -PassThru -ArgumentList "-NoProfile -ExecutionPolicy Bypass -Command `"try { & '$PSScriptRoot\accesso-automatico.ps1' -Utente '$env:USERNAME' } catch { Write-Host `$_ -ForegroundColor Red; Read-Host 'Premi Invio per chiudere'; exit 1 }`""
    if ($p.ExitCode) { throw "Accesso automatico non attivato: rilancia questo collegamento." }
}
Set-ItemProperty 'HKCU:\Control Panel\Desktop' ScreenSaveActive '0'

Write-Host "`n2 di 4. Progetto in $progetto" -ForegroundColor Cyan
New-Item -ItemType Directory -Force $lavoro | Out-Null
if (-not (Test-Path $progetto)) { Esegui git clone --branch develop $Repository $progetto }
Push-Location $progetto
Esegui npm.cmd ci
Pop-Location

Write-Host "`n3 di 4. Claude Code: entra con il tuo account Claude nel browser che si apre" -ForegroundColor Cyan
if (-not (Test-Path $claude)) { Invoke-RestMethod -UseBasicParsing https://claude.ai/install.ps1 | Invoke-Expression }
& $claude auth status | Out-Null
if ($LASTEXITCODE) { Esegui $claude auth login }

Write-Host "`n4 di 4. Remote Control" -ForegroundColor Cyan
Set-ItemProperty 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run' 'VmTest Claude' "powershell.exe -NoProfile -ExecutionPolicy Bypass -NoExit -File `"$PSScriptRoot\avvia-claude.ps1`" -Progetto `"$progetto`""
Write-Host @'
Ora parte Claude Code. Rispondi y alle due domande (fiducia nella cartella, Remote Control).
Quando dice che aspetta un collegamento, chiudi la finestra di RDP e in Cloud Shell scrivi: bash vm.sh riavvia
'@ -ForegroundColor Yellow
& "$PSScriptRoot\avvia-claude.ps1" -Progetto $progetto
