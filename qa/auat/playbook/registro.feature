# language: it
@comune @fresh
Funzionalità: Primo utilizzo di Plugins con registro isolato vuoto

  Contesto:
    Dato Mukade aperto
    E apro la sezione "Plugins"
    E attivo il pulsante "Library"
    E svuoto la ricerca "Filter plugins"

  Scenario: M-400 Cercare nella libreria e annullare la registrazione del primo profilo
    Quando premo il tasto "Control+f"
    Allora il focus è sulla ricerca "Filter plugins"
    Quando attivo il pulsante "Add harness"
    Allora vedo il dialogo "Add a harness"
    E vedo il titolo "Harness details"
    Quando attivo il pulsante "Cancel"
    Allora il dialogo "Add a harness" è chiuso
    E vedo il testo "First, add a harness"

  Scenario: M-401 Ritrovare la sorgente dopo avere scelto di continuare la modifica
    Quando attivo il pulsante "Add plugin"
    Allora vedo il pulsante "Check source" disabilitato
    Quando scrivo "D:\QA\solo locale" nel campo "Source"
    E attivo il pulsante "Cancel"
    Allora vedo il dialogo "Discard changes to the new plugin?"
    Quando attivo il pulsante "Keep editing"
    Allora il campo "Source" contiene "D:\QA\solo locale"
    Quando attivo il pulsante "Cancel"
    E attivo il pulsante "Discard changes"
    Allora il dialogo "Discard changes to the new plugin?" è chiuso
    E vedo il testo "First, add a harness"

  Scenario: M-402 Iniziare dai flussi quando non ci sono ancora profili
    Quando attivo il pulsante "Workflows"
    Allora vedo il testo "First, add a harness"
    Quando attivo il pulsante "Add harness"
    Allora vedo il dialogo "Add a harness"
    Quando attivo il pulsante "Cancel"
    Allora vedo il titolo "Workflows"

  Schema dello scenario: M-403 Rimuovere il filtro <tipo> dalla cronologia vuota
    Quando attivo il pulsante "Activity"
    E attivo il pulsante "<tipo>"
    Allora è selezionato il pulsante "<tipo>"
    E vedo il testo "Nothing here"
    Quando attivo il pulsante "Show all"
    Allora è selezionato il pulsante "All"
    E vedo il testo "Nothing yet"

    Esempi:
      | tipo     |
      | Problems |
      | AI runs  |
      | Sync     |

  Scenario: M-404 Aprire le preferenze di simulazione da Projects
    Quando attivo il pulsante "Projects"
    E attivo il pulsante "AI settings"
    Allora vedo il dialogo "Settings"
    E vedo il titolo "AI"
    E vedo il testo "Simulation budget"
    Quando premo il tasto "Escape"
    Allora vedo il titolo "Projects"
    E vedo il pulsante "Open project file…" abilitato
