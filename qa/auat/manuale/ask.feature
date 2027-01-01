# language: it
@manuale @ask @privacy
Funzionalità: Consultare una sessione con consenso per ogni invio

  Contesto:
    Dato una sessione sintetica con dieci turni numerati da T01 a T10
    E un simulatore locale che registra il testo inviato e il numero di richieste
    E nessuna credenziale reale né accesso a provider esterni

  Scenario: M-660 Ripetere il rilevamento dei programmi compatibili
    Dato nessun programma con supporto Ask disponibile
    Quando apro Ask
    Allora leggo "No compatible harness found" e vedo Check again
    Quando rendo disponibile Pi nel profilo e scelgo Check again
    Allora Answer with offre Pi e il compositore si attiva
    E non è ancora partita alcuna domanda

  @rapida
  Schema dello scenario: M-661 Ispezionare il testo effettivo con <client> e <turni> turni
    Dato <client> configurato sul simulatore e blocchi con marcatori distinti per tipo
    Quando scelgo <client> in Answer with e gli ultimi <turni> in Session context
    E scrivo "Qual è l'ultimo turno?" e apro Review question
    E espando Exact text to send
    Allora il primo turno incluso è <primo> e l'ultimo è T10
    E sono esclusi i marcatori di chiamate, risultati, allegati, ragionamento e Raw
    E il dialogo segnala conservazione e possibili costi prima dell'invio
    Quando registro il testo visibile e scelgo Send once
    Allora il simulatore riceve una sola domanda con quell'estratto e senza strumenti utilizzabili
    E la risposta riporta il modello simulato
    E il file originale resta invariato e nell'elenco non rimane una sessione Ask

    Esempi:
      | client      | turni | primo |
      | Claude Code | 1     | T10   |
      | OpenCode    | 2     | T09   |
      | Pi          | 5     | T06   |
      | Claude Code | 10    | T01   |

  Scenario: M-662 La revisione congela l'estratto live
    Dato la revisione aperta sulla domanda "Cosa manca?" fino a T10
    Quando il client aggiunge T11 al file
    E torno a leggere Exact text to send
    Allora T11 è assente dal testo già preparato
    Quando scelgo Edit question e torno alla conversazione aggiornata
    E riapro Ask e la revisione
    Allora la bozza contiene ancora "Cosa manca?" e l'estratto può includere T11
    E il simulatore non ha ricevuto richieste

  Scenario: M-663 Limitare il testo senza troncare un carattere composto da due unità UTF-16
    Dato l'ultima risposta di oltre 16000 unità UTF-16 con emoji sul confine e marcatore finale FINE
    Quando apro la revisione e copio solo la parte di estratto fra istruzione e domanda
    Allora quella parte non supera 16000 unità UTF-16 inclusi ruoli e separatori interni
    E l'inizio tagliato è indicato da un'ellissi
    E FINE è leggibile e non compaiono surrogati isolati

  Scenario: M-664 Impedire testo vuoto o troppo lungo
    Quando inserisco solo spazi nel compositore
    Allora non riesco ad aprire una revisione
    Quando incollo 4001 lettere e provo a inviare
    Allora non arriva al simulatore una domanda oltre 4000 caratteri
    Quando sostituisco il testo con 4000 lettere e apro la revisione
    Allora la domanda è integra e posso annullarla senza alcun invio

  Scenario: M-665 Usare la domanda precedente solo sullo stesso agente
    Dato una risposta di Claude Code con marcatore iniziale PONTE e coda oltre 4000 caratteri
    Quando preparo un seguito con lo stesso agente
    Allora l'anteprima contiene domanda precedente e PONTE senza la coda eccedente
    Quando scelgo Edit question, cambio in Pi e riapro la revisione
    Allora la domanda corrente è presente senza il blocco della risposta precedente
    E nessuno dei due passaggi ha prodotto un secondo invio

  Schema dello scenario: M-666 Suggerimento <azione> e isolamento della bozza
    Dato Ask aperto senza messaggi
    Quando scelgo "<azione>"
    Allora viene preparata una domanda pertinente a <tema>
    E il simulatore non riceve richieste prima di Send once
    Quando torno alla bozza e apro Ask sulla seconda sessione sintetica
    Allora la bozza della prima sessione non compare nella seconda

    Esempi:
      | azione               | tema                 |
      | Draft a handoff note | nota di consegna     |
      | Which tests passed?  | prove riuscite       |
      | List open questions  | questioni da chiarire |

  Scenario: M-667 Gestire errore, ritentativo e feedback
    Dato il simulatore restituisce prima testo vuoto e poi "risposta-qa"
    Quando autorizzo la domanda una volta
    Allora la risposta vuota è segnalata come errore e i selettori si riattivano
    Quando scelgo di riprovare
    Allora si riapre Review question e il conteggio è ancora uno
    Quando confermo Send once e cambio il voto da positivo a negativo
    Allora il conteggio arriva a due e il voto riguarda solo la risposta corretta
    Quando riavvio e torno in Ask
    Allora domande, risposte e voti della finestra precedente sono assenti

  Scenario: M-668 Dare visibilità ai residui temporanei
    Dato una risposta valida con indicazione di pulizia dal client di prova
    Quando autorizzo la domanda
    Allora leggo la risposta e l'avviso sui dati temporanei con il comando selezionabile
    E il comando non è stato eseguito automaticamente
    E l'avviso non appare nella seconda sessione

  Scenario: M-669 Selezione composta solo da operazioni tecniche
    Dato un estratto formato esclusivamente da strumenti e risultati
    Quando apro Ask
    Allora leggo "No prompts or answers in this excerpt" senza compositore attivo
    Quando aumento i turni fino a includere il primo prompt visibile
    Allora ricompare il compositore e nessuna operazione tecnica entra nella revisione
