# language: it
@comune @fresh
Funzionalità: Consultazione locale e recupero dopo una ricerca vuota

  Contesto:
    Dato Mukade aperto
    E apro la sezione "Sessions"

  Scenario: M-020 Cronologia di due guide e ritorno alla pagina iniziale
    Quando premo il tasto "F1"
    E svuoto la ricerca "Search all guides"
    E apro la voce "Desktop guide" nell'indice
    E apro la voce "Configuration" nell'indice
    Allora la voce "Configuration" è selezionata nell'indice
    Quando attivo il pulsante "Back"
    Allora la voce "Desktop guide" è selezionata nell'indice
    Quando attivo il pulsante "Forward"
    Allora la voce "Configuration" è selezionata nell'indice
    Quando attivo il pulsante "Help home"
    Allora la voce "Using Mukade" è selezionata nell'indice
    Quando premo il tasto "F1"
    Allora vedo la pagina "Sessions"

  Scenario: M-021 Recuperare l'indice dopo una frase assente
    Quando attivo il pulsante "Help"
    E cerco la frase "zzqxv9403" in "Search all guides"
    Allora vedo il testo "No results"
    Quando svuoto la ricerca "Search all guides"
    E apro la voce "Desktop guide" nell'indice
    Allora la voce "Desktop guide" è selezionata nell'indice
    Quando premo il tasto "F1"
    Allora vedo la pagina "Sessions"

  Schema dello scenario: M-022 Isolare l'ambito <gruppo> nella ricerca globale
    Quando attivo il pulsante "Search everything"
    E attivo il pulsante "<gruppo>"
    E cerco la frase "zzqxv9403" in "Search everything"
    Allora è selezionato il pulsante "<gruppo>"
    E la ricerca globale non ha risultati
    Quando svuoto la ricerca "Search everything"
    Allora vedo il testo "Search by meaning or keywords. Use double quotes for a phrase."
    Quando premo il tasto "Escape"
    Allora il dialogo "Search everything" è chiuso

    Esempi:
      | gruppo   |
      | Sessions |
      | Help     |
