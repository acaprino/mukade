# language: it
@manuale @plugins @windows @ripristino
Funzionalità: Sincronizzazione, concorrenza, area di notifica e Activity

  Contesto:
    Dato una VM QA isolata con plugin Orari v1 gestito sul solo profilo A
    E il profilo B disabilitato, una copia estranea e configurazioni personali con impronte registrate
    E i tempi delle operazioni e le letture della sorgente sono osservabili nel laboratorio

  Scenario: M-840 Separare le tre autorizzazioni della sincronizzazione automatica
    Quando attivo in Automatic sync solo l'esecuzione all'avvio e ogni ora
    E disattivo aggiornamenti, ripristino e osservazione locale
    E propongo v2 e riavvio
    Allora nessuna copia viene installata, aggiornata o ripristinata senza l'opzione corrispondente
    Quando abilito Install and update selected plugins e riavvio
    Allora A passa a v2 e B non cambia
    E il riepilogo di Automatic sync mostra l'attivazione dopo il riavvio

  @lunga
  Schema dello scenario: M-841 Un solo controllo ogni ora con finestra <stato>
    Dato la sincronizzazione automatica con aggiornamenti attivi e primo controllo terminato
    E la finestra <stato> e la sorgente passata a v2
    Quando osservo la prima scadenza reale di 3600 secondi e il completamento del controllo
    Allora compare una sola operazione di aggiornamento di Orari su A
    E i valori di Last check e Last sync sono compatibili con Activity
    E il client B e il plugin estraneo conservano le impronte iniziali

    Esempi:
      | stato                                            |
      | visibile                                         |
      | ridotta a icona                                  |
      | chiusa con Keep syncing in the system tray attivo |

  @lunga
  Scenario: M-842 Sospendere modifiche automatiche durante una revisione
    Dato il piano di v2 aperto in Review e la sincronizzazione oraria attiva
    Quando chiudo la finestra nell'area di notifica e attraverso la scadenza oraria
    Allora il client rimane su v1 e il registro non mostra un'applicazione
    Quando scelgo Open Mukade
    Allora ritrovo la stessa revisione con i percorsi originali
    Quando chiudo il piano e lascio concludere il controllo successivo
    Allora la modifica autorizzata avviene una volta sola

  Schema dello scenario: M-843 Osservazione locale di <evento>
    Dato osservazione locale attiva, aggiornamenti e ripristino autorizzati
    E una seconda sorgente Git indipendente con contatore richieste a zero
    Quando <evento> senza premere Check now
    Allora entro 60 secondi <esito>
    E la sorgente Git indipendente non è stata interrogata
    E B rimane invariato

    Esempi:
      | evento                                               | esito                                                              |
      | sostituisco il file .mp gestito con la versione v2    | il client A riconosce la nuova versione                             |
      | rimuovo la registrazione gestita su Pi                | la registrazione viene ripristinata una sola volta                   |
      | disabilito la copia gestita in OpenCode               | la copia torna attiva se il profilo consente il ripristino           |

  Scenario: M-844 Evitare falsi positivi del monitor
    Dato il monitor locale è attivo e l'archivio delle sessioni è inizialmente vuoto
    Quando creo una prima sessione sintetica, vi aggiungo una risposta e ne creo una seconda
    E attraverso due cicli di osservazione
    Allora le righe compaiono in Sessions dopo il ricaricamento
    E Activity non attribuisce una sincronizzazione plugin a quelle modifiche

  Scenario: M-845 Disattivare il consenso dall'esterno
    Dato sincronizzazione e area di notifica attive con finestra nascosta
    Quando disattivo la sincronizzazione nello stesso registro con il client QA
    E introduco una versione locale successiva
    Allora la copia attiva resta invariata alla scadenza del monitor
    Quando torno in primo piano e rileggo Library
    Allora il riepilogo è Off e il comando manuale rimane utilizzabile

  Scenario: M-846 Secondo avvio e uscita ordinaria
    Dato la finestra chiusa nell'area di notifica
    Quando avvio di nuovo lo stesso eseguibile sulla stessa cartella dati
    Allora torna in primo piano una sola finestra
    Quando scelgo Quit Mukade a lavoro terminato
    Allora spariscono l'icona e il processo della finestra
    E il cambio della sorgente locale non provoca più scritture

  Scenario: M-847 Uscire durante la sincronizzazione in background
    Dato un aggiornamento plugin già in corso con interfaccia nascosta e nessun Hop attivo
    Quando scelgo Quit Mukade
    Allora la finestra si chiude mentre il servizio termina il lavoro già avviato
    Quando riapro e consulto Activity
    Allora trovo un unico esito del lavoro
    E il controllo successivo non duplica la versione già applicata

  Scenario: M-848 Proteggere una scrittura di sessione in corso
    Dato un Hop sospeso dopo la conferma e prima della ricevuta
    Quando tento di uscire dalla finestra durante la scrittura
    Allora la finestra torna accessibile e segnala il lavoro ancora attivo
    Quando lascio terminare la scrittura e verifico la ricevuta
    Allora la destinazione contiene una sola nuova sessione
    E posso uscire normalmente

  Scenario: M-849 Avvio all'accesso e isolamento tra distribuzioni
    Dato due copie QA distinte con voci di avvio identificabili
    Quando attivo il funzionamento in background e l'avvio all'accesso sulla copia A
    E entro nuovamente nell'account Windows di laboratorio
    Allora A è nell'area di notifica senza una finestra in primo piano
    Quando disabilito l'avvio all'accesso per A
    Allora la sua voce scompare e la voce della copia B è invariata

  @lunga
  Scenario: M-850 Attendere una risposta plugin oltre cinque minuti
    Dato il servizio QA trattiene il completamento di Check now per oltre 300 secondi
    Quando eseguo il controllo e uso un'altra sezione durante l'attesa
    Allora non parte un secondo controllo e non appare un errore al limite dei 300 secondi
    Quando il servizio restituisce il piano
    Allora la riga aggiornata è consultabile e i controlli si riabilitano

  Schema dello scenario: M-851 Invalidare il piano per <variazione>
    Dato Review mostra i percorsi e l'operazione pronta per Orari
    Quando <variazione> prima dell'approvazione
    E provo ad applicare la revisione precedente
    Allora il vecchio piano non sovrascrive né disinstalla i dati cambiati
    E il nuovo controllo riflette gli elementi realmente presenti
    E nessuna seconda operazione viene applicata automaticamente col consenso precedente

    Esempi:
      | variazione                                      |
      | cambio il percorso del profilo dal secondo client |
      | modifico la lista dei plugin selezionati           |
      | sostituisco sul posto l'archivio locale            |
      | modifico la copia installata rilevata nel piano     |
      | applico lo stesso piano da un altro client         |

  Scenario: M-852 Concorrenza sulla stessa installazione
    Dato due cartelle dati QA distinte che puntano allo stesso profilo sacrificabile
    Quando richiedo cinque sincronizzazioni simultanee con la stessa versione obiettivo
    Allora viene installata una sola copia
    E gli altri tentativi indicano lo stato risultante, un'attesa o un conflitto
    Quando rileggo profilo e Activity in entrambe le finestre
    Allora non compare una seconda installazione e la lista nativa contiene un solo ID

  Scenario: M-853 Riprendere un journal interrotto
    Dato lo snapshot della suite recovery dopo la prima scrittura su due profili abilitati
    Quando avvio Mukade e rieseguo la riconciliazione
    Allora il primo profilo già aggiornato non riceve una copia doppia
    E il secondo raggiunge la versione prevista
    Quando eseguo due ulteriori controlli consecutivi
    Allora entrambi non propongono modifiche e il journal non risulta più running

  Schema dello scenario: M-854 Verificare esito e ripresa per <guasto>
    Dato la versione v2 da installare e <guasto> nel volume sacrificabile
    Quando confermo il piano di aggiornamento
    Allora Library comunica il motivo e Activity distingue il fallimento dal completamento parziale
    E la copia valida è conservata o recuperabile
    Quando rimuovo il guasto e riprovo dopo aver riletto lo stato
    Allora A raggiunge v2 una sola volta e i dati indipendenti sono intatti

    Esempi:
      | guasto                                     |
      | cartella di destinazione in sola lettura   |
      | un file della copia occupato dal client     |
      | quota del volume QA esaurita               |
      | versione di origine divenuta indisponibile |

  Scenario: M-855 Incrociare Activity, tentativi e risultati
    Dato eventi di controllo riuscito, sync parziale, AI annullata, AI fallita e Rebuild riuscito
    Quando apro Activity e scelgo All
    Allora sono ordinati dal più recente e ogni voce riporta l'ora e l'eventuale log
    Quando seleziono Sync, poi AI runs
    Allora la prima vista include la sync parziale e la seconda i due lavori AI senza Rebuild
    Quando seleziono Problems
    Allora rimangono gli esiti parziale, annullato e fallito e non le due operazioni riuscite
    Quando riapro Activity dopo un nuovo evento in background
    Allora la nuova voce compare una sola volta
