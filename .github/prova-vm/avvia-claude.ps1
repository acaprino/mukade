# Parte quando Windows entra da solo: tiene acceso Claude Code con Remote Control nella cartella del progetto.
# Se si chiude (per esempio dopo un'interruzione della rete) riparte dopo un minuto.
param([string]$Progetto = "$HOME\Lavoro\mukade", [string]$Permessi = 'auto', [string]$Nome = 'VM Windows test')
$Host.UI.RawUI.WindowTitle = 'Claude Code: non chiudere questa finestra'
& "$PSScriptRoot\schermo.ps1"
Set-Location $Progetto -ErrorAction Stop
while ($true) {
    & "$HOME\.local\bin\claude.exe" remote-control --name $Nome --permission-mode $Permessi
    "$(Get-Date -Format s) Claude e' uscito con codice $LASTEXITCODE" | Tee-Object "$HOME\Lavoro\avvia-claude.log" -Append
    Start-Sleep 60
}
