# language: it
@comune @fresh
Funzionalità: Inventario degli harness e scansione

  Contesto:
    Dato Mukade aperto
    E apro la sezione "Harnesses"
    E attivo il pulsante "All copies"
    E svuoto la ricerca "Filter the harnesses and their copies"

  Schema dello scenario: M-300 Cambiare raggruppamento verso <sezione>
    Quando attivo il pulsante "<sezione>"
    Allora vedo il titolo "<sezione>"
    E vedo il pulsante "Scan" abilitato

    Esempi:
      | sezione    |
      | Portable   |
      | By harness |

  Scenario: M-301 Azzerare un filtro senza risultati dalla vista per harness
    Quando attivo il pulsante "By harness"
    E cerco la frase "zzqxv9403" in "Filter the harnesses and their copies"
    Allora vedo il testo "No harness matches"
    Quando attivo il pulsante "Show all harnesses"
    Allora la ricerca "Filter the harnesses and their copies" contiene ""
    E vedo il titolo "By harness"

  Scenario: M-302 Distinguere scansione globale e mirata senza leggere il computer
    Quando attivo il pulsante "Scan"
    Allora il menu propone "This computer"
    E il menu propone "A folder…"
    Quando premo il tasto "Escape"
    Allora vedo il pulsante "Scan" abilitato
    E vedo il titolo "All copies"

  Scenario: M-303 Aprire e chiudere l'avvio rapido conservando il filtro
    Dato il requisito di versione per Quick launch
    Quando cerco la frase "zzqxv9403" in "Filter the harnesses and their copies"
    Allora vedo il testo "No copies match"
    Quando premo il tasto "Control+Shift+n"
    Allora vedo il dialogo "Quick launch"
    E il focus è sulla ricerca "Working folder"
    E è selezionato il pulsante "Focus"
    Quando premo il tasto "Control+m"
    Allora è selezionato il pulsante "Matrix"
    Quando attivo il pulsante "Focus"
    E attivo il pulsante "Cancel"
    Allora il dialogo "Quick launch" è chiuso
    E vedo la pagina "Harnesses"
    E vedo il testo "No copies match"
