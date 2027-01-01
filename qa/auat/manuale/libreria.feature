# language: it
@manuale @plugins @libreria
Funzionalità: Gestire profili, sorgenti e copie installate da Library

  Contesto:
    Dato Library su un registro QA nuovo con Automatic sync disattivata
    E due profili indipendenti A e B e il pacchetto Orari v1 con skill "orari-qa-1"
    E l'inventario iniziale e le impronte delle impostazioni personali di A e B

  @rapida
  Schema dello scenario: M-760 Installare, aggiornare e rileggere Orari su <client>
    Dato A e B sono profili isolati di <client> registrati con Add harness
    Quando aggiungo la sorgente Orari e seleziono solo A in Install on
    E uso Check source, Add plugin e Check now
    Allora Review indica una installazione per A con percorso e versione v1
    E il client non vede ancora la skill
    Quando approvo e rieseguo Check now
    Allora la lista è In sync senza nuove operazioni
    E <prova> conferma una sola copia attiva su A
    Quando sostituisco la sorgente con v2 e applico il solo aggiornamento di Orari
    E riapro il client e la finestra
    Allora l'inventario nativo e Library mostrano la stessa v2
    E la sessione sintetica usa "orari-qa-2" una volta e non carica "orari-qa-1"
    E B e le impostazioni personali estranee di A risultano invariati

    Esempi:
      | client             | prova                                     |
      | Claude Code        | l'elenco dell'ambito utente interessato    |
      | Codex              | la configurazione del profilo attivo       |
      | Pi                 | il filtro risorse della voce a oggetti     |
      | OpenCode           | la lista locale accanto alla voce esistente |
      | Hermes             | l'inventario dopo la preparazione di uv    |
      | DeepSeek Harness   | il bundle attivo visto dalla TUI           |
      | Antigravity CLI    | la voce di abilitazione del profilo        |

  Scenario: M-761 Dalla rilevazione automatica alla compilazione manuale
    Quando seleziono il profilo trovato in Add a harness e uso Search again
    Allora nome, client, Configuration folder ed Executable appartengono allo stesso profilo
    Quando passo a Another harness, by hand e salvo una copia "Città QA" in un percorso con spazi
    Allora al riavvio trovo la copia col percorso completo e il proprio eseguibile
    E i due IDE che espongono solo sessioni non sono selezionabili per installare plugin

  Schema dello scenario: M-762 Rifiutare il profilo con <problema>
    Dato A già registrato
    Quando tento di aggiungere un profilo con <valore>
    Allora il motivo del rifiuto è leggibile e il modulo rimane correggibile
    E non si aggiunge una seconda colonna dello stesso profilo
    Quando annullo e riapro A
    Allora nome e percorsi originari sono intatti

    Esempi:
      | problema           | valore                                         |
      | nome mancante      | Nome composto da soli spazi                     |
      | cartella mancante  | Configuration folder vuota                      |
      | programma mancante | Executable vuoto                                |
      | alias di percorso  | cartella di A con separatori equivalenti        |
      | sovrapposizione    | percorso interno alla radice già gestita di A   |

  Scenario: M-763 Rinominare, sospendere e smettere di gestire un profilo
    Dato Orari v1 installato su A
    Quando rinomino A, spengo Keep this harness in sync e salvo
    Allora la colonna rinominata appare in pausa
    Quando rendo disponibile v2 ed eseguo Check now
    Allora il client conserva v1 senza piano di aggiornamento per A
    Quando confermo Stop managing sulla colonna rinominata
    Allora sparisce solo quella colonna e il client continua a vedere la copia v1 su disco

  Schema dello scenario: M-764 Verificare una sorgente di tipo <tipo>
    Dato il laboratorio rende disponibile <origine> con la sola variante Pi
    Quando indico la sorgente in Add plugin e uso Check source
    Allora Included comprende Pi e Missing comprende Codex
    E la selezione del profilo non installa ancora alcun file
    Quando cambio la sorgente dopo avere immesso manualmente il nome "Nome QA"
    Allora il nome personalizzato resta e l'anteprima precedente non autorizza la nuova sorgente

    Esempi:
      | tipo           | origine                                          |
      | cartella       | un plugin locale in una directory con accenti    |
      | git            | un repository HTTPS del laboratorio              |
      | abbreviazione  | un repository pubblico QA nella forma owner/repo |
      | sottocartella  | un repository QA con suffisso #packages/orari    |
      | progetto       | un archivio valido selezionato con Choose .mp file… |

  Scenario: M-765 Tenere il plugin scelto dopo il riordino di uno store
    Dato uno store locale con Orari e Ferie disponibili
    Quando scelgo Orari per nome, salvo e installo su A
    E inverto l'ordine dello store e controllo nuovamente
    Allora Plugin in store indica Orari e nessun percorso punta a Ferie
    Quando elimino Orari dal catalogo e ripeto la verifica
    Allora il problema di sorgente è visibile e la copia installata è ancora utilizzabile
    E Ferie non viene installato al posto di Orari

  Schema dello scenario: M-766 Applicare la politica <politica>
    Dato un repository QA con v1, v2 stabile, una prerelease più recente e un commit C successivo
    Quando seleziono <politica> in Updates and builds e imposto <riferimento>
    E salvo e controllo la riga
    Allora la distribuzione proposta corrisponde a <atteso>
    Quando applico e rileggo la stessa sorgente senza modifiche
    Allora la versione installata è quella scelta e il secondo piano è vuoto

    Esempi:
      | politica       | riferimento          | atteso     |
      | Latest release | nessun vincolo       | v2 stabile |
      | Latest commit  | nessun vincolo       | commit C   |
      | Pinned version | tag v1               | v1         |

  Scenario: M-767 Controllare i campi avanzati senza perdere la bozza
    Quando scelgo Pinned version e lascio vuoto il riferimento
    Allora Check source non può avviare il controllo
    Quando completo il riferimento e aggiungo due Prepared builds per lo stesso client
    E provo a salvare
    Allora il gruppo con l'errore rimane aperto
    Quando rimuovo il duplicato e salvo un percorso locale completo
    Allora la scheda riaperta mostra soltanto la variante valida

  Scenario: M-768 Controllo della singola riga e del singolo profilo
    Dato due plugin modificati su A e B
    Quando controllo solo Orari con Check Orari for updates
    Allora il controllo di sorgente riguarda Orari
    Quando richiedo dalla cella l'aggiornamento di Orari su A
    Allora il piano o l'azione è circoscritta a quella cella
    E in B e negli altri plugin le versioni non cambiano
    Quando rifaccio Check now
    Allora sono ancora proposte le operazioni rimanenti sulle altre celle

  Scenario: M-769 Rilevare un'installazione manuale e adottarla
    Dato una copia locale compatibile di Orari presente solo nel client A
    Quando rileggo l'inventario e consulto Installed, not in your list
    Allora la copia appare con nome e profilo corretti
    Quando la aggiungo alla lista e riapro Installed here
    Allora la riga è associata alla copia esistente senza crearne un'altra
    E Library non elenca più la stessa copia tra quelle esterne

  Scenario: M-770 Sostituzione di una copia preesistente
    Dato un'installazione manuale divergente su A e un nuovo plugin pronto su B
    Quando apro Review changes
    Allora la sostituzione è distinta dalla nuova installazione e richiede consenso
    Quando applico solo le altre modifiche
    Allora B riceve il plugin e l'impronta della copia manuale di A rimane identica
    Quando approvo esplicitamente la sostituzione in un nuovo piano
    Allora rimane una copia gestita su A e la successiva verifica è vuota

  @distruttivo
  Scenario: M-771 Rimozioni miste e conferma cumulativa
    Dato due rimozioni da confermare e una installazione indipendente
    Quando apro Review e scelgo Apply without uninstalling
    Allora viene eseguita solo l'installazione
    E il prossimo controllo riporta ancora le due rimozioni
    Quando confermo il pulsante che indica due disinstallazioni
    Allora entrambe spariscono dall'inventario dei client
    E nessun altro plugin o file personale è stato rimosso

  @distruttivo
  Scenario: M-772 Togliere una voce dalla lista o disinstallarla
    Dato una copia attiva e politica di conservazione
    Quando rimuovo solo la voce di Library e ricontrollo il profilo
    Allora il file e la skill esistono ancora in Installed here
    Quando riassocio il plugin e ne approvo la rimozione dal profilo QA
    Allora la sessione nuova non offre più la skill
    E una verifica senza modifiche non propone una seconda disinstallazione

  Schema dello scenario: M-773 Resistere a <errore> durante il controllo
    Dato una versione integra e attiva su A
    Quando preparo <errore> per il nuovo pacchetto e uso Check now
    Allora la riga o Review espone il motivo e distingue i profili non pronti
    E la copia valida continua a funzionare e non vengono mostrate credenziali
    Quando ripristino la sorgente e ripeto
    Allora il blocco scompare e la nuova versione è verificabile

    Esempi:
      | errore                              |
      | manifest malformato                 |
      | repository privato senza accesso    |
      | commit fissato inesistente          |
      | variante assente per il client      |
      | percorso di origine non raggiungibile |
      | archivio con digest errato          |

  Scenario: M-774 Confrontare tabella e schede su una libreria lunga
    Dato dodici plugin con nomi lunghi, tre profili e una cella Turned off
    Quando percorro le righe con la tastiera e filtro per una parte della sorgente
    Allora sono riportati numero filtrato, totale e stati dei soli profili corrispondenti
    Quando restringo fino alla vista a schede
    Allora ciascuna azione mantiene il nome accessibile di plugin e profilo
    E Turned off non diventa Not available
    Quando riapro e chiudo il dettaglio
    Allora la tastiera torna alla riga o al comando di partenza

  Scenario: M-775 Pianificare una reinstallazione senza applicare aggiornamenti estranei
    Dato Orari installato su due profili abilitati e Ferie con un proprio aggiornamento in sospeso
    Quando apro Orari, Other actions e Plan a reinstall
    Allora la revisione elenca le copie di Orari interessate e non include Ferie
    Quando annullo e ricontrollo il client
    Allora entrambe le versioni di Orari sono identiche alle iniziali
    Quando ripeto e confermo
    Allora ciascun profilo ha una sola copia funzionante di Orari
    E l'aggiornamento di Ferie rimane disponibile separatamente

  Scenario: M-776 Chiudere un pannello con campi modificati
    Dato il nome modificato nella scheda di un profilo già registrato
    Quando premo Escape mentre scrivo nel campo non vuoto
    Allora non perdo il valore digitato
    Quando attivo Cancel e scelgo Keep editing
    Allora i dati non salvati sono ancora presenti
    Quando confermo Discard changes e riapro la stessa colonna
    Allora ritrovo soltanto il nome persistito e nessuna nuova registrazione

  Scenario: M-777 Aggiornare una sorgente già salvata
    Dato Orari ha una variante locale preparata per A
    Quando modifico Source e salvo senza modificare il nome
    Allora la variante della vecchia origine non è più candidata all'installazione
    Quando uso Other actions e Check for updates
    Allora il percorso proposto proviene esclusivamente dalla nuova sorgente
    E l'installazione precedente rimane intatta fino all'applicazione

  @distruttivo
  Scenario: M-778 Gestire una riga cancellata da un secondo operatore
    Dato il pannello di Orari aperto
    Quando il secondo client QA rimuove la riga dal registro e la finestra riceve lo stato aggiornato
    Allora il pannello spiega che il plugin non è più nella lista e consente di chiuderlo
    Quando chiudo il pannello
    Allora il focus raggiunge il contenuto della pagina senza cercare il pulsante scomparso
    E la riga non viene ricreata dal pannello obsoleto

  Schema dello scenario: M-779 Parità fra gestione e funzionalità nativa per <risorsa>
    Dato un plugin QA con <risorsa> e il profilo <client> abilitato
    Quando applico l'installazione e avvio una sessione pulita con il simulatore locale
    Allora <riscontro>
    Quando aggiorno a una versione che rimuove solo quella risorsa e riavvio il client
    Allora l'integrazione rimossa non è più offerta
    E le altre risorse e i file personali rimangono integri

    Esempi:
      | risorsa                     | client      | riscontro                                                        |
      | hook SessionStart           | Claude Code | il file di controllo riceve una sola riga con il marcatore v1     |
      | comando esplicito           | Claude Code | invocandolo per nome arriva al simulatore la descrizione corretta |
      | server MCP inerte           | Codex       | tools/list lo elenca e una singola invocazione restituisce il marcatore QA |
      | due skill distinte          | Pi          | entrambe le descrizioni sono presenti una sola volta nella richiesta |
      | plugin locale               | OpenCode    | la sessione vede il plugin e la configurazione preesistente       |
