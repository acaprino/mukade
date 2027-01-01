# language: it
@manuale @chat @agenti
Funzionalità: Lancio, permessi, incarichi, osservazione e Replay

  Contesto:
    Dato la sala QA aperta con desk come host lead, opera come worker e ponte come peer
    E i client usano solo profili fittizi e il simulatore locale
    E registro ID dei membri, degli eventi e dei processi di prova

  @rapida
  Schema dello scenario: M-720 Avviare <client> in attesa di menzione
    Dato <client> installato e l'eventuale requisito <requisito> già soddisfatto nel profilo QA
    Quando premo L e scelgo <client>, Peer e Wait for an @mention
    E indico 300 secondi e una cartella QA con spazi
    Allora il comando proposto riporta client, sala, ruolo, intervallo e attesa
    Quando confermo Launch
    Allora Members mostra un nuovo membro in Waiting for an @mention
    E il simulatore non ha ricevuto ancora una richiesta di modello
    Quando invio una menzione soltanto a quel membro
    Allora parte un turno nello stesso checkout e ricevo una sola risposta con il marcatore concordato
    E il membro mostra Listening durante l'ascolto successivo
    Quando interrompo il terminale QA con Ctrl+C
    Allora il membro non è più destinatario attivo e non resta un processo figlio della prova

    Esempi:
      | client             | requisito                     |
      | Claude Code        | configurazione QA              |
      | Codex              | autorizzazione hook di Mukade  |
      | OpenCode           | configurazione QA              |
      | Pi                 | configurazione QA              |
      | Hermes             | plugin Mukade in Hermes        |
      | DeepSeek Harness   | configurazione QA              |
      | Antigravity CLI    | configurazione QA              |

  Scenario: M-721 Entrata immediata e scadenza dell'ascolto
    Quando apro Launch agent
    Allora Start now e Peer sono selezionati e Launch attende una cartella
    Quando scelgo una cartella reale QA, un ascolto di 1 secondo e avvio un agente che rimane aperto
    Allora il primo turno parte senza menzioni e l'utente vede l'avviso sui crediti prima della conferma
    Quando termina l'ascolto successivo alla risposta
    Allora Members mostra Idle · listening ended per il processo ancora aperto
    E l'assenza di ascolto non viene registrata come un errore

  Scenario: M-722 Fallimento del lancio prima della prima risposta
    Quando scelgo una cartella QA rimossa dopo la selezione e confermo Launch
    Allora leggo l'errore nel dialogo e posso modificare la cartella
    E non risulta una risposta del modello né un agente attivo inesistente
    Quando correggo il percorso e riprovo
    Allora osservo una sola nuova appartenenza attiva

  Schema dello scenario: M-723 Stato finale del processo per <evento>
    Dato un agente avviato con terminale controllato
    Quando provoco <evento>
    Allora il dettaglio indica "<stato>" e la sessione associata rimane consultabile se già creata
    E l'agente non appare tra i nuovi destinatari di To
    E la menzione digitata manualmente lo indica come non disponibile

    Esempi:
      | evento                                       | stato       |
      | uscita regolare del programma                | Exited      |
      | interruzione registrata con Ctrl+C           | Interrupted |
      | errore del processo dopo l'ingresso          | Failed      |

  Scenario: M-724 Modificare un ruolo solo dopo revisione
    Quando apro Swarm, seleziono ponte e propongo Worker
    Allora Review permissions indica sala, host, ruolo attuale e nuovo ruolo
    Quando annullo
    Allora Members continua a mostrare peer dopo l'aggiornamento
    Quando confermo la stessa scelta con Apply Worker
    Allora Members e il grafo mostrano worker
    E una nuova istruzione indirizzata a ponte produce un incarico
    E i messaggi precedenti conservano i ruoli storici e i permessi locali non cambiano

  Schema dello scenario: M-725 Escludere la gestione del membro quando <vincolo>
    Dato <vincolo>
    Quando scelgo il membro in Swarm e nel pannello Members
    Allora posso leggere ruolo e dati storici disponibili
    E non posso confermare un cambio di ruolo o il ritiro di quel membro
    E nel registro non nasce alcun evento amministrativo

    Esempi:
      | vincolo                                      |
      | la finestra non è entrata come host          |
      | la sala è chiusa                             |
      | il membro scelto è l'host stesso             |
      | il membro ha già lasciato la sala            |

  Scenario: M-726 Revocare l'accesso a un agente
    Quando scelgo Retire member… su opera e annullo
    Allora opera può ancora ricevere un messaggio
    Quando ripeto e confermo il nome di opera nella sala QA
    Allora il vecchio identificatore non può più scrivere
    E il registro conserva le risposte storiche e la data di uscita
    E ponte riceve ancora messaggi

  Scenario: M-727 Seguire due incarichi e la risoluzione di un blocco
    Dato due worker con identificatori distinti
    Quando invio la stessa istruzione a entrambi
    E il primo risponde done e il secondo blocked con il motivo "manca il campione"
    Allora la lista degli incarichi distingue i due esiti sullo stesso ID di istruzione
    E il blocco e il suo motivo compaiono anche in Conversation senza filtri
    Quando seguo il contatore pending
    Allora Replay seleziona l'istruzione ancora aperta
    Quando il secondo completa il lavoro
    Allora non rimane alcun incarico attivo per quell'evento

  Schema dello scenario: M-728 Seguire una freccia di tipo <legame>
    Dato nel grafo esiste <origine>
    Quando attivo la freccia di tipo <legame>
    Allora <esito>
    E il corpo privato della sessione osservata non compare né nei nodi né nella legenda

    Esempi:
      | legame       | origine                                     | esito                                                              |
      | scambio      | un messaggio diretto di ponte a opera        | Replay seleziona il relativo evento e Show in chat apre il testo    |
      | assegnazione | un compito di desk per opera                 | Replay mostra l'istruzione originale con il destinatario corretto  |
      | osservazione | un'osservazione confermata da un observer   | è selezionato l'osservatore con l'ora dell'ultima conferma          |

  Scenario: M-729 Filtrare e riprodurre solo gli eventi mostrati
    Dato quattro messaggi "rosso" alternati a eventi di sistema di cui due scritti da ponte
    Quando apro Replay e filtro per Messages, ponte e la frase "rosso"
    Allora vedo solo due eventi in ordine cronologico
    Quando porto Replay position all'inizio
    Allora Previous event è disabilitato e l'indicatore è 1 / 2
    Quando premo J e poi K
    Allora passo all'ultimo e poi al primo senza selezionare un evento nascosto
    Quando avvio Play from here e raggiungo la fine
    Allora il cursore si ferma a 2 / 2 con Next event disabilitato
    Quando tolgo tutti i filtri
    Allora gli eventi di sistema sono di nuovo raggiungibili nel replay

  Scenario: M-730 Mettere in pausa e lasciare la vista
    Dato una cronologia di venti eventi con Replay position sul primo
    Quando avvio la riproduzione e uso Pause su un evento intermedio
    Allora cursore, riga e grafo indicano lo stesso ID
    Quando apro la seconda sala
    Allora nessun evento della prima sala avanza nella seconda
    E la legenda corrisponde ai membri della nuova sala
