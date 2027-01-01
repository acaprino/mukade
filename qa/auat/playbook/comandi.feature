# language: it
@comune @fresh
Funzionalità: Comandi contestuali, tastiera e preferenze

  Contesto:
    Dato Mukade aperto
    E apro la sezione "Sessions"

  Schema dello scenario: M-010 Andata e ritorno con <tasto>
    Quando premo il tasto "<tasto>"
    Allora vedo la pagina "<pagina>"
    Quando premo il tasto "<tasto>"
    Allora vedo la pagina "Sessions"

    Esempi:
      | tasto | pagina    |
      | c     | Chat      |
      | m     | Harnesses |

  Schema dello scenario: M-011 La palette apre direttamente <pagina> nei plugin
    Quando premo il tasto "Control+k"
    E scelgo il comando "Go to plugin <comando>"
    Allora vedo la pagina "Plugins"
    E vedo il titolo "<pagina>"

    Esempi:
      | comando   | pagina    |
      | library   | Library   |
      | projects  | Projects  |
      | workflows | Workflows |
      | activity  | Activity  |

  Schema dello scenario: M-012 Ctrl+F raggiunge la ricerca visibile in <pagina>
    Quando apro la sezione "<pagina>"
    E premo il tasto "Control+f"
    Allora il focus è sulla ricerca "<campo>"

    Esempi:
      | pagina    | campo                                 |
      | Harnesses | Filter the harnesses and their copies |
      | Sessions  | Filter sessions                       |

  Scenario: M-013 Un campo di ricerca trattiene i tasti delle viste
    Quando premo il tasto "Control+f"
    E premo il tasto "c"
    E premo il tasto "m"
    Allora la ricerca "Filter sessions" contiene "cm"
    E vedo la pagina "Sessions"
    Quando svuoto la ricerca "Filter sessions"
    E premo il tasto "Escape"
    E premo il tasto "m"
    Allora vedo la pagina "Harnesses"

  Scenario: M-014 Le preferenze si chiudono sulla vista da cui sono state aperte
    Quando apro la sezione "Harnesses"
    E premo il tasto "Control+,"
    Allora vedo il dialogo "Settings"
    E vedo il titolo "Appearance"
    E vedo il titolo "Motion"
    E vedo il titolo "Sound"
    E vedo il titolo "About Mukade"
    Quando premo il tasto "Escape"
    Allora il dialogo "Settings" è chiuso
    E vedo la pagina "Harnesses"

  Scenario: M-015 Passare dalle preferenze ai comandi senza sovrapporre due dialoghi
    Quando attivo il pulsante "Settings"
    E attivo il pulsante "Open the commands"
    Allora vedo il dialogo "Type a command"
    E il dialogo "Settings" è chiuso
    Quando scelgo il comando "Go to Chat"
    Allora vedo la pagina "Chat"

  Scenario: M-016 Escape chiude la ricerca globale prima di cambiare vista
    Quando apro la sezione "Plugins"
    E premo il tasto "Control+Shift+f"
    Allora vedo il dialogo "Search everything"
    Quando premo il tasto "Escape"
    Allora il dialogo "Search everything" è chiuso
    E vedo la pagina "Plugins"
