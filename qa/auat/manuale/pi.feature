# language: it
@manuale @windows @plugins @pi
Funzionalità: Sincronizzare pacchetti Pi e verificare le risorse caricate dal profilo scelto

  Contesto:
    Dato un ambiente Windows isolato con Pi 1.12.0 e il campione Orari descritto nel playbook AUAT
    E in Plugins → Library ho aggiunto con Add harness i profili Pi A e Pi B con cartelle distinte
    E sono partito dalla lista vuota con Automatic sync su Off e la politica che conserva i plugin fuori lista
    E ho registrato i valori personali di A e le impronte dei settings.json di A, B e del progetto QA

  Schema dello scenario: M-870 Rivedere Orari da <origine> e verificarne il caricamento solo su A
    Quando apro Add plugin
    E indico <origine> nel campo Source
    E scelgo Check source
    Allora Included comprende Pi
    Quando imposto Name a Orari
    E seleziono solo Pi A in Install on
    E confermo con Add plugin
    E scelgo Check now
    E a controllo finito apro Review
    Allora Review changes propone un solo Install di Orari 1.0.0 con la cartella di A
    Quando raggiungo Cancel con Tab
    E premo Invio
    Allora il dialogo si chiude e i due settings.json sono invariati
    Quando riapro Review
    E scelgo Apply 1 change
    E al termine ripeto Check now
    Allora l'intestazione di Pi A indica In sync e la cella di Orari mostra la spunta e 1.0.0
    E in packages di A compare un solo percorso assoluto per Orari
    E il percorso contiene il pacchetto 1.0.0 e non coincide con la sorgente
    Quando apro una nuova sessione Pi su A
    Allora il completamento offre /qa-orari, /skill:turni-qa e /turni-riepilogo
    Quando invoco /qa-orari
    Allora appare una sola notifica "ORARI-1"
    E le preferenze di A, il profilo B e le impostazioni del progetto QA sono rimasti invariati

    Esempi:
      | origine                |
      | la cartella Città QA   |
      | la cartella Rilascio   |

  Scenario: M-871 Conservare i filtri di un oggetto in packages durante un aggiornamento
    Dato Orari 1.0.0 installato tramite Library solo su A
    E nella sua voce di packages ho mantenuto il percorso in source e impostato skills, prompts e themes a liste vuote
    E extensions consente soltanto extensions/orari.js
    Quando sostituisco la sorgente con Orari 2.0.0
    E scelgo Check now
    E a controllo finito apro Review
    Allora vedo un solo Update per A dalla 1.0.0 alla 2.0.0
    Quando approvo l'aggiornamento
    Allora nella voce di Orari cambia solo source e il nuovo percorso contiene la versione 2.0.0
    E in packages non è rimasto il vecchio percorso
    Quando avvio Pi su A
    E invoco /qa-orari
    Allora leggo "ORARI-2" una sola volta e non vedo "ORARI-1"
    E il completamento non offre /skill:turni-qa né /turni-riepilogo
    Quando torno in Plugins → Workflows
    E seleziono Pi A
    E scelgo Refresh
    Allora leggo "No automatic skills available" per quel profilo

  Scenario: M-872 Rifiutare il piano se Pi ha cambiato i filtri dopo Check now
    Dato Orari 1.0.0 installato su A e Review aperta sull'aggiornamento alla 2.0.0
    Quando imposto extensions a lista vuota nella voce di Orari mantenendo il percorso esistente in source
    E confermo il piano rimasto aperto
    Allora Mukade segnala il rifiuto del piano e la registrazione punta ancora alla 1.0.0
    E il filtro esterno è intatto
    Quando ripeto Check now
    E a controllo finito apro Review
    E approvo l'aggiornamento per A
    Allora packages contiene solo la nuova voce di Orari con extensions vuoto
    Quando apro una nuova sessione Pi su A
    Allora il completamento offre /skill:turni-qa ma non /qa-orari

  Scenario: M-873 Riconoscere una cartella relativa senza adottare le sorgenti remote di Pi
    Dato A contiene Orari in locale con la voce "./orari" e due voci esterne npm e Git del laboratorio
    E la cartella corrente di Mukade non contiene orari e Pi rimane chiuso
    Quando scelgo Check now
    Allora in Installed, not in your list la voce "./orari" riporta la versione 1.0.0 e permette Add to my list
    E per le due sorgenti remote leggo la provenienza senza il pulsante Add to my list
    Quando scelgo Add to my list per "./orari"
    Allora soltanto la copia locale è in lista su A
    E le tre voci di packages mantengono ordine, valori e filtri senza un quarto percorso

  Schema dello scenario: M-874 Bloccare la scrittura se settings.json contiene <errore>
    Dato Orari 1.0.0 installato su A e la versione 2.0.0 disponibile
    E ho conservato una copia valida delle impostazioni di A
    Quando preparo <errore> in A
    E registro l'impronta del file difettoso
    E scelgo Check now
    Allora Library segnala il problema sul profilo A e non offre l'aggiornamento su A
    E il file difettoso ha la stessa impronta e la copia 1.0.0 è intatta
    Quando ripristino il file valido
    E ripeto Check now
    E a controllo finito apro Review
    Allora Review offre un solo aggiornamento alla versione 2.0.0 per A

    Esempi:
      | errore                                  |
      | JSON troncato                           |
      | packages come stringa invece di un array |
      | un oggetto di packages senza source      |

  Scenario: M-875 Adottare la vecchia copia rimasta su A senza raddoppiare i comandi
    Dato Orari 1.0.0 installato tramite Library solo su A
    Quando apro Other actions nei dettagli di Orari
    E scelgo Remove from my list
    E confermo con Remove Orari
    Allora la riga scompare e il percorso della 1.0.0 resta in packages
    Quando aggiorno la sorgente alla versione 2.0.0
    E apro Add plugin
    E indico la stessa sorgente
    E imposto Name a Orari
    E seleziono solo Pi A
    E confermo con Add plugin
    E scelgo Check now
    Allora Library segnala la copia da adottare e packages contiene ancora solo il percorso della 1.0.0
    Quando scelgo Adopt as Orari sulla vecchia copia
    E ripeto Check now
    E a controllo finito apro Review
    E approvo il solo aggiornamento di Orari su A
    Allora la lista di Pi su A mostra una sola registrazione di Orari e la cartella contiene la 2.0.0
    Quando riapro Pi su A
    E invoco /qa-orari
    Allora appare solo "ORARI-2" e non ci sono comandi duplicati con suffissi numerici

  @lunga
  Scenario: M-876 Ripristinare la registrazione semplice senza reagire alle sessioni
    Dato Orari 1.0.0 installato su A come percorso senza filtri
    E ho attivato Automatic sync, installazione, ripristino e osservazione delle impostazioni locali
    E il primo controllo è terminato e non ci sono scadenze orarie nei prossimi due minuti
    Quando aggiungo una sessione sintetica valida in sessions di A
    E osservo Activity per 45 secondi
    Allora non parte una sincronizzazione di plugin
    Quando tolgo da packages di A solo la stringa di Orari senza toccare la copia gestita
    Allora entro 60 secondi Activity mostra una sincronizzazione di plugin
    E in packages ricompare una sola volta lo stesso percorso
    E le preferenze di A e l'impronta di settings.json di B sono invariate

  @distruttivo
  Scenario: M-877 Separare la deselezione dalla rimozione della registrazione di Pi
    Dato Orari 1.0.0 installato su A come unico pacchetto del profilo
    E ho sospeso Pi B nella Library
    Quando deseleziono A in Install on
    E salvo Orari
    E scelgo Check now
    Allora la cella indica Still installed e packages contiene ancora il percorso di Orari
    Quando il laboratorio abilita la rimozione con revisione per A
    E ripeto Check now
    E a controllo finito apro Review
    Allora leggo una sola rimozione per A
    Quando annullo la revisione
    Allora il percorso rimane registrato
    Quando riapro Review
    E confermo la rimozione indicata
    Allora in packages di A non c'è più il percorso di Orari
    Quando riapro Pi sul profilo A
    Allora il completamento non offre più /qa-orari
    E le altre impostazioni di A, il progetto QA e B sono invariati

  Scenario: M-878 Distinguere una semplice estensione da una variante Pi esplicita
    Dato un pacchetto con due soli file, extensions/orari.js e package.json con name, version e type senza chiave pi
    Quando indico la cartella in Add plugin
    E scelgo Check source
    Allora il controllo non propone una variante Pi e nessun profilo è cambiato
    Quando aggiungo al manifesto soltanto "pi": {"extensions":["./extensions/orari.js"]}
    E ripeto Check source
    Allora Pi compare in Included e il pacchetto non è ancora installato

  Scenario: M-879 Installare da Library la variante Pi di un archivio già preparato
    Dato un archivio QA Turni.mp con un solo input e una variante Pi 1.2.3 con la skill turni-archivio
    E ho registrato l'impronta di Turni.mp
    Quando scelgo Turni.mp in Add plugin
    E uso Check source
    Allora Pi compare in Included e la lista dei pacchetti di A è ancora vuota
    Quando seleziono solo Pi A
    E confermo con Add plugin
    E scelgo Check now
    E a controllo finito apro Review
    E approvo la singola installazione per A
    E apro una sessione Pi su A
    Allora il completamento offre /skill:turni-archivio e la cartella registrata contiene il manifesto 1.2.3
    E l'archivio conserva l'impronta iniziale e B è invariato

  Schema dello scenario: M-880 Evitare il ripristino automatico senza filtri con <ricevuta>
    Dato Orari su A con extensions a lista vuota e <ricevuta>
    E la sincronizzazione automatica include installazione, ripristino e osservazione locale
    Quando tolgo l'intera voce di Orari da packages
    E attendo il controllo locale
    Allora Mukade richiede una revisione per A senza aggiungere un percorso privo di filtri
    Quando apro la revisione
    Allora per Orari vedo <stato>
    Quando <scelta>
    E confermo il ripristino di Orari
    Allora in packages trovo un solo oggetto per Orari con extensions a lista vuota
    Quando apro una nuova sessione Pi su A
    Allora il completamento offre /skill:turni-qa ma non /qa-orari

    Esempi:
      | ricevuta                                     | stato                             | scelta                                          |
      | una ricevuta che conserva il filtro osservato | il filtro extensions vuoto        | mantengo i filtri proposti                      |
      | una ricevuta precedente senza dati sui filtri | tutte le quattro caselle spente   | seleziono solo Allow skills                     |

  @simulatore
  Schema dello scenario: M-881 Risolvere e installare una sorgente Pi fissata tramite <tipo>
    Dato il simulatore locale rende disponibile Orari 1.0.0 come <origine>
    Quando apro Add plugin
    E inserisco <origine> in Source
    E scelgo Check source
    Allora l'anteprima identifica Pi, il nome originale e <riferimento>
    E il marcatore di postinstall è assente e i profili sono intatti
    Quando seleziono solo Pi A
    E confermo con Add plugin
    E scelgo Check now
    E a controllo finito apro Review
    Allora Review indica l'origine, l'impronta del pacchetto e il percorso del profilo A
    Quando approvo l'installazione
    E al termine ripeto Check now
    Allora Pi A ha una sola registrazione locale con i file esaminati e il piano è vuoto
    E il log dei processi e il marcatore non indicano esecuzioni di postinstall
    E il simulatore non ha ricevuto richieste di aggiornamento di altri pacchetti

    Esempi:
      | tipo | origine                                                          | riferimento                |
      | npm  | npm:@qa/orari@1.0.0                                              | la versione esatta 1.0.0   |
      | Git  | git:github.com/qa/orari@SHA_QA                                   | il commit completo fornito |

  @simulatore
  Schema dello scenario: M-882 Conservare la versione attiva se il pacchetto remoto presenta <problema>
    Dato Orari installato da npm:@qa/orari@1.0.0 solo su A con extensions a lista vuota
    E ho registrato il valore di packages e l'impronta della copia installata
    E il simulatore presenta <problema> per npm:@qa/orari@2.0.0
    Quando apro i dettagli di Orari
    E cambio Source in npm:@qa/orari@2.0.0
    E salvo la modifica
    E scelgo Check now
    Allora il log del simulatore mostra una richiesta per la versione 2.0.0
    E la sorgente indica il motivo del blocco senza offrire la sostituzione su A
    E il valore di packages e l'impronta della copia 1.0.0 sono invariati
    E il log dei processi e il marcatore non indicano esecuzioni di postinstall

    Esempi:
      | problema                                                 |
      | un archivio npm con impronta diversa da quella dichiarata |
      | un collegamento verso un file esterno al pacchetto       |
      | una dipendenza di esecuzione assente dalla copia locale   |
      | la dipendenza a presente alla 1.0.0 ma richiesta alla 2.0.0 |
      | la dipendenza a con main dist/index.js assente             |

  @lunga
  Scenario: M-883 Trovare Pi mentre una sincronizzazione attende un altro client
    Dato un profilo Pi standard sul PC del laboratorio distinto da Pi A e Pi B
    E una scansione di Codex trattenuta come in M-408
    E un aggiornamento della sorgente di prova che farà avanzare la revisione del registro
    Quando attivo la sincronizzazione automatica
    E attendo il segnale che Codex sta preparando la risposta
    E apro Add harness
    Allora Looking… termina prima che Codex risponda
    E in Found on this computer vedo Pi con la cartella e il programma del profilo standard
    Quando scelgo quel profilo
    Allora Harness details mostra Pi e i percorsi trovati
    Quando confermo Add harness
    E rilascio la risposta di Codex
    Allora la lista mostra una sola colonna per il nuovo profilo
    E non vedo Registry is busy né un errore di attesa della CLI

  @simulatore
  Scenario: M-884 Adottare una dichiarazione npm esistente prima di registrare la copia locale
    Dato in packages di A esiste la voce {"source":"npm:@qa/orari@1.0.0","extensions":[]}
    E Pi rimane chiuso durante la preparazione
    E il simulatore rende disponibile npm:@qa/orari@2.0.0
    Quando aggiungo in Library la sorgente npm:@qa/orari@2.0.0 col nome Orari per il solo A
    E scelgo Check now
    Allora la voce npm esistente offre Adopt as Orari
    E la lista dei pacchetti di A contiene ancora solo la dichiarazione filtrata della 1.0.0
    Quando scelgo Adopt as Orari
    E ripeto Check now
    E a controllo finito apro Review
    E approvo l'aggiornamento alla 2.0.0
    Allora packages di A contiene un solo oggetto con percorso locale ed extensions vuoto
    Quando apro una nuova sessione Pi su A
    Allora il completamento offre /skill:turni-qa ma non /qa-orari

  Scenario: M-885 Mantenere autoload disattivato e contare una sola volta il ripristino
    Dato Orari 1.0.0 installato solo su A
    E ho sostituito il percorso in packages con un oggetto con lo stesso source e autoload a false
    E ho eseguito Check now con la voce ancora presente
    Quando attivo il ripristino automatico con osservazione locale
    E tolgo la voce da packages di A
    E attendo il controllo locale
    Allora packages di A è ancora vuoto
    Quando disattivo Automatic sync
    E aggiungo B in Install on di Orari lasciando selezionato A
    E salvo e scelgo Check now
    E apro Review per tutta la lista
    Allora vedo Restore per A con autoload a false e Install per B
    E il pulsante dice "Apply 1 change and restore 1 Pi registration"
    Quando confermo le due operazioni
    Allora in A trovo un solo oggetto con autoload a false e in B un solo percorso
    Quando apro una nuova sessione Pi su ciascun profilo
    Allora solo su B trovo /qa-orari e /skill:turni-qa

  Scenario: M-886 Lasciare in sospeso un aggiornamento quando è autorizzato solo il ripristino
    Dato Orari 1.0.0 installato su A senza filtri
    E ho attivato Automatic sync con Restore missing or disabled managed copies
    E ho disattivato Install and update selected plugins
    E ho chiuso Mukade con Quit Mukade
    Quando preparo Orari 2.0.0 nella sorgente locale e tolgo la voce da packages di A
    E riapro Mukade e attendo il controllo automatico di avvio
    Allora packages di A è ancora vuoto
    Quando apro Review per A
    Allora vedo la 2.0.0 in attesa di conferma
    Quando confermo l'installazione
    Allora in A trovo una sola copia di Orari 2.0.0 e B è invariato

  @simulatore
  Schema dello scenario: M-887 Riconoscere <origine> prima di aggiungere una seconda copia
    Dato Orari 1.0.0 registrato su A con source "<origine>" e autoload a false
    E Pi rimane chiuso durante la preparazione
    Quando aggiungo in Library la sorgente <pin> per il solo A
    E scelgo Check now
    Allora la voce esistente offre Adopt as Orari e non è prevista una seconda installazione
    Quando scelgo Adopt as Orari
    E dopo Check now approvo l'aggiornamento in Review
    Allora packages contiene un solo oggetto con il percorso locale aggiornato e autoload a false

    Esempi:
      | origine                            | pin                              |
      | ssh://git@github.com/qa/orari.git  | git:github.com/qa/orari@SHA_QA   |
      | orari                              | npm:@qa/orari@2.0.0              |

  @simulatore
  Scenario: M-888 Correggere il manifesto illeggibile prima di risolvere una copia locale
    Dato Orari 1.0.0 nella cartella orari del profilo A con source "orari"
    E il file orari/package.json contiene JSON incompleto
    Quando aggiungo in Library la sorgente npm:@qa/orari@2.0.0 per A
    E scelgo Check now
    Allora il blocco indica package.json e la registrazione di A rimane invariata
    Quando ripristino il manifesto originale e ripeto Check now
    Allora la voce esistente offre Adopt as Orari e nessuna seconda copia viene installata
