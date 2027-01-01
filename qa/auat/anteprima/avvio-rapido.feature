# language: it
@anteprima @harnesses
Funzionalità: Avviare un harness in una cartella dalla tastiera

  Contesto:
    Dato la sessione live con due subagenti e un fork

  Schema dello scenario: M-580 Aprire <copia> con <tasto> senza opzioni predefinite
    Quando premo <tasto> per il comando "<id>"
    Allora vedo il dialogo "Quick launch"
    E l'installazione di avvio è "<copia>"
    E è selezionato il pulsante "This harness"
    E la riga di avvio è "<riga>"
    Quando premo il tasto "Escape"
    Allora il dialogo "Quick launch" è chiuso
    E vedo la pagina "Sessions"

    Esempi:
      | tasto | id                            | copia                     | riga     |
      | Alt+1 | quick-launch-claude_code      | Claude Code · System      | claude   |
      | Alt+2 | quick-launch-codex            | Codex · System            | codex    |
      | Alt+3 | quick-launch-opencode         | OpenCode · System         | opencode |
      | Alt+4 | quick-launch-pi               | Pi · System               | pi       |
      | Alt+5 | quick-launch-hermes           | Hermes · hermes-box       | hermes   |
      | Alt+6 | quick-launch-deepseek_harness | DeepSeek Harness · System | dsh web  |
      | Alt+7 | quick-launch-antigravity      | Antigravity CLI · System  | agy      |

  Scenario: M-581 Passare dalle recenti di Codex alle recenti globali e scegliere una cartella
    Quando premo il tasto "Alt+2"
    Allora la cartella di avvio è "C:\Users\dev\Documents\ChatGPT\Daodan"
    Quando cerco "site" nelle cartelle recenti
    Allora vedo il testo "No match. Choose Path to enter a folder."
    E vedo il pulsante "Launch" disabilitato
    Quando premo il tasto "Escape"
    Allora la ricerca "Working folder" contiene ""
    Quando attivo il pulsante "All recent"
    Allora la cartella di avvio è "C:\work\mukade"
    Quando cerco "site" nelle cartelle recenti
    Allora l'unica cartella proposta è "C:\work\site"
    E la cartella di avvio è "C:\work\site"
    E vedo il pulsante "Launch" abilitato

  Scenario: M-582 Conservare i permessi solo per Codex e poi cancellarli
    Quando premo il tasto "Alt+2"
    E scelgo i permessi "--yolo"
    E seleziono la casella "--no-alt-screen · Keep terminal scrollback"
    Allora il dialogo contiene "Use only in a trusted folder"
    E la riga di avvio è "codex --yolo --no-alt-screen"
    Quando attivo il pulsante "Save as defaults"
    E ricarico l'anteprima
    E premo il tasto "Alt+1"
    Allora la riga di avvio è "claude"
    Quando attivo il pulsante "Cancel"
    E premo il tasto "Alt+2"
    Allora la riga di avvio è "codex --yolo --no-alt-screen"
    E il dialogo contiene "Use only in a trusted folder"
    Quando scelgo i permessi "Use CLI settings"
    E seleziono la casella "--no-alt-screen · Keep terminal scrollback"
    E attivo il pulsante "Clear defaults"
    E ricarico l'anteprima
    E premo il tasto "Alt+2"
    Allora la riga di avvio è "codex"

  Scenario: M-583 Scegliere una cartella senza cronologia e conservare il percorso dopo un rifiuto
    Quando premo il tasto "Alt+5"
    Allora vedo il pulsante "Launch" disabilitato
    Quando attivo il pulsante "Browse…"
    Allora la cartella di avvio è "D:\apps"
    Quando inserisco il percorso di avvio "D:\QA\Città & prove"
    E premo il tasto "Control+Enter"
    Allora il dialogo contiene "Opening a terminal requires the desktop app."
    E la cartella di avvio è "D:\QA\Città & prove"
    Quando attivo il pulsante "Cancel"
    E premo il tasto "Alt+5"
    Allora la cartella di avvio è ""
    E vedo il pulsante "Launch" disabilitato

  Scenario: M-584 Passare dalla scelta dei permessi alla guida dell'harness
    Quando premo il tasto "Alt+2"
    E attivo il pulsante "Launch options"
    E attivo il pulsante "Flag guide"
    Allora il dialogo "Quick launch" è chiuso
    E vedo la pagina "Help"
    E vedo il titolo "Quick launch"
    E la pagina segnala "--dangerously-bypass-approvals-and-sandbox"

  Scenario: M-585 Usare la cartella della sessione senza riprendere la conversazione
    Quando premo il tasto "Shift+s"
    Allora è selezionato il pulsante "Path"
    E la cartella di avvio è "C:\work\mukade"
    Quando attivo il pulsante "Cancel"
    Allora il dialogo "Quick launch" è chiuso
    E vedo il pulsante "Hop…" abilitato

  Scenario: M-586 Avviare una sola volta e ritrovare la nuova cartella in entrambe le cronologie
    Dato un terminale simulato che registra gli avvii
    Quando premo il tasto "Alt+2"
    E attivo il pulsante "Path"
    E inserisco il percorso di avvio "D:\QA\Città & prove"
    E scelgo i permessi "--sandbox read-only"
    E attivo il pulsante "Done"
    E attivo il pulsante "Launch"
    Allora il dialogo "Quick launch" è chiuso
    E il terminale riceve un solo avvio di Codex in "D:\QA\Città & prove" con "read-only"
    Quando premo il tasto "Control+Shift+n"
    Allora è selezionato il pulsante "All recent"
    E la cartella di avvio è "D:\QA\Città & prove"
    E la riga di avvio è "codex"
    Quando attivo il pulsante "This harness"
    Allora la cartella di avvio è "D:\QA\Città & prove"

  Scenario: M-587 Sostituire il bypass di Claude Code con la pianificazione senza salvarlo
    Quando premo il tasto "Alt+1"
    E scelgo i permessi "--dangerously-skip-permissions"
    Allora la riga di avvio è "claude --dangerously-skip-permissions"
    E il dialogo contiene "Use only in a trusted folder"
    Quando scelgo i permessi "--permission-mode plan"
    Allora la riga di avvio è "claude --permission-mode plan"
    Quando attivo il pulsante "Done"
    E attivo il pulsante "Cancel"
    E premo il tasto "Alt+1"
    Allora la riga di avvio è "claude"

  Scenario: M-588 Passare dalla matrice temporanea a Focus senza eseguire il comando
    Dato un terminale simulato che registra gli avvii
    Quando premo il tasto "Control+Shift+n"
    E tengo premuto Alt nella ricerca
    E scelgo la cella "site · OpenCode"
    E rilascio Alt
    Allora il focus è sulla ricerca "Working folder"
    E la cartella di avvio è "C:\work\site"
    E la riga di avvio è "opencode"
    E il dialogo contiene "Release notes draft"
    E il terminale non ha ricevuto avvii
    Quando premo il tasto "Control+m"
    Allora è selezionato il pulsante "Matrix"
    Quando premo il tasto "Control+m"
    Allora è selezionato il pulsante "Focus"

  Scenario: M-589 Richiamare con F2 un progetto e confermare il bypass per un solo avvio
    Quando premo il tasto "Alt+2"
    E attivo il pulsante "Path"
    E inserisco il percorso di avvio "D:\QA\Prova"
    E scelgo i permessi "--yolo"
    E attivo il pulsante "Done"
    E premo il tasto "F2"
    E attivo il pulsante "Pin F2"
    E ricarico l'anteprima
    Dato un terminale simulato che registra gli avvii
    Quando premo il tasto "Alt+1"
    E il focus è sulla ricerca "Working folder"
    E premo il tasto "F2"
    Allora la cartella di avvio è "D:\QA\Prova"
    E la riga di avvio è "codex --yolo"
    E il terminale non ha ricevuto avvii
    Quando premo il tasto "Enter"
    Allora vedo il dialogo "Confirm launch"
    E il terminale non ha ricevuto avvii
    Quando attivo il pulsante "Cancel"
    E attivo il pulsante "Launch"
    E attivo il pulsante "Launch once"
    Allora il terminale riceve un solo avvio di Codex in "D:\QA\Prova" con "yolo"

  Scenario: M-590 Cambiare destinazione e vedere il piano senza scrivere la sessione
    Quando premo il tasto "Control+Shift+n"
    E il focus è sulla ricerca "Working folder"
    E premo il tasto "Alt+3"
    Allora il dialogo contiene "Hop carries subagents to Codex"
    Quando premo il tasto "Shift+Enter"
    Allora vedo il dialogo "Hop"
    E il piano include "write 1 session into OpenCode"

  Scenario: M-591 Aprire le azioni contestuali e leggere le ultime battute
    Quando premo il tasto "Control+Shift+n"
    E il focus è sulla ricerca "Working folder"
    E premo il tasto "F1"
    Allora vedo il dialogo "Quick launch shortcuts"
    Quando attivo il pulsante "Done"
    E premo il tasto "Control+f"
    Allora il focus è sulla ricerca "Working folder"
    Quando premo il tasto "Control+p"
    Allora vedo il dialogo "Pin setup"
    Quando attivo il pulsante "Cancel"
    E premo il tasto "Control+k"
    Allora la palette propone le azioni di avvio
    Quando premo il tasto "Escape"
    E attivo il pulsante "Peek"
    Allora vedo il dialogo "Peek"
    E il dialogo contiene "Subagents now travel"

  Scenario: M-592 Riprendere una sessione precedente nella stessa cartella
    Dato un selettore di ripresa che registra la sessione scelta
    Quando premo il tasto "Alt+1"
    E il focus è sulla ricerca "Working folder"
    E attivo il pulsante "Sessions"
    E scelgo la sessione precedente "Try portable compaction"
    Allora il dialogo contiene "Try portable compaction"
    Quando premo il tasto Shift+Enter dalla ricerca di avvio
    Allora viene ripresa solo la conversazione precedente di Claude
    E il dialogo "Quick launch" è chiuso

  Scenario: M-593 Non sostituire una copia mancante con quella di sistema
    Dato un terminale simulato che registra gli avvii
    E un preset F3 di Codex con una copia assente
    Quando premo il tasto "Alt+1"
    E il focus è sulla ricerca "Working folder"
    E premo il tasto "F3"
    Allora vedo il dialogo "Pin setup"
    E il dialogo contiene "Vecchia copia"
    Quando attivo il pulsante "Unpin F3"
    Allora la riga di avvio è "claude"
    E il terminale non ha ricevuto avvii

  Scenario: M-594 Limitare il bypass di un preset al progetto a cui appartiene
    Dato un terminale simulato che registra gli avvii
    E il preset F4 di Codex con bypass e un valore predefinito di sola lettura
    Quando premo il tasto "Control+Shift+n"
    E eseguo l'azione di avvio "Codex CLI"
    Allora la riga di avvio è "codex --sandbox read-only"
    Quando premo il tasto "F4"
    Allora la riga di avvio è "codex --yolo"
    Quando eseguo l'azione di avvio "Launch a new terminal"
    Allora vedo il dialogo "Confirm launch"
    E il terminale non ha ricevuto avvii
    Quando attivo il pulsante "Cancel"
    E inserisco il percorso di avvio "D:\QA\altro progetto"
    Allora la riga di avvio è "codex --sandbox read-only"
    Quando premo il tasto "Enter"
    Allora il terminale riceve un solo avvio di Codex in "D:\QA\altro progetto" con "read-only"
