# language: it
@manuale @hop @scrittura
Funzionalità: Trasferire, riprendere ed esportare in archivi separati

  Contesto:
    Dato profili QA isolati e una sessione sorgente con due turni, titolo unico e impronta registrata
    E il conteggio iniziale delle sessioni di ogni profilo
    E i programmi eventualmente avviati rispondono solo tramite il simulatore locale

  @rapida
  Schema dello scenario: M-680 Hop da <sorgente> a <destinazione> e riapertura dal client
    Dato la sessione selezionata in <sorgente> e <destinazione> scrivibile
    Quando premo H e scelgo <destinazione>, compaction none e nessun prompt
    Allora il piano indica una sessione, il profilo scelto e il salvataggio del manifest
    E il conteggio sul disco non è ancora cambiato
    Quando confermo una volta e registro New id, Location e Manifest
    Allora il nuovo ID è diverso dalla sorgente e solo la destinazione ha una sessione in più
    Quando scelgo Show in sessions e riapro il nuovo ID nel client <destinazione>
    Allora entrambi mostrano i due turni nello stesso ordine
    E il manifest identifica l'archivio scelto e spiega ogni perdita
    E la sorgente mantiene la propria impronta e nessun modello ha ricevuto un prompt

    Esempi:
      | sorgente         | destinazione     |
      | Claude Code      | Codex            |
      | Codex            | OpenCode         |
      | OpenCode         | Pi               |
      | Pi               | Claude Code      |
      | Claude Code      | Hermes           |
      | Codex            | DeepSeek Harness |
      | Pi               | Antigravity CLI  |
      | VS Code Copilot  | Pi               |
      | Antigravity IDE  | OpenCode         |

  Scenario: M-681 Correggere cartella, modello, provider e versione rilevati
    Quando scelgo More options e imposto Folder su "D:\QA\Città nuova"
    E inserisco modello, provider locale e versione del client QA
    Allora tutti i valori dichiarati sono leggibili nel piano
    Quando elimino la versione e confermo
    Allora il manifest riporta le sole scelte esplicite rimaste
    E la nuova conversazione è associata al nuovo checkout
    E nessun file del vecchio checkout è stato trasferito

  Scenario: M-682 Evitare invii accidentali
    Quando premo Invio sulla radio di una destinazione e su una casella delle opzioni
    Allora il modulo rimane aperto senza scritture
    Quando cambio destinazione con le frecce e scelgo Cancel
    Allora non esiste un nuovo manifest e i conteggi sono invariati

  Schema dello scenario: M-683 Controllare le varianti di compattazione <modalita> con <campione>
    Dato <campione> in una sorgente compatibile e Pi come destinazione
    Quando imposto <modalita> e <parametri>
    E confermo il piano quando consentito
    Allora <esito>
    E il simulatore registra <richieste> richieste di riepilogo

    Esempi:
      | modalita | campione                      | parametri                                       | esito                                                              | richieste |
      | portable | riepilogo salvato e due turni | nessun prompt                                   | ritrovo il riepilogo più recente e i due turni successivi          | 0         |
      | portable | nessun riepilogo leggibile    | nessun prompt                                   | il rifiuto spiega il requisito e non nasce una copia               | 0         |
      | summary  | dieci turni Claude Code       | review, modello QA, Turns kept whole a 2        | il testo simulato precede due turni integri                         | 1         |
      | native   | cronologia breve              | finestra 128000 e limite di uscita 8192         | la cronologia entra nel budget e non serve una nuova separazione   | 0         |
      | native   | cronologia oltre il budget    | finestra 128000 e limite di uscita 8192         | la cronologia rimane e il client riconosce il confine nativo       | 0         |

  Schema dello scenario: M-684 Bloccare una finestra di contesto <valore>
    Quando scelgo native e digito "<valore>" in Context window
    Allora il piano richiede una finestra valida e la conferma non avvia il lavoro
    Quando digito "128000"
    Allora il piano mostra 128000 token e posso confermare

    Esempi:
      | valore |
      | 0      |
      | -1     |
      | 1.5    |
      | abc    |

  Scenario: M-685 Non combinare il riepilogo del modello con tutti i rami
    Dato una sorgente Claude Code con due rami e un fork separato
    Quando seleziono summary e poi All branches
    Allora compaction torna a none e summary non è selezionabile
    E il fork è indicato separatamente tra gli elementi da trasferire a parte
    Quando confermo verso Pi con ramo attivo conservabile per ultimo
    Allora controllo i rami conservati e scartati nel manifest
    E l'ultimo messaggio attivo è quello della sorgente e il fork non compare come figlio

  Schema dello scenario: M-686 Trattare il ragionamento in chiaro con <scelta>
    Dato una sorgente con ragionamento leggibile di altro protocollo e un marcatore sintetico
    Quando nel piano seleziono <scelta> e trasferisco verso un client di protocollo diverso
    Allora <atteso>
    E la risposta visibile rimane leggibile senza duplicazioni
    E il manifest contiene la scelta e le eventuali perdite

    Esempi:
      | scelta       | atteso                                                    |
      | drop_foreign | il blocco estraneo viene escluso                           |
      | drop         | il ragionamento viene omesso anche da un blocco compatibile |
      | as_text      | il marcatore compare come testo nella conversazione        |

  Schema dello scenario: M-687 Decidere cosa conservare per <tipo>
    Dato una sorgente con chiamata di shell, relativo risultato e turno interrotto marcato
    Quando seleziono <opzione> e confermo
    Allora <controllo>
    E i contatori del manifest corrispondono ai blocchi conservati nella destinazione

    Esempi:
      | tipo           | opzione                          | controllo                                                     |
      | testo soltanto | Without tool calls and results    | mancano sia chiamata sia risultato                            |
      | turno incompleto | drop in Unfinished turns        | il lavoro interrotto è escluso e il turno completo rimane      |
      | shell originale | none in Destination shell        | il comando rimane nella forma originale, senza eseguirlo      |
      | shell destinazione | default in Destination shell  | il piano riporta la shell del client e le conversioni sono tracciate |

  Scenario: M-688 Trasferimento parziale con figli
    Dato due subagenti di cui solo il secondo non è leggibile
    Quando scelgo carry e confermo verso OpenCode
    Allora cerco prima l'eventuale ID padre scritto e confronto i figli nel manifest
    E la mancata lettura è esplicita e non appare come successo integrale
    Quando riapro il padre già scritto, se presente
    Allora ogni figlio riuscito è riconducibile a un solo ID sorgente
    E non ripeto la scrittura del padre per recuperare un figlio

  Scenario: M-689 Esito incerto e controllo prima della ripresa
    Dato il simulatore interrompe la risposta dopo la scrittura del nuovo ID
    Quando scelgo Check later in Write outcome unknown
    E tento una nuova importazione
    Allora ricompare l'avviso e il conteggio delle copie resta incrementato di una sola unità
    Quando torno in Sessions, ricarico la destinazione e verifico ID e percorso
    E riapro il dialogo e scelgo I checked the destination
    Allora il prossimo Hop torna al piano e non ripete l'operazione interrotta

  Scenario: M-690 Ripresa con prompt e avviso tardivo
    Dato il simulatore rifiuta il primo prompt dopo un trasferimento riuscito
    Quando imposto un prompt e confermo una sola volta
    Allora durante il lavoro la chiusura del dialogo non annulla la scrittura
    E distinguo l'errore del prompt dalla creazione della sessione
    Quando cerco il nuovo ID in Sessions
    Allora trovo la copia e posso riprenderla senza nuovo Hop

  Scenario: M-691 Export as… e importazione su un secondo computer QA
    Quando uso Export as… e annullo il selettore di Windows
    Allora nessun documento è comparso nella cartella di destinazione
    Quando ripeto salvando come "orari è.json" e apro il file in sola lettura
    Allora percorso e numero di messaggi coincidono con Exported
    Quando su un secondo profilo copio solo il documento e apro Import document…
    E scelgo il file, la destinazione e la cartella locale e confermo senza prompt
    Allora il nuovo ID compare in quella cartella con entrambi i turni
    E sia documento sia sorgente conservano le impronte originali

  Schema dello scenario: M-692 Correggere un documento <difetto> dopo il rifiuto
    Dato un percorso di importazione con <difetto>
    Quando confermo Import
    Allora la ragione del rifiuto è leggibile e non è stata inserita una sessione parziale
    Quando scelgo Try again, indico il documento valido e confermo
    Allora la ricevuta contiene un nuovo ID che trovo una sola volta in Sessions

    Esempi:
      | difetto           |
      | JSON troncato     |
      | file inesistente  |
      | formato incompatibile |

  Scenario: M-693 Ripresa interattiva e alternativa senza terminale
    Quando scelgo Resume su una copia locale compatibile
    Allora un solo terminale QA riceve l'ID e la cartella di quella copia
    Quando scelgo Resume su DeepSeek Harness
    Allora leggo il motivo per cui serve il comando headless
    E Copy the command copia l'ID corretto senza avviare un modello

  Scenario: M-694 Consegnare il lavoro di una sessione hosted
    Dato una riga hosted con cartella Git e un file modificato
    Quando premo S e leggo la nota di Start in…
    Allora la nota menziona cartella, stato del repository e indisponibilità della conversazione
    Quando aggiungo "Verifica turni 17" e annullo
    Allora non compare alcuna nuova nota in handoffs
    Quando ripeto la modifica, scelgo il client QA e confermo Start
    Allora un solo nuovo file riporta la nota modificata
    E il terminale del client parte nella cartella prevista con il riferimento a quel file
    E il file modificato del checkout conserva la propria impronta
