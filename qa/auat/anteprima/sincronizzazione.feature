# language: it
@anteprima
Funzionalità: Dalla sorgente al profilo Pi e alle istruzioni native simulate

  Contesto:
    Dato il registro contiene soltanto il profilo Pi
    E attivo il pulsante "Add plugin"
    E scrivo "/example/qa" nel campo "Source"
    E scrivo "Orari" nel campo "Name"
    E seleziono la casella "Pi"
    E attivo il pulsante "Add plugin"
    E attivo il pulsante "Check now"

  Scenario: M-560 Annullare la revisione e applicare una volta la stessa installazione
    Quando attivo il pulsante "Review"
    Allora vedo il dialogo "Review changes"
    E il dialogo contiene "Orari"
    E il dialogo contiene "/example/.pi/agent"
    Quando attivo il pulsante "Cancel"
    Allora vedo il pulsante "Install 1.0 · Orari on Pi" abilitato
    Quando attivo il pulsante "Review"
    E attivo il pulsante "Apply 1 change"
    Allora vedo il testo "In sync"
    Quando attivo il pulsante "Check now"
    Allora vedo il testo "In sync"
    E vedo il pulsante "Check Orari for updates" abilitato

  Scenario: M-561 Personalizzare una proposta locale e ritrovarla dopo l'approvazione
    Quando attivo il pulsante "Apply all 1 change"
    E attivo il pulsante "Workflows"
    E attivo il pulsante "Configure…"
    E attivo il pulsante "Use 1 suggested goals"
    E scrivo "Organizza i turni" nel campo "When the user wants to"
    E scrivo "ferie" nel campo "Skip when"
    E scrivo "turni" nel campo "Optional shortcut"
    E attivo il pulsante "Preview instructions"
    Allora vedo il dialogo "Review instructions · Pi"
    Quando attivo il pulsante "Back"
    Allora il campo "Skip when" contiene "ferie"
    Quando attivo il pulsante "Preview instructions"
    E attivo il pulsante "Approve and save"
    E attivo il pulsante "Refresh"
    Allora vedo il testo "Organizza i turni"
    E vedo il testo "1 active · 0 paused"
