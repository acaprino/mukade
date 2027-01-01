# language: it
@manuale @ricerca
Funzionalità: Indice, esempi interattivi e ricerca trasversale

  Contesto:
    Dato il profilo QA con la sessione degli orari e la sala qa-rosso
    E il membro ponte ha inviato "caffè della stazione" in qa-rosso
    E la rete esterna è disabilitata

  Scenario: M-620 Seguire un collegamento interno e sostituire il ramo della cronologia
    Quando apro Help e seguo un collegamento a una sezione del manuale
    Allora il titolo della sezione è visibile e l'indice seleziona la guida di arrivo
    Quando torno con Back e scelgo Troubleshooting
    Allora Forward è disabilitato
    E Help home rimane disponibile

  Scenario: M-621 Confermare la destinazione esterna senza aprire il browser
    Quando seguo il link alla release Windows da Desktop guide
    Allora il dialogo External link mostra l'indirizzo HTTPS di GitHub
    Quando copio l'indirizzo e lo incollo in un editor vuoto offline
    Allora il testo coincide con quello mostrato
    E non è partito alcun browser esterno
    Quando esco con Escape
    Allora Desktop guide è ancora la pagina corrente

  Scenario: M-622 Cercare nella singola guida da una finestra stretta
    Dato la guida desktop aperta con l'indice nascosto
    Quando scrivo "session" in Find in document
    E avanzo due volte e torno una volta
    Allora il contatore indica la seconda occorrenza della stessa guida
    Quando apro Index e cerco "mukade chat rooms" fra virgolette
    E premo Invio sul primo risultato
    Allora l'indice lascia posto al documento con il comando selezionato visibile

  Schema dello scenario: M-623 Copiare una ricetta per <shell> con caratteri speciali
    Dato una ricetta interattiva che accetta Folder
    Quando scrivo "D:\QA\Caffè d'inverno (1)" nel campo Folder
    E scelgo <shell> e copio l'esempio in un editor vuoto
    Allora il comando contiene un solo argomento cartella delimitato come <forma>
    E nessun segnaposto Folder è rimasto da sostituire
    E nessun terminale è stato aperto né alcun file scritto

    Esempi:
      | shell      | forma                                      |
      | PowerShell | apici singoli con apostrofo raddoppiato    |
      | Bash       | apici singoli con interruzione per l'apice |

  Schema dello scenario: M-624 Impedire di copiare una ricetta con <problema>
    Dato una ricetta con il campo <campo> e gli altri campi validi
    Quando sostituisco il valore del campo con "<valore>"
    Allora il campo segnala <motivo> e la copia resta indisponibile
    Quando correggo il campo con "<correzione>"
    Allora la copia è disponibile e riporta il valore corretto

    Esempi:
      | problema           | campo            | valore               | motivo             | correzione           |
      | data inesistente   | Start time (UTC) | 2026-02-29T01:00:00Z | data UTC non valida | 2026-02-28T01:00:00Z |
      | nome iniziale errato | Room name      | _sala                | sintassi del nome  | sala-1               |
      | possibile opzione  | Session ID       | --help               | trattino iniziale  | 1234abcd             |
      | virgolette curve   | Prompt           | “ciao”               | caratteri vietati  | ciao                 |

  @rapida
  Schema dello scenario: M-625 Aprire il risultato <tipo> dalla ricerca globale
    Dato la conversazione degli orari caricata
    Quando apro Search everything con Ctrl+Shift+F
    E seleziono <ambito> e scrivo la frase "<frase>" fra virgolette
    E porto il cursore con le frecce sulla riga del gruppo <tipo>
    E premo Invio
    Allora il dialogo si chiude
    E <destinazione>

    Esempi:
      | tipo              | ambito   | frase             | destinazione                                              |
      | Rooms             | Rooms    | qa-rosso          | Chat apre qa-rosso                                        |
      | Members           | Members  | ponte             | il dettaglio della sala mostra il membro ponte            |
      | Messages          | Messages | CAFFE DELLA       | la sala mostra il messaggio accentato della stazione      |
      | Sessions          | Sessions | modulo degli orari| Sessions seleziona il progetto e l'ID corrispondenti      |
      | Open conversation | Sessions | Ho corretto       | Conversation scorre alla risposta sugli orari             |
      | Help              | Help     | mukade chat rooms | Help porta al comando, anche se la guida era già aperta    |

  Scenario: M-626 Applicare i limiti per gruppo senza perdere l'identità delle righe
    Dato 42 sessioni con "atlante" nel titolo e ID distinti e nessuna conversazione aperta
    Quando cerco "atlante" fra virgolette in All
    Allora il gruppo Sessions presenta 5 risultati distinti
    Quando restringo a Sessions
    Allora il gruppo offre 40 risultati distinti
    Quando dal primo risultato premo Freccia su e poi Invio
    Allora si apre l'ID dell'ultimo risultato mostrato

  Scenario: M-627 Recuperare un messaggio oltre la prima pagina evitando duplicati
    Dato una sala attiva con più pagine e il testo univoco "segnale672" nella pagina successiva
    Quando cerco "segnale672" in Messages senza caricare la pagina nella sala
    Allora la ricerca letterale mostra l'evento remoto del servizio locale una volta
    Quando apro il risultato, carico la cronologia e ripeto la ricerca
    Allora riconosco lo stesso ID una sola volta fra gli eventi già letti e quelli recuperati

  Scenario: M-628 Limitare l'indice delle conversazioni private
    Dato una sessione chiusa con il marcatore "riservato281" solo nella risposta
    Quando cerco la frase esatta in Sessions da Search everything
    Allora il corpo della conversazione chiusa non produce un risultato
    Quando apro quella conversazione e ripeto la ricerca globale
    Allora il gruppo Open conversation contiene il marcatore
    E selezionarlo porta a quella risposta

  Scenario: M-629 Mantenere i risultati validi quando una fonte manca
    Dato un archivio non selezionato che diventa illeggibile dopo l'inventario
    Quando cerco il titolo degli orari in All
    Allora il nome dell'archivio indisponibile compare nello stato
    E il risultato di Claude Code rimane apribile
    Quando cambio rapidamente la query da "orari" a "biciclette"
    Allora dopo la fine della ricerca compare il risultato delle biciclette
    E la risposta tardiva della prima query non sostituisce la selezione

  Scenario: M-630 Usare BM25 quando manca il modello locale
    Dato una copia QA senza risorse Potion
    Quando cerco la frase "modulo degli orari" nella ricerca globale
    Allora vedo il risultato della sessione con indicazione BM25 only
    E non sono state fatte richieste a provider
    Quando ripeto sulla distribuzione completa dopo il caricamento del modello
    Allora lo stato indica Semantic + BM25 e la frase continua a trovare la sessione

  Scenario: M-631 Priorità delle venti sale nella ricerca dei messaggi
    Dato esattamente venti sale aperte e una chiusa con un messaggio univoco per sala
    Quando cerco in Messages il marcatore esclusivo della sala chiusa
    Allora quel messaggio resta fuori dall'istantanea
    Quando cerco per nome la sala chiusa in Rooms e la apro
    Allora posso ritrovare quel messaggio con Ctrl+F nella cronologia caricata
