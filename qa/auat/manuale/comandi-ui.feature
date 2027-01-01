# language: it
@manuale @ui @comandi @tastiera
Funzionalità: Raggiungere le funzioni dal punto in cui si trova l'utente

  Contesto:
    Dato la finestra Windows ampia sul profilo QA ripristinato con due sessioni, una sala e un harness locale
    E nessun editor, menu o dialogo attivo e nessun provider esterno collegato

  Schema dello scenario: M-860 Dalla schermata <partenza> a <voce> con la palette
    Dato che vedo <partenza>
    Quando premo Ctrl+K e cerco "<voce>"
    Allora posso selezionare la voce esatta "<voce>" relativa al comando "<id>"
    Quando la scelgo con Invio
    Allora la palette si chiude e <esito>
    Quando <uscita>
    Allora <ritorno>

    Esempi:
      | id                | partenza                              | voce                                         | esito                                                              | uscita                                          | ritorno                                                |
      | help-center       | Harnesses nella vista Portable        | Help and CLI examples, or return to work     | vedo Help e il suo indice                                         | premo F1                                        | rivedo Portable                                        |
      | search-everything | Sessions con la prima riga attiva     | Search rooms, members, messages and sessions | il cursore è nella ricerca Search everything                       | premo Escape                                    | la selezione iniziale è invariata                     |
      | chat              | Sessions con un filtro attivo         | Chat, or back to the sessions                | la vista attiva diventa Chat                                       | premo C                                         | il filtro di Sessions è invariato                     |
      | harnesses         | Sessions nella scheda Overview        | Harnesses, or back to the sessions           | posso filtrare le copie in Harnesses                               | premo M                                         | sono di nuovo in Sessions                             |
      | quick-launch      | Harnesses nella vista Portable        | Launch a harness in a folder…                | Quick launch propone All recent                                    | scelgo Cancel                                   | nessun terminale è stato aperto                       |
      | plugin-library    | Sessions                              | Go to plugin library                         | vedo Library e il filtro dei plugin                                | passo a Projects e ripeto la scelta              | torno a Library                                       |
      | plugin-workflows  | Chat con una bozza                    | Go to plugin workflows                       | vedo Workflows e la selezione dei profili                          | torno a Chat                                    | la bozza è ancora nella stessa sala                    |
      | plugin-projects   | Harnesses                             | Go to plugin projects                        | vedo Projects e Open project file…                                 | apro New project… e annullo                      | resto su Projects senza creare file                   |
      | plugin-activity   | Plugins con Library selezionata       | Go to plugin activity                        | vedo Activity e i filtri degli eventi                              | scelgo Problems e poi Show all                   | rivedo gli eventi di tutti i tipi                     |
      | settings          | Sessions                              | Settings                                     | vedo Appearance, Motion, Sound e About Mukade                       | premo Escape                                    | resta aperta Sessions                                 |
      | scan              | Sessions                              | Scan folder                                  | si apre il selettore di cartella di Windows                        | premo Annulla                                   | l'elenco delle sorgenti è invariato                   |
      | import            | Sessions senza esportazioni recenti   | Import document                              | vedo il campo Document vuoto e Import disabilitato                 | scelgo Cancel                                   | nessun nuovo ID compare nell'elenco                   |
      | reload            | Harnesses dopo aver aggiunto il secondo archivio QA | Reload                            | la scansione delle copie termina e la vista rimane Harnesses        | passo a Sessions                                | il secondo archivio è presente una volta              |
      | keys              | Sessions                              | Keyboard shortcuts                           | vedo l'elenco delle scorciatoie                                    | premo Escape                                    | la finestra risponde ancora a Ctrl+K                  |

  Schema dello scenario: M-861 Operare sulla sessione selezionata con <voce>
    Dato Sessions con <stato> e ID della riga registrato
    Quando attivo "<voce>" dalla palette per il comando "<id>"
    Allora <esito>
    Quando <fine>
    Allora la sessione selezionata conserva lo stesso ID e la sorgente non riceve nuovi messaggi

    Esempi:
      | id          | stato                                            | voce                                           | esito                                                          | fine                                             |
      | hop         | una conversazione leggibile                      | Hop to another installation                    | il piano mostra titolo, sorgente e destinazione                | annullo prima della scrittura                    |
      | export      | due turni leggibili                              | Export session                                 | vedo percorso del file creato e conteggio dei messaggi         | rileggo il JSON di prova e chiudo il riepilogo    |
      | export-as   | una conversazione leggibile                      | Export session as…                             | il selettore propone un nome JSON associato alla riga           | annullo e verifico che la cartella resti vuota   |
      | resume      | un client locale QA predisposto e inattivo       | Resume session in a terminal                   | il terminale di prova riceve il riferimento alla riga scelta    | chiudo il terminale prima di inviare testo       |
      | launch-here | una sessione leggibile con cartella              | Launch a harness in this session’s folder…     | Quick launch mostra la cartella della sessione                  | annullo prima di aprire il terminale             |
      | start-in    | una sessione ospitata illeggibile con cartella    | Start another harness in the session’s folder | il dialogo mostra la cartella del lavoro ospitato               | annullo prima di avviare un altro programma      |
      | open-reader | Overview di una conversazione leggibile           | Open the conversation                          | leggo il primo turno di quella conversazione                    | premo Escape                                     |
      | details     | la scheda Conversation attiva                     | Overview or conversation                       | vedo Overview della sessione                                    | premo D e rileggo il primo turno                  |

  Schema dello scenario: M-862 Tastiera nel lettore con <tasto>
    Dato Conversation con almeno cento turni numerati e focus nel lettore a metà scorrimento
    Quando premo <tasto> per il comando "<id>"
    Allora <esito>
    E rimane selezionata la stessa sessione e nessuna seconda conversazione si apre

    Esempi:
      | id            | tasto   | esito                                                               |
      | turns         | T       | cambia il numero di turni caricati tra ultimi cinquanta e tutti     |
      | reader-down   | J       | il primo frammento visibile si sposta verso la fine del testo       |
      | reader-up     | K       | il primo frammento visibile si sposta verso l'inizio del testo      |
      | reader-top    | G       | è leggibile l'inizio del primo turno caricato                        |
      | reader-bottom | Shift+G | è leggibile la fine dell'ultimo turno caricato                       |
      | back          | Escape  | torno a Overview con focus sull'elenco                              |

  Schema dello scenario: M-863 <voce> con <contesto>
    Dato Chat con <contesto>
    Quando scelgo "<voce>" dalla palette per il comando "<id>"
    Allora <esito>
    E il registro conserva i messaggi precedenti senza reinviare l'ultimo

    Esempi:
      | id            | contesto                                             | voce                                | esito                                                               |
      | chat-feed     | la sala aperta in Replay                            | Chat: conversation                  | torno alla conversazione della stessa sala                         |
      | chat-graph    | tre eventi caricati nella conversazione             | Chat: replay                        | vedo la cronologia in Replay senza cambiare sala                   |
      | chat-swarm    | un incarico assegnato a opera                       | Chat: swarm                         | Swarm mostra il membro e il suo incarico                          |
      | chat-next     | Replay fermo al secondo di tre eventi               | Chat: next event                    | viene selezionato il terzo evento e la riproduzione resta ferma    |
      | chat-prev     | Replay fermo al secondo di tre eventi               | Chat: previous event                | viene selezionato il primo evento e la riproduzione resta ferma    |
      | new-room      | il servizio attivo                                  | Create chat room                    | compare New room e annullare lascia invariato il numero di sale    |
      | launch        | una sala aperta                                     | Launch an agent in the room         | posso scegliere il client e annullare senza creare un processo     |
      | play          | Replay fermo all'inizio di una cronologia lunga     | Play the room back, or pause it     | gli eventi avanzano e la seconda attivazione li ferma              |
      | members       | i membri nascosti nella conversazione               | Show or hide the members of the room | compare Members con i nomi della sala e posso richiuderlo         |
      | start-service | il servizio fermo e una sala salvata                 | Start the chat service              | il servizio parte e rivedo la sala salvata                         |
      | stop-service  | il servizio attivo e due membri nella sala aperta   | Stop the chat service               | il dialogo conta i membri coinvolti e Cancel lascia il servizio attivo |

  Schema dello scenario: M-864 Operare su Harnesses con <tasto>
    Dato All copies con una riga di prova selezionata, dettagli chiusi e servizio versioni locale controllato
    Quando premo <tasto> per il comando "<id>"
    Allora <esito>
    E il percorso della copia di prova resta invariato

    Esempi:
      | id            | tasto | esito                                                                          |
      | check-updates | U     | vedo la verifica in corso, poi la versione proposta, senza installarla           |
      | copy-details  | D     | si apre il dettaglio della copia e una seconda pressione lo richiude              |

  Schema dello scenario: M-865 Un'azione fuori contesto non deve essere eseguibile per <stato>
    Dato <stato>
    Quando apro Ctrl+K e cerco "<voce>"
    Allora non posso attivare "<voce>" né con la tastiera né con il mouse
    Quando chiudo la palette
    Allora <controllo>

    Esempi:
      | stato                                             | voce                                           | controllo                                      |
      | una sessione illeggibile con cartella             | Hop to another installation                     | nessun piano è aperto                          |
      | una sessione illeggibile                          | Export session                                  | nessun JSON è stato scritto                    |
      | una sessione senza cartella                       | Launch a harness in this session’s folder…      | nessun terminale è stato aperto                |
      | una sessione leggibile                            | Start another harness in the session’s folder   | nessun terminale è stato aperto                |
      | una sessione in Overview                          | Reader: scroll down                             | non si è aperta Conversation                   |
      | Chat con il servizio fermo                        | Create chat room                                | non sono state create sale                     |
      | Chat con il servizio attivo                       | Start the chat service                          | non è partito un secondo servizio              |
      | Chat su una sala chiusa                           | Launch an agent in the room                     | non sono entrati nuovi agenti                  |
      | Harnesses con verifica versioni in corso          | Check the harnesses for updates                 | c'è stata una sola interrogazione per sorgente |
