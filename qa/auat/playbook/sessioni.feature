# language: it
Funzionalità: Conversazioni

  Contesto:
    Dato l'elenco delle conversazioni aperto e senza filtri

  @comune @profilo
  Scenario: M-101 Aprire una conversazione di Claude Code
    Quando scelgo la conversazione di prova
    E apro la scheda "Conversation"
    Allora vedo la risposta della conversazione di prova

  @comune @profilo
  Scenario: M-102 Filtrare l'elenco per titolo, poi per un testo che non c'è
    Quando cerco la frase "orari" in "Filter sessions"
    Allora resta solo la conversazione di prova
    Quando cerco la frase "zzqxv" in "Filter sessions"
    Allora il filtro non lascia alcuna riga

  @fresh
  Scenario: M-103 Aprire «Scan folder…» e annullare la scelta della cartella
    Quando scelgo "Scan folder…" dal menu per aggiungere conversazioni
    Allora si apre la finestra di Windows per scegliere una cartella
    Quando premo Annulla nella finestra di Windows
    Allora la finestra di Windows si chiude
    E Mukade risponde ancora quando scelgo la conversazione di prova
