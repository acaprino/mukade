# language: it
@manuale @progetti @mp
Funzionalità: Creazione, ispezione e ciclo di vita dei progetti .mp

  Contesto:
    Dato Projects nel laboratorio QA con l'agente e il repository sostituiti da simulatori locali
    E il progetto Turni v1.2.3 con due input, due capacità, un esempio e un record
    E una copia integra di riserva esterna alle cartelle di lavoro

  @rapida
  Scenario: M-800 Aprire una raccolta e vedere la sincronizzazione differita
    Dato una raccolta QA con due sorgenti e coordinatore e profili A abilitato e B in pausa
    Quando la scelgo con Open project file… mentre il simulatore ritarda la sincronizzazione
    Allora posso leggere la scheda del progetto prima della fine della sincronizzazione
    E vedo che il lavoro in background è ancora in corso
    Quando rilascio l'operazione e controllo Library e Activity
    Allora A contiene le due sorgenti e il coordinatore nelle versioni attese
    E B non ha subito alcuna modifica
    Quando riapro lo stesso file
    Allora non appaiono doppioni né ulteriori installazioni identiche

  Scenario: M-801 Sostituire il file nello stesso percorso
    Dato il progetto già registrato alla versione 1.2.3
    Quando sostituisco il file con la versione 1.2.4 e lo riapro
    Allora nome, versione e digest riletti corrispondono al nuovo archivio
    E una sola voce identifica il progetto
    Quando tento di salvare una modifica preparata sul vecchio digest
    Allora l'archivio nuovo non viene sovrascritto e l'utente può rileggere il progetto

  Schema dello scenario: M-802 Riaprire un archivio <guasto>
    Dato una copia registrata con <guasto>
    Quando scelgo la sua riga
    Allora il motivo è visibile e il progetto non viene dichiarato pronto per la scrittura
    Quando ripristino la copia integra e la individuo con <azione>
    Allora la lista torna utilizzabile senza duplicare il progetto
    E ritrovo gli input iniziali senza perdita di dati

    Esempi:
      | guasto                 | azione              |
      | file spostato          | Locate file…        |
      | file troncato          | Open project file…  |
      | formato incompatibile  | Open project file…  |
      | digest interno errato  | Open project file…  |

  Scenario: M-803 Da pacchetto unico a raccolta sullo stesso profilo
    Dato il pacchetto unico della raccolta già installato su A
    Quando apro la raccolta per la prima volta e aspetto l'esito
    Allora l'avviso identifica A tra i profili interessati
    E il pacchetto precedente resta in Library senza A selezionato
    E nel client A trovo i plugin originali con il coordinatore al posto del pacchetto unico

  Scenario: M-804 Preservare un doppione preesistente
    Dato il profilo A ha già il pacchetto unico e i plugin della raccolta
    Quando apro la stessa raccolta
    Allora l'avviso distingue le copie doppie e il profilo
    E nessuna delle due installazioni preesistenti è stata eliminata senza una scelta esplicita

  Scenario: M-805 Creare un progetto con due sorgenti e percorso personalizzato
    Quando scelgo New project… e inserisco nome "Turni sera", autore "QA" e cartella QA assoluta
    E in Inputs separo con una riga vuota due cartelle di plugin validi
    E inserisco una richiesta di sintesi e un budget di 2 dollari
    Allora il pulsante di avvio riporta il limite e Plugin id propone "turni-sera"
    Quando confermo una sola volta e aspetto la conclusione del simulatore
    Allora si crea un solo file turni-sera.mp nella cartella scelta
    E Inputs contiene due sorgenti fissate con i riferimenti previsti
    E Runs indica una versione corrente che posso riaprire dopo il riavvio

  Schema dello scenario: M-806 Rifiutare il modulo con <errore>
    Dato un modulo di creazione altrimenti valido
    Quando imposto <campo> a <valore> e tento la conferma
    Allora il focus raggiunge il primo campo non valido e il messaggio spiega <motivo>
    E nessun lavoro è stato avviato e nessun file è stato creato

    Esempi:
      | errore             | campo                  | valore                              | motivo                            |
      | nome lungo         | Name                   | 201 lettere                         | massimo 200 caratteri             |
      | autore omesso      | Author                 | soli spazi                          | autore richiesto                  |
      | slug lungo         | Plugin id              | 65 lettere minuscole                | formato dell'identificatore       |
      | progetto esistente | Plugin id              | ID di Turni                         | collisione con un progetto        |
      | plugin esistente   | Plugin id              | ID di un plugin QA registrato       | collisione con un plugin          |
      | nessuna sorgente   | Inputs                 | due righe vuote                     | almeno un input                   |
      | troppi input       | Inputs                 | 21 percorsi distinti                | massimo 20 input                  |
      | ripetizione        | Inputs                 | lo stesso percorso con spazi finali | input duplicato                   |
      | percorso relativo  | Inputs                 | sottocartella/orari                  | cartella assoluta o indirizzo HTTPS |
      | URL ambiguo        | Inputs                 | https://example.invalid/a b         | indirizzo senza spazi             |
      | richiesta lunga    | Your request (optional)| 4001 lettere                        | massimo 4000 caratteri            |
      | repository errato  | Repository (optional)  | indirizzo HTTP esterno              | indirizzo HTTPS                   |

  Scenario: M-807 Valori massimi ammessi e protezione dalla sovrascrittura
    Dato un nuovo progetto con nome e autore di 200 lettere, ID valido di 64 caratteri e 20 input distinti
    E la richiesta è di 4000 caratteri e nella destinazione esiste già un file con lo stesso nome
    Quando avvio la creazione
    Allora la validazione locale accetta i limiti e il servizio segnala il file esistente
    E né il suo digest né il contatore di richieste al modello cambiano
    Quando correggo l'ID e ripeto
    Allora il nuovo progetto contiene esattamente venti input

  Scenario: M-808 Esplorare lista, grafo e dettaglio
    Quando cerco il nome di una capacità in Filter capabilities
    E apro la capacità e seguo il riferimento Comes from
    Allora i dettagli dell'input riportano la sorgente e il pin del campione
    Quando seguo il collegamento dalla sorgente e passo a Decision graph
    Allora la capacità scelta è identificabile nel grafo
    Quando seleziono un'altra capacità o un intento e torno a List
    Allora il dettaglio segue l'ultima selezione e non mostra informazioni del nodo precedente

  Scenario: M-809 Ridurre la finestra mentre si ispezionano i dati
    Dato il progetto aperto su Records con un record selezionato
    Quando riduco la larghezza e apro Project panel
    Allora raggiungo Inputs, Examples, Records e Runs in un pannello distinto dalla mappa
    Quando chiudo il pannello e uso All projects
    Allora la lista è raggiungibile da tastiera e il focus non rimane nell'area smontata

  Scenario: M-810 Modificare i metadati preservando il progetto
    Quando scelgo Edit details…, aggiorno Name, Author e Changelog e rimuovo il repository
    E salvo e riapro il file
    Allora l'identificatore è invariato e i metadati sono quelli salvati
    E Release non è eseguibile senza repository
    Quando reinserisco il repository HTTPS simulato lasciando vuoto il ramo
    Allora il riepilogo di Release propone main e mostra il tag previsto
    E nessuna pubblicazione è avvenuta

  Scenario: M-811 Collegare il progetto alla libreria
    Quando scelgo Install via Plugins… per un progetto assente in Library
    Allora il modulo propone il nome e il percorso del file corrente
    Quando scelgo soltanto A e completo la registrazione
    E torno al progetto e ripeto Install via Plugins…
    Allora si apre la voce già esistente senza duplicarla
    E la destinazione B non è selezionata

  Scenario: M-812 Esportare una sola variante
    Dato il pacchetto ha varianti Pi e Codex
    Quando scelgo More, Export to folder… e seleziono Codex con percorso relativo
    Allora il modulo richiede il percorso completo
    Quando scelgo una nuova cartella QA assoluta ed esporto
    Allora il contenuto è installabile dal client Codex di prova senza includere la variante Pi
    E il digest del progetto di origine è invariato

  Scenario: M-813 Riesportare senza modello
    Dato il progetto è stato costruito con una versione precedente e manca una variante supportata
    Quando scelgo Rebuild (no AI)… e approvo il riepilogo
    Allora il lavoro è identificato come Rebuild
    E il contatore delle richieste di modello rimane zero
    Quando riapro il progetto
    Allora la variante è disponibile e le capacità armonizzate sono rimaste le stesse

  @simulatore
  Scenario: M-814 Controllare la pubblicazione simulata e l'esito differito
    Dato un trasporto di prova che intercetta release_project senza usare repository esterni
    Quando apro More e Release…
    Allora repository, ramo, file, versione e tag coincidono con il campione e il focus è su Cancel
    Quando annullo
    Allora il simulatore non ha ricevuto richieste
    Quando ripeto, confermo e scelgo Continue in background
    Allora il simulatore riceve una sola operazione per quel digest
    E il completamento diventa visibile anche dopo la chiusura del pannello
    E nessun tag o rilascio reale è stato creato

  @distruttivo
  Scenario: M-815 Distinguere la rimozione dall'elenco dalla cancellazione del file
    Dato una copia sacrificabile del progetto con un plugin già installato su A
    Quando la rimuovo solo dall'elenco
    Allora posso riaprirla dal disco senza variazioni di digest
    Quando scelgo Delete e annullo dopo aver controllato il percorso
    Allora elenco e file rimangono intatti
    Quando ripeto e confermo la cancellazione della copia sacrificabile
    Allora spariscono la riga e il relativo file e il focus torna a un controllo visibile
    E la copia del plugin già installata su A e il file di riserva rimangono intatti
