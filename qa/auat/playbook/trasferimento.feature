# language: it
@comune @fresh
Funzionalità: Preparare il trasferimento senza avviare programmi

  Contesto:
    Dato Mukade aperto
    E apro la sezione "Sessions"
    E svuoto la ricerca "Filter sessions"
    E apro la scheda "Overview"

  Scenario: M-130 Riconoscere le due modalità di esportazione e uscire senza scrivere
    Quando attivo il pulsante "More about the session"
    Allora il menu propone "Export"
    E il menu propone "Export as…"
    Quando premo il tasto "Escape"
    Allora è selezionato il pulsante "Overview"

  Scenario: M-131 Rifiutare un percorso vuoto prima dell'importazione
    Quando attivo il pulsante "Add sessions"
    E scelgo la voce "Import document…" del menu
    E scrivo "   " nel campo "Document"
    Allora vedo il pulsante "Import" disabilitato
    Quando scrivo "D:\QA\turni.json" nel campo "Document"
    Allora vedo il pulsante "Import" abilitato
    Quando attivo il pulsante "Cancel"
    Allora il dialogo "Import" è chiuso
    E vedo la pagina "Sessions"

  Scenario: M-132 Preparare un Hop e abbandonarlo dalla tastiera
    Quando premo il tasto "h"
    Allora vedo il dialogo "Hop"
    E vedo il titolo "Plan · nothing is written yet"
    Quando attivo il pulsante "as_text"
    Allora è selezionato il pulsante "as_text"
    Quando premo il tasto "Escape"
    Allora il dialogo "Hop" è chiuso
    E è selezionato il pulsante "Overview"
