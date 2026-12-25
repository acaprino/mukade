# Lanciato da SYSTEM quando una sessione RDP si scollega: riporta la sessione dei test sullo schermo virtuale, dove
# clic e immagini continuano a funzionare. Se non ci riesce riavvia: l'accesso automatico riapre il desktop.
param([string]$Utente = 'tester')
$log = Join-Path $env:ProgramFiles 'VmTest\torna-console.log'
function Scrivi($testo) { "$(Get-Date -Format s) $testo" | Add-Content $log }
function Sessione {
    # "query session" lascia vuoto il nome delle sessioni scollegate: si legge partendo dall'utente.
    foreach ($riga in (query session 2>$null)) {
        if ($riga -match "^[>\s]?(\S*)\s+$([regex]::Escape($Utente))\s+(\d+)\s+(\S+)") {
            return [pscustomobject]@{ Nome = $Matches[1]; Id = [int]$Matches[2]; Stato = $Matches[3] }
        }
    }
}

# L'evento arriva anche quando RDP prende il posto della console: dopo qualche secondo si vede com'e' finita.
Start-Sleep 5
$s = Sessione
if (-not $s -or $s.Stato -ne 'Disc') { return }
tscon $s.Id /dest:console 2>&1 | ForEach-Object { Scrivi "tscon: $_" }
Start-Sleep 5
$s = Sessione
if ($s -and $s.Nome -eq 'console' -and $s.Stato -eq 'Active') { Scrivi 'sessione tornata alla console'; return }
Scrivi "sessione non tornata alla console ($($s.Nome) $($s.Stato)): riavvio"
Restart-Computer -Force
