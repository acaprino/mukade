# language: it
Funzionalità: Aggiungere alla lista i plugin già installati in Codex

  Contesto:
    Dato un profilo di prova con 29 plugin in lista e 4 harness
    Quando apro la sezione "Plugins"
    Allora vedo i cinque plugin installati in Codex ancora fuori lista

  Scenario: M-405 Aggiungere pdf e ritrovarlo dopo il riavvio
    Quando scelgo "Add to my list" per "pdf"
    Allora "pdf" compare una sola volta nella mia lista su Codex
    Quando chiudo Mukade, senza lasciare processi, e lo riapro
    E apro la sezione "Plugins"
    Allora "pdf" compare una sola volta nella mia lista su Codex
    E restano quattro plugin fuori lista

  @once
  Scenario: M-406 Aggiungere cinque plugin consecutivi senza attese tra i clic
    Dato che Codex tarda a rispondere a una nuova scansione
    Quando aggiungo in successione "pdf, documents, spreadsheets, presentations, template-creator"
    Allora ogni aggiunta si completa entro 2 secondi
    E tutti e cinque compaiono una sola volta nella mia lista su Codex
    E non resta nessun plugin fuori lista
    E Codex non ha ricevuto una nuova richiesta di scansione

  @once
  Scenario: M-407 Aggiungere pdf senza aspettare una nuova scansione di Codex
    Dato che Codex tarda a rispondere a una nuova scansione
    Quando scelgo "Add to my list" per "pdf"
    Allora entro 2 secondi vedo "pdf" in lista e posso aggiungere "documents"
    E Codex non ha ricevuto una nuova richiesta di scansione

  @once
  Scenario: M-408 Filtrare la lista mentre la sincronizzazione automatica aspetta Codex
    Dato che Codex tarda a rispondere a una nuova scansione
    Quando attivo la sincronizzazione automatica
    E filtro i plugin per "prova-29" mentre Codex sta ancora lavorando
    Allora entro 1 secondo vedo solo "prova-29" prima che Codex risponda
    E la sincronizzazione termina quando Codex risponde

  @once
  Scenario: M-409 Aggiungere pdf mentre la sincronizzazione automatica occupa il registro
    Dato che Codex tarda a rispondere a una nuova scansione
    Quando attivo la sincronizzazione automatica
    E chiedo di aggiungere "pdf" prima della risposta di Codex
    Allora la sincronizzazione termina quando Codex risponde
    E "pdf" compare una sola volta nella mia lista su Codex
    E restano quattro plugin fuori lista
    E non vedo errori di blocco del registro o di attesa della CLI
