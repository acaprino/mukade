# language: it
@manuale @sessioni
Funzionalità: Trovare, leggere e riconciliare gli archivi nativi

  Contesto:
    Dato Sessions nel laboratorio QA con istantanea dei file prima della prova
    E la sincronizzazione automatica disattivata

  @rapida
  Schema dello scenario: M-640 Lettura incrociata di <client>
    Dato un archivio sintetico leggibile di <client> in <formato> con due turni e ID noto
    Quando seleziono <client> e il progetto corretto
    E confronto Overview e Technical details con l'archivio di origine
    Allora titolo, ID, cartella e data rappresentano lo stesso record
    Quando entro in Conversation e apro il record nativo della seconda risposta
    Allora il testo corrisponde al secondo turno del campione
    E la destinazione <client> risulta <scrittura> nel piano di una sessione di un altro client
    E la lettura non ha aggiunto sessioni all'archivio

    Esempi:
      | client             | formato                         | scrittura    |
      | Claude Code        | JSONL di progetto               | selezionabile |
      | Codex              | rollout JSONL indicizzato       | selezionabile |
      | OpenCode           | database delle sessioni         | selezionabile |
      | Pi                 | JSONL con ramo attivo           | selezionabile |
      | Hermes             | state.db                        | selezionabile |
      | DeepSeek Harness   | archivio nativo della CLI       | selezionabile |
      | Antigravity CLI    | database della conversazione    | selezionabile |
      | Antigravity IDE    | conversazione locale leggibile  | esclusa       |
      | VS Code Copilot    | sessione locale del workspace   | esclusa       |

  Scenario: M-641 Prima scansione, seconda scansione e rimozione dall'elenco
    Dato una cartella fuori dai percorsi standard con una copia portatile e una sessione
    Quando scelgo Add sessions, Scan folder… e la cartella contenente la copia
    Allora la nuova installazione appare sotto Found by scan
    Quando ripeto con O e scelgo lo stesso percorso con diversa capitalizzazione
    Allora rimane una sola installazione con un solo risultato
    Quando scelgo Forget folder in Harnesses, By harness e ricarico Sessions
    Allora la cartella non compare più tra quelle aggiunte
    E il file della sessione è ancora presente con la stessa impronta

  Schema dello scenario: M-642 Risolvere <guasto> al livello corretto
    Dato <inizio>
    Quando apro Sessions e aspetto la conclusione della lettura
    Allora leggo "<stato>" e trovo il comando "<azione>"
    Quando ripristino il campione e uso "<azione>"
    Allora la conversazione sintetica torna selezionabile senza duplicati

    Esempi:
      | guasto        | inizio                                                       | stato                          | azione                |
      | inventario    | il servizio delle installazioni risponde con errore            | The stores could not be read    | Reload stores         |
      | elenco        | il servizio non riesce a elencare il profilo selezionato       | The sessions could not be read  | Retry                 |
      | archivio      | la voce di un profilo è marcata con errore database is locked  | database is locked             | Read the stores again |
      | conversazione | la lettura della prima conversazione aperta fallisce           | The conversation could not be read | Read it again     |

  Scenario: M-643 Distinguere installazione assente, profilo vuoto e ricerca vuota
    Dato un inventario QA senza installazioni riconosciute
    Quando apro Sessions
    Allora leggo "No installations found" con Scan folder
    Quando aggiungo un profilo portatile vuoto riconoscibile
    Allora l'elenco indica che quel profilo non contiene sessioni
    Quando vi copio una sessione, ricarico e filtro per "zzqxv9403" fra virgolette
    Allora il messaggio cita la query assente e non invita a registrare un'altra installazione

  Scenario: M-644 Ordinamento e conteggi per progetto
    Dato due sessioni nella cartella Alfa, una in Beta e una senza cartella
    Quando seleziono All
    Allora trovo quattro sessioni con le radici ordinate per ultimo aggiornamento decrescente
    Quando seleziono Unknown
    Allora rimane solo la riga senza cartella e manca Work on disk
    Quando seleziono Alfa e filtro con l'ID esatto di Beta
    Allora il filtro mostra zero righe
    Quando azzero il filtro
    Allora tornano solo le due righe di Alfa

  Scenario: M-645 Ripristinare la piega dell'albero dopo la ricerca di un figlio
    Dato una sessione padre con un fork, due subagenti e un nipote
    Quando chiudo il padre con Spazio e cerco il titolo esatto del nipote
    Allora il ramo del nipote si apre con gli antenati necessari
    E la riga del nipote rimane alla profondità originale
    Quando svuoto la ricerca
    Allora il padre torna chiuso e J salta alla radice successiva
    Quando riapro il ramo e seguo il padre da Lineage
    Allora Overview riporta due subagenti e un fork come figli diretti

  Scenario: M-646 Legami incompleti e righe senza titolo
    Dato una sessione senza titolo con padre esterno all'elenco
    Quando la seleziono tramite i primi otto caratteri dell'ID
    Allora il titolo di riserva contiene quel prefisso e "(no title)"
    Quando espando Technical details
    Allora Parent indica l'ID completo e "(not listed)"
    E Lineage non propone un collegamento inesistente

  Scenario: M-647 Lista virtuale e selezione durante il ricaricamento
    Dato un archivio di 1200 radici e nessun filtro
    Quando vado all'ultima riga con End e risalgo con Page Up
    E registro ID e posizione della riga attiva e premo R
    Allora la riga selezionata resta visibile dopo la lettura
    E il dettaglio mostra lo stesso ID
    Quando premo Home e poi Page Down
    Allora la selezione avanza di dieci righe senza scorrere il dettaglio

  Scenario: M-648 Anteprima limitata e cronologia intera
    Dato 75 turni con "alfa-001" solo nel primo e "omega-075" solo nell'ultimo
    Quando avvio con --turns 10 e apro Conversation
    Allora leggo 65 turni esclusi e il marcatore finale
    Quando cerco "alfa-001" fra virgolette
    Allora non ci sono corrispondenze
    Quando scelgo All
    Allora la ricerca attiva porta all'unica occorrenza del primo turno
    Quando riavvio con --turns 0 e riapro quella sessione
    Allora All è selezionato e il primo turno è ricercabile subito

  Scenario: M-649 Strumenti, allegati e record nativi oltre l'anteprima
    Dato una chiamata di strumento con risultato lungo, un errore e un allegato sintetico
    Quando espando la chiamata e il suo risultato in Conversation
    Allora nome, parametri, esito ed errore appartengono alla stessa chiamata
    E il blocco troncato indica come raggiungere Raw
    Quando uso Show the native records of this entry
    Allora Raw seleziona l'ID corretto e mostra il marcatore oltre il taglio dell'anteprima
    Quando cambio voce in Native records of
    Allora il JSON e l'identificatore seguono la nuova voce senza lasciare il precedente

  Scenario: M-650 Aggiornamento live senza perdere l'ultima lettura valida
    Dato una sessione live con il lettore aperto
    Quando il client aggiunge una risposta con marcatore nuovo
    Allora la risposta compare una sola volta senza R
    Quando rendo il file temporaneamente illeggibile durante l'aggiornamento
    Allora l'avviso di rilettura conserva la conversazione già caricata
    Quando ripristino l'accesso e scelgo Read it again
    Allora l'avviso scompare e leggo il turno più recente

  Scenario: M-651 Ignorare una risposta tardiva dopo un cambio di profilo
    Dato una prima sessione la cui lettura è sospesa dal simulatore
    Quando apro la seconda sessione di un altro profilo
    E rilascio la prima risposta dopo aver letto la seconda
    Allora intestazione, testo e Raw appartengono tutti alla seconda sessione
    E nella ricerca dei turni non è presente il marcatore della prima

  Schema dello scenario: M-652 Proteggere le azioni per <tipo>
    Dato <riga>
    Quando seleziono la riga e apro la palette
    Allora i comandi di Hop, Resume ed Export non sono attivabili
    Quando chiudo la palette
    Allora Overview mostra "<motivo>"
    E Conversation, Raw e Ask sono disabilitati
    E Start in… è <consegna>

    Esempi:
      | tipo       | riga                                                        | motivo            | consegna  |
      | ospitata   | una voce Codex hosted con checkout locale                  | Hosted by ChatGPT | presente  |
      | scomparsa  | una voce indicizzata senza file con cartella nota            | Cannot be read    | presente  |
      | senza sede | una voce illeggibile senza cartella                          | Cannot be read    | assente   |

  Scenario: M-653 Controllare i cambiamenti locali senza aggiornare il remoto
    Dato un progetto con repository pulito, worktree modificato e ramo con due commit non pubblicati
    Quando apro Work on disk senza rete
    Allora le righe a rischio segnalano modifiche e due commit assenti dai riferimenti remoti locali
    E il repository pulito non è marcato a rischio
    Quando ripristino il worktree e riapro la vista dopo la scadenza della cache di un minuto
    Allora il contatore delle modifiche scende mentre i due commit restano segnalati

  Scenario: M-654 Collegamento bidirezionale con un membro
    Dato una sessione legata al membro ponte di qa-rosso e un membro uscito in una sala chiusa
    Quando consulto In rooms
    Allora vedo due associazioni con ruolo e indicatori left e closed dove pertinenti
    Quando scelgo qa-rosso e dal membro ponte seguo la sua sessione
    Allora torno allo stesso ID nella stessa installazione anche con un filtro precedente
