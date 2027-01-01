# language: it
Funzionalità: Finestra, manuale e tema

  Contesto:
    Dato Mukade aperto

  @comune
  Schema dello scenario: M-001 Aprire la sezione <sezione> dalla barra del titolo
    Quando apro la sezione "<sezione>"
    Allora vedo la pagina "<sezione>"
    Esempi:
      | sezione   |
      | Chat      |
      | Harnesses |
      | Plugins   |
      | Sessions  |

  @comune
  Scenario: M-002 Aprire il manuale con F1 senza rete, cercare e tornare indietro
    Quando apro la sezione "Harnesses"
    E premo il tasto "F1"
    Allora vedo la pagina "Help"
    Quando cerco "permissions" nel manuale
    Allora il manuale mostra risultati su "permission"
    Quando premo il tasto "F1"
    Allora vedo la pagina "Harnesses"

  Scenario: M-003 Cambiare tema dalla barra del titolo e ritrovarlo dopo un riavvio
    Quando cambio tema dalla barra del titolo
    Allora il tema è diverso da prima
    Quando chiudo Mukade, senza lasciare processi, e lo riapro
    Allora il tema è quello scelto
