# language: it
@manuale @harnesses @windows
Funzionalità: Trovare le copie e applicare solo la manutenzione approvata

  Contesto:
    Dato una VM ripristinabile con una copia di sistema e una portatile in "D:\QA\Città (A)"
    E cartelle del programma e del profilo distinte e inventario Vago salvato
    E sincronizzazione plugin sospesa e file sentinella nel profilo di controllo B

  @rapida
  Schema dello scenario: M-740 Ordinare la tabella per <colonna>
    Dato copie con valori differenti in <colonna>
    Quando scelgo due volte l'intestazione <colonna> annotando gli ID a ogni ordinamento
    Allora l'ordine dei valori distinti si inverte secondo <criterio>
    E nessun ID si perde o si duplica
    Quando seleziono una copia e apro i dettagli con D
    Allora profilo ed eseguibile coincidono con l'ID scelto anche dopo il riordino

    Esempi:
      | colonna        | criterio                     |
      | Harness        | nome del client              |
      | Copy           | nome della copia             |
      | Version        | valore della versione mostrata |
      | Status         | stato della copia            |
      | Used by Mukade | utilizzo della copia         |
      | Home size      | numero di byte prima del formato |

  Scenario: M-741 Verificare l'identità tra scheda, tabella e terminale
    Quando apro By harness e seleziono la copia portatile
    E confronto i dettagli con la stessa riga in Portable
    Allora versione, percorso dell'eseguibile e cartella Home coincidono con l'inventario iniziale
    Quando scelgo Open terminal ed esamino il profilo attivo con il client QA
    Allora usa quella cartella e non il profilo di sistema
    E il marcatore di B è invariato

  Scenario: M-742 Lettura dei dettagli a richiesta e segnalazioni di condivisione
    Dato una Home condivisa con un altro programma e un servizio in esecuzione
    Quando apro i dettagli, Home e Co-tenants and services
    Allora vedo percorsi, stato del servizio e voci di dimensione leggibili
    E gli elementi esterni sono separati in Stays outside home
    Quando simulo un errore di descrizione e poi ripristino l'accesso con Retry
    Allora riappaiono solo i dati della copia selezionata
    E le eventuali variabili di credenziali sono segnalate senza mostrarne il valore

  Scenario: M-743 Fermare la ricerca sul computer
    Dato almeno tre radici di scansione nel laboratorio
    Quando scelgo Scan, This computer e osservo System scan
    Allora il testo mostra radice, cartelle esaminate e copie trovate
    Quando attivo Stop the scan prima dell'ultima radice
    Allora il comando Scan ritorna utilizzabile e il lavoro interrotto non è descritto come completo
    Quando ripeto la scansione fino alla fine
    Allora i percorsi già trovati non compaiono due volte

  Scenario: M-744 Copia spostata, mancante e ripristinata
    Dato una portatile registrata con programma, plugin e sessione
    Quando chiudo il client e sposto l'intera cartella su un secondo volume QA
    E scelgo Check again e scansiono la nuova posizione
    Allora la copia attiva indica la nuova posizione e i dettagli spiegano il recupero se richiesto
    Quando uso Forget copy sulla vecchia registrazione mancante
    Allora la vecchia riga sparisce al riavvio
    E la nuova copia conserva plugin e sessione ed è avviabile

  Schema dello scenario: M-745 Impedire operazioni non applicabili a <copia>
    Dato <copia> in All copies
    Quando seleziono la riga e consulto i dettagli
    Allora non è disponibile <azione>
    E la vista indica <motivo> senza suggerire che la modifica sia stata applicata

    Esempi:
      | copia                                | azione                      | motivo                         |
      | marcatore portatile incompatibile    | Update o Reset              | errore nel marcatore           |
      | cartella portatile mancante          | manutenzione del programma  | copia mancante                 |
      | metodo di installazione sconosciuto  | Update o Uninstall          | usare l'installatore originale |
      | profilo Hermes                       | Reset                       | identità del client Hermes     |
      | profilo DeepSeek Harness             | Reset                       | identità del client DeepSeek   |
      | reset interrotto                     | una nuova pulizia           | disponibilità di Recover reset |

  Scenario: M-746 Richiedere le versioni senza modificarle
    Dato una fonte QA con versione nuova per una copia e una seconda fonte indisponibile
    Quando avvio Check for updates con U e ripremo U mentre è in corso
    Allora non parte una seconda ricerca concorrente
    Quando la prima termina
    Allora la copia aggiornabile mostra la versione proposta e l'altra rimane senza versione certa
    E le versioni installate e gli hash dei programmi sono invariati

  Schema dello scenario: M-747 Leggere il piano di installazione Windows per <client> via <metodo>
    Dato <client> assente ma rilevato come installabile e pacchetto QA verificato
    Quando scelgo Install…, seleziono <metodo> e attivo Preview changes
    Allora il piano mostra il metodo e la Home del profilo di prova
    E il programma non è ancora installato
    Quando annullo e riapro la stessa operazione
    Allora posso ottenere un nuovo piano senza aver modificato il profilo B

    Esempi:
      | client          | metodo     |
      | Claude Code     | native     |
      | Claude Code     | npm        |
      | Codex           | standalone |
      | Codex           | npm        |
      | OpenCode        | npm        |
      | Pi              | npm        |
      | DeepSeek Harness| npm        |
      | Antigravity CLI | script     |
      | Antigravity CLI | winget     |
      | Hermes          | script     |

  Scenario: M-748 Installare e aggiornare con versione esplicita
    Dato un profilo Pi privo di programma e due versioni QA disponibili
    Quando approvo Install della prima versione dopo aver letto il piano
    Allora la copia compare in All copies e risponde con quella versione nel terminale QA
    Quando preparo Update della seconda, torno con Back e scelgo nuovamente Preview changes
    E confermo Update una sola volta
    Allora la CLI mostra la seconda versione e le sessioni preesistenti sono leggibili
    E History riporta destinazione, data e stato delle due operazioni

  Scenario: M-749 Creare una portatile e ripararla
    Quando scelgo Create portable copy… per Codex e lascio New folder vuoto
    Allora Preview changes è disabilitato
    Quando indico una cartella QA già occupata
    Allora non sono sovrascritti i file presenti
    Quando indico un nuovo percorso assoluto con spazi e confermo il piano
    Allora la copia appare in Portable e la cartella è tra quelle scansionate
    Quando nel duplicato QA rimuovo solo l'eseguibile e approvo Repair
    Allora la copia torna avviabile con lo stesso profilo e B è intatto

  Scenario: M-750 Ripristinare la versione precedente
    Dato una portatile appena aggiornata con versione precedente recuperabile
    Quando scelgo Roll back… e confermo dopo aver verificato destinazione e versione
    Allora il client riferisce la versione precedente
    E il progetto e il plugin della Home sono ancora leggibili
    E History non riporta un nuovo aggiornamento in avanti

  @distruttivo
  Schema dello scenario: M-751 Conferma esplicita del percorso per <operazione>
    Dato <preparazione> esclusivamente nella copia sacrificabile A
    Quando apro <operazione> e leggo il piano con <percorso>
    E digito un percorso simile ma privo dell'ultimo carattere
    Allora non posso confermare
    Quando torno con Back e rigenero il piano
    Allora la conferma precedente è azzerata
    Quando trascrivo esattamente il percorso corrente e confermo
    Allora <esito>
    E controllo History e l'impronta invariata di B prima di ripristinare lo snapshot

    Esempi:
      | operazione                  | preparazione                               | percorso           | esito                                                              |
      | Clean profonda Claude Code  | piani e backup QA con opzione profonda     | Home               | spariscono soltanto le voci approvate e rimangono le sessioni      |
      | Reset di Pi gestito         | sessioni, impostazioni e login simulato     | Home               | il profilo è azzerato e il programma è ancora installato           |
      | Uninstall della portatile   | copia con file sentinella interno          | cartella della copia | l'intera cartella scompare e non rimane registrata in Portable  |
      | Recover reset               | snapshot con reset interrotto documentato  | Home               | il blocco interrotto viene risolto e l'inventario torna leggibile |

  @distruttivo
  Scenario: M-752 Pulizia ordinaria con dati da preservare
    Dato una Home Claude Code con cache eliminabile, piani, todo, backup e sessioni
    Quando apro Clean e lascio spenta la cancellazione profonda
    Allora il piano elenca solo le voci eliminabili e la quantità prevista
    Quando confermo e aggiorno i dettagli
    Allora le voci previste sono assenti e piani, todo, backup e sessioni hanno le impronte iniziali

  Scenario: M-753 Un processo in uso blocca solo la propria manutenzione
    Dato una sessione attiva su A e una copia indipendente B senza processi
    Quando richiedo su A un'operazione incompatibile con la sessione aperta
    Allora il motivo è esplicito e né programma né sessione sono stati modificati
    Quando richiedo l'anteprima della stessa azione su B e annullo
    Allora il processo di A non impedisce la lettura del piano di B
    Quando chiudo il processo QA di A e riprovo su A
    Allora ottengo un nuovo piano riferito ad A

  @hermes @distruttivo
  Scenario: M-754 Disinstallare Hermes Agent di sistema conservando la Home Windows
    Dato uno snapshot sacrificabile con Hermes Agent installato tramite lo script ufficiale di Windows
    E la riga System copy (script) punta a "%LOCALAPPDATA%\hermes\bin\hermes.exe"
    E il gateway è fermo e gli altri client sono chiusi
    E salvo versione, percorso del programma e impronte di config.yaml, .env, state.db, sessions, cron e del profilo secondario
    Quando apro All copies, seleziono la riga e scelgo Uninstall… e Preview changes
    Allora Program e Profile identificano l'eseguibile e la Home del laboratorio
    E il piano mostra uninstall con --yes e non include --full né --data
    E il programma è ancora presente e nessun disinstallatore è stato eseguito
    Quando scelgo Uninstall Hermes Agent una volta senza intervenire nel terminale
    Allora il disinstallatore riceve una sola invocazione senza chiedere "Select option [1/2/3]"
    E il dialogo si chiude senza mostrare "Operation could not be completed"
    E il percorso selezionato non contiene più hermes.exe e la riga in All copies indica Home only
    E History mostra una sola operazione completata per quella copia
    Quando riapro Mukade e rieseguo la scansione
    Allora il percorso disinstallato non risulta eseguibile
    E impostazioni, credenziali sintetiche, conversazioni, pianificazioni e profilo secondario sono ancora leggibili e integri
    E la copia di controllo B ha ancora lo stesso eseguibile

  @hermes
  Scenario: M-755 Tornare indietro dalla disinstallazione di sistema senza cambiare la Home
    Dato il programma di sistema Hermes installato nel solo profilo Windows di prova con gateway fermo
    Quando apro Uninstall… dalla copia di sistema e premo Preview changes
    E scelgo Back, poi Cancel e riapro History
    Allora non è comparsa alcuna voce di avvio della disinstallazione
    E il programma restituisce ancora la stessa versione e il profilo conserva le impronte di partenza

  @hermes @distruttivo
  Scenario: M-756 Riprovare dopo un disinstallatore che annulla senza restituire un errore
    Dato una copia QA che al primo tentativo stampa "Cancelled." con codice zero lasciando hermes.exe
    Quando approvo Uninstall dal piano della copia di sistema
    Allora il dialogo segnala "The selected program is still present" e propone Preview changes
    E il registro riporta failed e la riga conserva il percorso del programma
    Quando nel simulatore abilito la rimozione del solo programma e scelgo di nuovo Preview changes
    Allora prima della seconda conferma il programma è presente e il contatore di invocazioni vale uno
    Quando confermo il nuovo piano una sola volta
    Allora il contatore vale due e History conserva il primo errore seguito dal completamento
    E l'eseguibile è assente e i dati iniziali del profilo sono leggibili

  @simulatore
  Scenario: M-757 Aprire una copia portatile in una cartella scelta con Browse
    Dato una CLI Codex di prova che registra la cartella di lavoro, il profilo e gli argomenti ed esce senza collegarsi in rete
    E una cartella vuota "D:\QA\Città & prove (A)"
    Quando seleziono la portatile in Harnesses, apro i dettagli e scelgo Launch in…
    E scelgo quella cartella con Browse
    E in CLI settings seleziono --sandbox read-only e --no-alt-screen e scelgo Done
    Allora l'anteprima mostra "codex --sandbox read-only --no-alt-screen"
    Quando premo Ctrl+Invio
    Allora il registro della CLI contiene un solo avvio interattivo con il profilo della portatile
    E la cartella di lavoro è esattamente "D:\QA\Città & prove (A)"
    E gli argomenti sono nell'ordine "--sandbox", "read-only" e "--no-alt-screen"
    E il marcatore di B è invariato

  @simulatore
  Scenario: M-758 Rifiutare una cartella scomparsa e correggere il percorso
    Dato una CLI di prova con registro degli avvii vuoto
    Quando premo Ctrl+Shift+N e scelgo una cartella con Browse
    E rinomino la cartella prima di premere Launch
    Allora Quick launch resta aperto con il percorso e il motivo del rifiuto
    E il registro degli avvii è vuoto
    Quando correggo il percorso in Path e premo Launch
    Allora la CLI registra un solo avvio nella cartella rinominata
    Quando riapro Mukade e premo Ctrl+Shift+N
    Allora la cartella rinominata precede le altre in All recent
    E il percorso rifiutato non è stato aggiunto alle cartelle recenti

  @simulatore
  Scenario: M-759 Tenere Alt in Windows e ripristinare una configurazione della copia portatile
    Dato due installazioni di prova di Codex con registri di avvio separati
    E una cartella di progetto con spazi nel nome
    Quando apro Quick launch dalla barra del titolo e scelgo la cartella
    E tengo premuto Alt nella ricerca per un secondo e seleziono la cella di Codex
    E rilascio Alt
    Allora torno a Focus con la cartella scelta e la ricerca attiva
    E entrambi i registri restano vuoti
    Quando seleziono la portatile e in CLI settings scelgo --sandbox read-only e Done
    E memorizzo la configurazione sul tasto F4 e riavvio Mukade
    E apro Quick launch con Ctrl+Shift+N e premo F4
    Allora vedo la cartella, la portatile e il comando "codex --sandbox read-only"
    E entrambi i registri restano vuoti
    Quando premo Invio dalla ricerca
    Allora solo la portatile registra un avvio nella cartella scelta con gli argomenti "--sandbox" e "read-only"
