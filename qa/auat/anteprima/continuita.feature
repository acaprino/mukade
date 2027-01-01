# language: it
@anteprima
Funzionalità: Operazioni su una sessione live nell'anteprima

  Contesto:
    Dato la sessione live con due subagenti e un fork

  Scenario: M-530 Separare fork e subagenti nel piano
    Quando attivo il pulsante "Hop…"
    Allora il piano include "write 2 subagent sessions"
    E il dialogo contiene "Try portable compaction"
    Quando attivo il pulsante "leave"
    Allora il piano esclude "write 2 subagent sessions"
    E il piano include "write 1 session into Codex"
    Quando attivo il pulsante "carry"
    Allora il piano include "Map the writers"
    E il piano include "Order of the phases"

  Scenario: M-531 Segnalare la seconda copia con l'identificatore della prima
    Quando attivo il pulsante "Hop…"
    E attivo il pulsante "Hop to Codex"
    Allora vedo il dialogo "Done"
    E il dialogo contiene "0199a7c2-4e1b-7d30-b6f4-2c8e5a90d113"
    E il dialogo contiene "reasoning dropped"
    Quando attivo il pulsante "Close"
    E attivo il pulsante "Hop…"
    E attivo il pulsante "Hop to Codex"
    Allora il dialogo contiene "A second copy"
    E il dialogo contiene "0199a7c2-0000-7000-8000-0000000000e1"

  Scenario: M-532 Correggere un rifiuto esplicito senza perdere il piano
    Quando attivo il pulsante "Hop…"
    E scrivo "?failed" nel campo "Prompt · optional, runs the destination once"
    E attivo il pulsante "Hop to Codex"
    Allora il dialogo contiene "the destination refused the session"
    Quando attivo il pulsante "Try again"
    Allora il campo "Prompt · optional, runs the destination once" contiene "?failed"
    Quando scrivo "" nel campo "Prompt · optional, runs the destination once"
    E attivo il pulsante "Hop to Codex"
    Allora vedo il dialogo "Done"
    E vedo il pulsante "Copy the manifest path" abilitato

  Scenario: M-533 Un esito ignoto blocca l'avvio di un secondo trasferimento
    Quando attivo il pulsante "Hop…"
    E scrivo "?unknown" nel campo "Prompt · optional, runs the destination once"
    E attivo il pulsante "Hop to Codex"
    Allora vedo il dialogo "Write outcome unknown"
    E il dialogo contiene "Check Codex"
    Quando attivo il pulsante "Check later"
    E attivo il pulsante "Hop…"
    Allora vedo il dialogo "Write outcome unknown"
    E vedo il pulsante "I checked the destination" abilitato

  Scenario: M-534 Esportare e ritrovare lo stesso documento nel modulo Import
    Quando attivo il pulsante "More about the session"
    E scelgo la voce "Export" del menu
    Allora vedo il dialogo "Exported"
    E vedo il testo "42"
    Quando attivo il pulsante "Import it…"
    Allora il campo "Document" contiene "C:\work\mukade\mukade-data\exports\claude_code-5f2c9a1e-8b47-4d02-9c3e-71a0de4416f2.json"
    Quando attivo il pulsante "Import"
    Allora vedo il dialogo "Done"
    E vedo il pulsante "Show in sessions" abilitato

  Scenario: M-535 Modificare la domanda dopo la revisione, poi inviare una sola volta
    Quando apro la scheda "Ask"
    E scrivo "Quali test?" nel campo "Message"
    E attivo il pulsante "Send"
    Allora vedo il dialogo "Review question"
    E il dialogo contiene "Quali test?"
    Quando attivo il pulsante "Edit question"
    Allora il dialogo "Review question" è chiuso
    E il campo "Message" contiene "Quali test?"
    Quando scrivo "Quali test mancano?" nel campo "Message"
    E attivo il pulsante "Send"
    Allora il dialogo contiene "Quali test mancano?"
    Quando attivo il pulsante "Send once"
    Allora il dialogo "Review question" è chiuso
    E il registro di Ask contiene solo la domanda corretta e una risposta simulata
    E il campo "Message" contiene ""

  Scenario: M-536 Limitare la ripresa di una sessione ospitata alla nota di consegna
    Quando scelgo nella barra laterale la voce che inizia con "Codex"
    Allora la pagina segnala "Hosted by ChatGPT"
    E vedo il pulsante "Resume" disabilitato
    E vedo il pulsante "Conversation" disabilitato
    Quando attivo il pulsante "Start in…"
    Allora vedo il dialogo "Start in…"
    E il dialogo contiene "stack-analyser"
    Quando attivo il pulsante "Cancel"
    Allora vedo il titolo "Capire lo stack di Daodan"

  Scenario: M-537 Recuperare la lettura dopo un archivio occupato
    Quando scelgo nella barra laterale la voce che inizia con "Hermes"
    Allora la pagina segnala "state.db: database is locked"
    E vedo il pulsante "Read the stores again" abilitato
    Quando scelgo nella barra laterale la voce che inizia con "Pi"
    Allora vedo il titolo "Pi compaction check"
    E vedo il pulsante "Conversation" abilitato

  Scenario: M-538 Tenere la posizione fra ricerca dei turni recenti e cronologia intera
    Quando apro la scheda "Conversation"
    Allora vedo il testo "3 earlier turns not shown"
    Quando cerco la frase "child lines" in "Search loaded turns"
    Allora vedo il testo "1/1"
    Quando attivo il pulsante "All"
    Allora è selezionato il pulsante "All"
    E vedo il testo "1/1"
    Quando apro la scheda "Overview"
    E apro la scheda "Conversation"
    Allora vedo il testo "1/1"

  Scenario: M-539 Mostrare il nome dell'agente e poi risalire al padre
    Quando premo il tasto "ArrowDown"
    Allora vedo il titolo "Map the writers"
    E vedo il titolo "Lineage"
    Quando premo il tasto "ArrowUp"
    Allora vedo il titolo "Hop carries subagents to Codex"
    E vedo il testo "3 (2 subagents, 1 fork)"
