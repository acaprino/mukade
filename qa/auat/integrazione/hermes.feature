# language: it
@vago @harnesses @hermes
Funzionalità: Disinstallare Hermes da Harnesses con Vago e un programma di prova locale

  Contesto:
    Dato la copia di sistema Hermes di prova trovata da Vago in una Home isolata
    Quando attivo il pulsante "Uninstall…"
    E attivo il pulsante "Preview changes"
    Allora il piano indica il programma e il profilo Hermes di prova
    E il pulsante di conferma è disponibile ma il disinstallatore non è partito

  Scenario: M-570 Annullare la proposta senza interpellare il disinstallatore
    Quando attivo il pulsante "Cancel"
    Allora il dialogo "Uninstall · Hermes Agent" è chiuso
    E il programma è ancora presente senza richieste di disinstallazione né voci in History
    E i file sintetici di Hermes sono identici a quelli iniziali

  Scenario: M-571 Confermare una volta e conservare i dati senza un secondo prompt
    Quando attivo il pulsante "Uninstall Hermes Agent"
    Allora il dialogo "Uninstall · Hermes Agent" è chiuso
    E Vago ha eseguito una sola volta "uninstall --yes" nella Home scelta
    E il programma è assente dal disco e la riga Hermes indica "Home only"
    E History registra una sola operazione completata
    E i file sintetici di Hermes sono identici a quelli iniziali

  Scenario: M-572 Rifiutare il falso successo di un disinstallatore che lascia il programma
    Dato il disinstallatore di prova termina con codice zero lasciando il programma
    Quando attivo il pulsante "Uninstall Hermes Agent"
    Allora il dialogo contiene "Operation could not be completed"
    E il dialogo contiene "The selected program is still present"
    E vedo il pulsante "Preview changes" abilitato
    E Vago ha eseguito una sola volta "uninstall --yes" nella Home scelta
    E il programma è presente e History registra un fallimento senza completamento
    E i file sintetici di Hermes sono identici a quelli iniziali

  Scenario: M-573 Rifiutare una conferma se cambia il programma dopo l'anteprima
    Dato una nuova versione del programma di prova al posto di quella del piano
    Quando attivo il pulsante "Uninstall Hermes Agent"
    Allora il dialogo contiene "This plan changed"
    E vedo il pulsante "Preview changes" abilitato
    E il programma è ancora presente senza richieste di disinstallazione né voci in History
    E i file sintetici di Hermes sono identici a quelli iniziali
