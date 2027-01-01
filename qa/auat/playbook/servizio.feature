# language: it
@fresh @comune @profilo
Funzionalità: Chat nel profilo nuovo con servizio fermo

  Contesto:
    Dato Mukade aperto
    E apro la sezione "Chat"

  Scenario: M-320 Non comporre una sala prima dell'avvio del servizio
    Quando premo il tasto "n"
    Allora vedo il testo "The chat service is not running"
    E vedo il pulsante "Start the service" abilitato
    E vedo il pulsante "New room" disabilitato
    E il dialogo "New room" è chiuso
    Quando premo il tasto "F1"
    E premo il tasto "F1"
    Allora vedo la pagina "Chat"
    E vedo il pulsante "Start the service" abilitato
