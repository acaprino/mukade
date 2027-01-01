# language: it
@fresh @comune @profilo
Funzionalità: Identità, navigazione e isolamento di due conversazioni

  Contesto:
    Dato che la sessione di prova è in Overview

  Scenario: M-110 Verificare insieme titolo, cartella e identificatore dell'archivio
    Quando attivo il pulsante "Technical details 5ab1c0de"
    Allora nei dettagli leggo ID e percorso del file di prova
    E vedo il testo "D:\lavoro\prova"
    Quando attivo il pulsante "Technical details 5ab1c0de"
    Allora la sessione di prova è ancora selezionata

  Scenario: M-111 Entrare con Invio e tornare alla stessa riga con Escape
    Quando scelgo la conversazione di prova
    E premo il tasto "Enter"
    Allora vedo la risposta della conversazione di prova
    E è selezionato il pulsante "Conversation"
    Quando premo il tasto "Escape"
    Allora è selezionato il pulsante "Overview"
    E la sessione di prova è ancora selezionata

  Schema dello scenario: M-112 Da <scheda> a un'altra sessione senza trascinare lo stato privato
    Quando apro la scheda "<scheda>"
    Allora è selezionato il pulsante "<scheda>"
    Quando scelgo la seconda conversazione
    Allora è selezionato il pulsante "Conversation"
    E leggo solo la risposta della seconda conversazione

    Esempi:
      | scheda       |
      | Conversation |
      | Raw          |
      | Ask          |

  Scenario: M-113 Confrontare il primo messaggio con il record nativo
    Quando apro la scheda "Raw"
    Allora il record nativo contiene il messaggio iniziale di prova
    Quando premo il tasto "Escape"
    Allora è selezionato il pulsante "Conversation"
    E vedo la risposta della conversazione di prova

  Scenario: M-114 Scorrere le due righe con J e K e mantenere Overview
    Quando scelgo la conversazione di prova
    E premo il tasto "j"
    Allora vedo il titolo "Inventario biciclette"
    E è selezionato il pulsante "Overview"
    Quando premo il tasto "k"
    Allora la sessione di prova è ancora selezionata
    E vedo il titolo "Sistemare il modulo degli orari"

  Scenario: M-115 Ripristinare la lista dopo una frase assente
    Quando cerco la frase "zzqxv9403" in "Filter sessions"
    Allora il filtro non lascia alcuna riga
    Quando svuoto la ricerca "Filter sessions"
    Allora le due conversazioni di prova sono visibili

  Schema dello scenario: M-116 Ricerca letterale per <dato> e ritorno da un'altra vista
    Quando cerco la frase "<valore>" in "Filter sessions"
    Allora resta solo la conversazione di prova
    Quando apro la sezione "Plugins"
    E apro la sezione "Sessions"
    Allora resta solo la conversazione di prova
    Quando svuoto la ricerca "Filter sessions"
    Allora le due conversazioni di prova sono visibili

    Esempi:
      | dato   | valore                               |
      | titolo | MODULO DEGLI ORARI                   |
      | id     | 5ab1c0de-0000-4000-8000-0000000000a1 |

  Scenario: M-117 Aprire un risultato globale a partire da un'altra sezione
    Quando apro la sezione "Harnesses"
    E premo il tasto "Control+Shift+f"
    E attivo il pulsante "Sessions"
    E cerco la frase "Sistemare il modulo degli orari" in "Search everything"
    Allora il risultato globale corrisponde alla sessione di prova
    Quando premo il tasto "Enter"
    Allora il dialogo "Search everything" è chiuso
    E vedo la pagina "Sessions"
    E la sessione di prova è ancora selezionata

  Scenario: M-118 Contare le corrispondenze e azzerare la ricerca senza chiudere il lettore
    Quando apro la scheda "Conversation"
    E cerco la frase "orari" in "Search loaded turns"
    Allora vedo il testo "1/2"
    Quando premo il tasto "Enter"
    Allora vedo il testo "2/2"
    Quando premo il tasto "Shift+Enter"
    Allora vedo il testo "1/2"
    Quando premo il tasto "Escape"
    Allora la ricerca "Search loaded turns" contiene ""
    E è selezionato il pulsante "Conversation"

  Scenario: M-119 Non navigare fra risultati inesistenti
    Quando apro la scheda "Conversation"
    E cerco la frase "zzqxv9403" in "Search loaded turns"
    Allora vedo il testo "No matches"
    E vedo il pulsante "Previous match" disabilitato
    E vedo il pulsante "Next match" disabilitato
    Quando svuoto la ricerca "Search loaded turns"
    Allora vedo la risposta della conversazione di prova

  Scenario: M-120 Alternare tutti i turni e gli ultimi cinquanta
    Quando apro la scheda "Conversation"
    E attivo il pulsante "Last 50 turns"
    E premo il tasto "t"
    Allora è selezionato il pulsante "All"
    E vedo la risposta della conversazione di prova
    Quando premo il tasto "t"
    Allora è selezionato il pulsante "Last 50 turns"
    E la sessione di prova è ancora selezionata
