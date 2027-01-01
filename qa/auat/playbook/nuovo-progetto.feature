# language: it
@comune @fresh
Funzionalità: Validazioni locali prima di avviare un progetto a pagamento

  Contesto:
    Dato Mukade aperto
    E apro la sezione "Plugins"
    E attivo il pulsante "Projects"
    E attivo il pulsante "New project…"

  Scenario: M-410 Derivare l'identificatore una volta e rispettare la correzione manuale
    Quando scrivo "Caffè e tè!" nel campo "Name"
    Allora il campo "Plugin id" contiene "caffe-e-te"
    Quando scrivo "miscela-2" nel campo "Plugin id"
    E scrivo "Tè verde" nel campo "Name"
    Allora il campo "Plugin id" contiene "miscela-2"
    Quando attivo il pulsante "Cancel"
    E attivo il pulsante "New project…"
    Allora il campo "Name" contiene ""
    E il campo "Plugin id" contiene ""
    Quando attivo il pulsante "Cancel"
    Allora il dialogo "New project" è chiuso

  Schema dello scenario: M-411 Rifiuto locale di <campo> con valore <valore>
    Quando scrivo "<valore>" nel campo "<campo>"
    E premo il tasto "Tab"
    Allora vedo il testo "<errore>"
    Quando attivo il pulsante "Cancel"
    Allora vedo il testo "No plugin projects yet"

    Esempi:
      | campo                | valore     | errore                                                                         |
      | Save in folder       | relativo   | Choose the folder with its full path                                           |
      | Plugin id            | bad--id    | The plugin id is lowercase letters and digits joined by dashes, such as my-plugin |
      | Maximum budget (USD) | 0          | The AI budget must be above 0 and at most 100 USD                              |
      | Maximum budget (USD) | 100.01     | The AI budget must be above 0 and at most 100 USD                              |
      | Maximum budget (USD) | 1e2        | The AI budget must be above 0 and at most 100 USD                              |

  Schema dello scenario: M-412 Mostrare sul pulsante il limite di <costo> dollari
    Quando scrivo "<costo>" nel campo "Maximum budget (USD)"
    Allora vedo il pulsante "Create project · up to $<costo>" abilitato
    Quando attivo il pulsante "Cancel"
    Allora vedo il titolo "Projects"

    Esempi:
      | costo |
      | 0.01  |
      | 100   |
