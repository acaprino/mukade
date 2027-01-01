# language: it
@anteprima
Funzionalità: Adattamento della finestra e indisponibilità dei servizi

  Scenario: M-550 Ripartire su una nuova porta quando quella della chat è occupata
    Dato l'anteprima con il guasto "port-taken"
    Quando apro la sezione "Chat"
    E attivo il pulsante "Start the service"
    Allora la pagina segnala "Another program uses the chat service’s port"
    Quando attivo il pulsante "Start on a new port"
    Allora vedo il titolo "hop-review"
    E vedo il pulsante "New room" abilitato

  Schema dello scenario: M-551 Aprire Help con il programma principale assente in <area>
    Dato l'anteprima con il guasto "no-cli"
    Quando apro la sezione "<area>"
    Allora la pagina segnala "Mukade's command line is not available"
    E vedo il pulsante "Retry" abilitato
    Quando premo il tasto "F1"
    Allora vedo la pagina "Help"
    E vedo il testo "Offline"

    Esempi:
      | area     |
      | Sessions |
      | Plugins  |
      | Chat     |

  Scenario: M-552 Vago resta consultabile senza il programma principale
    Dato l'anteprima con il guasto "no-cli"
    Quando apro la sezione "Harnesses"
    Allora il registro elenca la copia "claude-lab"
    E la pagina segnala "Mukade's command line is not available"

  Schema dello scenario: M-553 Ridimensionare <area> senza perdere l'accesso alla vista
    Dato l'anteprima nella sezione "<area>"
    Quando riduco la finestra a 480 per 800
    Allora vedo la pagina "<area>"
    E la pagina non scorre orizzontalmente
    Quando riduco la finestra a 1440 per 900
    Allora vedo la pagina "<area>"
    E vedo il pulsante "Settings" abilitato

    Esempi:
      | area      |
      | Sessions  |
      | Harnesses |
      | Chat      |
      | Plugins   |

  Scenario: M-554 Filtrare e riconoscere una copia mancante e un marcatore rotto
    Dato l'anteprima nella sezione "Harnesses"
    Quando scelgo nella barra laterale la voce che inizia con "Needs attention"
    Allora il registro elenca la copia "codex-old"
    E il registro elenca la copia "agent-x"
    Quando filtro le copie per "claude-lab"
    Allora vedo il testo "No copies match"
    Quando attivo il pulsante "Portable"
    Allora il registro elenca la copia "claude-lab"

  Scenario: M-555 Aggiungere un plugin alla lista Pi e ritrovarlo dopo un filtro negativo
    Dato il registro contiene soltanto il profilo Pi
    Quando attivo il pulsante "Add plugin"
    E scrivo "/example/qa" nel campo "Source"
    E scrivo "Orari" nel campo "Name"
    E seleziono la casella "Pi"
    E attivo il pulsante "Add plugin"
    Allora vedo il pulsante "Orari" abilitato
    Quando filtro i plugin per "nessuno033"
    Allora vedo il testo "No matching plugins"
    Quando attivo il pulsante "Show all plugins"
    Allora vedo il pulsante "Orari" abilitato
    E la ricerca "Filter plugins" contiene ""
