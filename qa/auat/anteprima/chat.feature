# language: it
@anteprima
Funzionalità: Scrivere, seguire e amministrare una sala locale simulata

  Contesto:
    Dato la sala hop-review aperta in lettura

  Schema dello scenario: M-500 Correggere un nome di sala con <problema>
    Quando attivo il pulsante "New room"
    E scrivo "<nome>" nel campo "Name"
    Allora vedo il pulsante "Open the room" disabilitato
    E il dialogo contiene "starting with a letter or a digit"
    Quando scrivo "turno-2_qa" nel campo "Name"
    E attivo il pulsante "Open the room"
    Allora vedo il titolo "turno-2_qa"
    E il dialogo "New room" è chiuso

    Esempi:
      | problema           | nome                                                              |
      | lettera maiuscola  | Sala                                                              |
      | prefisso vietato   | -qa                                                               |
      | spazio interno     | sala qa                                                           |
      | 65 caratteri       | 12345678901234567890123456789012345678901234567890123456789012345 |

  Schema dello scenario: M-501 Riutilizzare la sala <nome> senza creare un duplicato
    Quando premo il tasto "n"
    E scrivo "<nome>" nel campo "Name"
    Allora vedo il pulsante "Open the room" disabilitato
    Quando attivo il pulsante "<azione>"
    Allora vedo il titolo "<nome>"
    E vedo il pulsante "Launch agent" abilitato

    Esempi:
      | nome            | azione    |
      | desktop-spec    | Go to it  |
      | codex-code-mode | Reopen it |

  Schema dello scenario: M-502 Mostrare perché il nome <nome> non è disponibile
    Quando scrivo "<nome>" nel campo "Join to write, as"
    Allora vedo il testo "<motivo>"
    Quando scrivo "qa-uno" nel campo "Join to write, as"
    E attivo il pulsante "Join"
    Allora vedo il pulsante "Leave the room" abilitato
    E il campo "Message" contiene ""

    Esempi:
      | nome     | motivo                                    |
      | all      | “all” is reserved: it addresses everyone. |
      | claude-a | claude-a is taken in this room.           |

  Scenario: M-503 Conservare la bozza nella sala giusta e svuotarla solo dopo la consegna
    Quando attivo il pulsante "Join"
    E scrivo "verifica-ponti-703" nel campo "Message"
    E scelgo nella barra laterale la voce che inizia con "desktop-spec"
    Allora vedo il titolo "desktop-spec"
    Quando scelgo nella barra laterale la voce che inizia con "hop-review"
    Allora il campo "Message" contiene "verifica-ponti-703"
    Quando attivo il pulsante "Send"
    Allora il campo "Message" contiene ""
    E la cronologia della sala contiene una sola volta "verifica-ponti-703"
    Quando attivo il pulsante "Leave the room"
    Allora vedo il pulsante "Join" abilitato
    E la cronologia della sala contiene una sola volta "verifica-ponti-703"

  Scenario: M-504 Isolare una ricerca senza risultati e ripristinare il registro degli eventi
    Quando attivo il pulsante "Search and filter"
    E cerco la frase "zzqxv9403" in "Filter the messages by text"
    Allora vedo il testo "No events match"
    Quando attivo il pulsante "Clear the filter"
    Allora la cronologia della sala contiene una sola volta "Both name it."
    E la ricerca "Filter the messages by text" contiene ""

  Scenario: M-505 Attraversare Swarm e Replay con i tasti numerici
    Quando premo il tasto "3"
    Allora è selezionato il pulsante "Swarm"
    Quando premo il tasto "2"
    Allora è selezionato il pulsante "Replay"
    E vedo il pulsante "Play from here" abilitato
    Quando premo il tasto "1"
    Allora è selezionato il pulsante "Conversation"
    E la cronologia della sala contiene una sola volta "Both name it."

  Scenario: M-506 Seguire un messaggio nel replay e tornare alla conversazione
    Quando attivo il pulsante "Replay from #8"
    Allora è selezionato il pulsante "Replay"
    E vedo il pulsante "Previous event" abilitato
    E vedo il pulsante "Next event" abilitato
    Quando attivo il pulsante "Show in chat"
    Allora è selezionato il pulsante "Conversation"
    E la cronologia della sala contiene una sola volta "Both name it."

  Scenario: M-507 Chiudere e riaprire senza perdere il testo della sala
    Quando attivo il pulsante "More about the room"
    E scelgo la voce "Close the room" del menu
    Allora vedo il pulsante "Launch agent" disabilitato
    E vedo il testo "The room is closed; its history stays readable."
    E la cronologia della sala contiene una sola volta "Both name it."
    Quando attivo il pulsante "Reopen"
    Allora vedo il pulsante "Launch agent" abilitato
    E la cronologia della sala contiene una sola volta "Both name it."

  Scenario: M-508 Annullare la cancellazione di una sala chiusa
    Quando scelgo nella barra laterale la voce che inizia con "codex-code-mode"
    E attivo il pulsante "More about the room"
    E scelgo la voce "Delete the room…" del menu
    Allora vedo il dialogo "Delete codex-code-mode?"
    Quando attivo il pulsante "Cancel"
    Allora vedo il titolo "codex-code-mode"
    E vedo il pulsante "Reopen" abilitato

  Schema dello scenario: M-509 Convalidare il limite di ascolto di <secondi> secondi
    Quando attivo il pulsante "Launch agent"
    E scrivo "D:\QA\lavoro" nel campo "Folder · where the agent works"
    E imposto l'ascolto a "<secondi>" secondi
    Allora vedo il pulsante "Launch" <stato>
    Quando attivo il pulsante "Wait for an @mention"
    Allora è selezionato il pulsante "Wait for an @mention"
    Quando attivo il pulsante "Cancel"
    Allora vedo il titolo "hop-review"

    Esempi:
      | secondi | stato        |
      | -1      | disabilitato |
      | 0       | abilitato    |
      | 3600    | abilitato    |
      | 3601    | disabilitato |
      | 1.5     | disabilitato |

  Scenario: M-510 Arrestare e riavviare il servizio conservando i messaggi
    Quando attivo il pulsante "More about the room"
    E scelgo la voce "Stop the service…" del menu
    Allora vedo il dialogo "Stop the chat service?"
    Quando attivo il pulsante "Stop the service"
    Allora vedo il testo "The chat service is not running"
    Quando attivo il pulsante "Start the service"
    Allora vedo il titolo "hop-review"
    E la cronologia della sala contiene una sola volta "Both name it."
