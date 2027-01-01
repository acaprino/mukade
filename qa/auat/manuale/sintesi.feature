# language: it
@manuale @progetti @simulatore
Funzionalità: Adattamento, armonizzazione e simulazione con modelli fittizi

  Contesto:
    Dato il progetto QA Turni con due input e una versione valida di riserva
    E un simulatore senza accesso esterno con contatori di richieste, cancellazioni e scritture
    E la scheda AI delle impostazioni disponibile

  Scenario: M-820 Cambiare il motore delle simulazioni senza sostituire l'agente dei progetti
    Quando scelgo An OpenAI-compatible API in Simulations
    E imposto un indirizzo HTTP di loopback, il modello locale e Key variable su MUKADE_QA_KEY
    E confermo ciascun campo con Invio e poi Tab
    Allora ogni modifica è salvata una sola volta e il valore fittizio della chiave non compare nel registro
    Quando riapro Settings e passo a un agente locale
    Allora i campi API non sono visibili e Coding agent conserva il programma selezionato
    E nessuna simulazione è partita durante la configurazione

  Schema dello scenario: M-821 Confermare o respingere <modifica> nelle impostazioni
    Dato il simulatore del registro contiene budget 0.5 e indirizzo di loopback valido
    Quando inserisco <modifica> e uso <gesto>
    Allora <esito>
    Quando chiudo e riapro le impostazioni
    Allora il valore persistito è <salvato>

    Esempi:
      | modifica                        | gesto  | esito                                              | salvato          |
      | budget 1,25                     | Invio  | il separatore decimale è normalizzato               | 1.25             |
      | budget 100                      | Tab    | il limite superiore viene accettato                 | 100              |
      | budget 0                        | Invio  | il rifiuto ripristina il valore precedente          | 0.5              |
      | budget 100.01                   | Tab    | il rifiuto ripristina il valore precedente          | 0.5              |
      | budget 3                        | Escape | la modifica locale è scartata                      | 0.5              |
      | indirizzo http://example.invalid| Invio  | è segnalato il requisito HTTPS fuori dal loopback   | quello iniziale  |

  Scenario: M-822 Cambiare agente mentre si recuperano i modelli
    Dato la risposta all'elenco modelli del primo agente è ritardata
    Quando scelgo un secondo Coding agent e rilascio la prima risposta
    Allora Agent model contiene soltanto le scelte del secondo e l'eventuale valore già salvato
    Quando simulo un errore dell'elenco del secondo
    Allora leggo il motivo e posso indicare manualmente un nome
    Quando ripristino il servizio e scelgo Ask again
    Allora il nome salvato è ancora selezionabile

  Schema dello scenario: M-823 Esporre le condizioni di avvio per <agente>
    Quando scelgo <agente> in Coding agent e apro New project…
    Allora <comportamento>
    E il pulsante non promette un limite di spesa che l'agente non può applicare
    Quando annullo
    Allora il simulatore ha ricevuto zero lavori di progetto

    Esempi:
      | agente      | comportamento                                                            |
      | Claude Code | Maximum budget è modificabile e il costo massimo compare sul pulsante     |
      | OpenCode    | il pulsante avverte che manca un limite in dollari                        |
      | Hermes      | il pulsante avverte che manca un limite in dollari                        |
      | Codex       | il rifiuto indica quali altri agenti possono creare o cambiare un progetto |

  Scenario: M-824 Confrontare esempi documentati e prompt di sistema
    Quando apro Inputs e scelgo View system prompt…
    Allora il testo corrisponde al prompt del progetto e posso chiuderlo senza salvarlo
    Quando apro Examples e seleziono un esempio documentato
    Allora riconosco gli input, gli intenti e gli output previsti dall'esempio
    E la sola consultazione non produce richieste al modello né variazioni di digest

  @rapida
  Schema dello scenario: M-825 Risposta <risposta> alla simulazione di una richiesta
    Dato il simulatore restituisce <risposta>
    Quando apro Examples e simulo "organizza i turni"
    Allora <esito>
    E nessuna skill è eseguita sul computer e il progetto è invariato
    Quando scelgo Clear
    Allora risultato e riferimenti illuminati nel grafo della decisione sono rimossi

    Esempi:
      | risposta                  | esito                                                              |
      | due passi validi          | vedo Steps, in order e i collegamenti alle due capacità in sequenza |
      | nessuna corrispondenza    | vedo No match con la motivazione senza passi inventati             |
      | richiesta ambigua         | vedo Needs clarification con le domande del simulatore              |
      | identificatore inesistente| vedo Invalid answer, i motivi e nessun passo selezionato            |
      | errore di trasporto       | vedo Could not run e l'indicazione di controllare Settings           |

  Scenario: M-826 Annullare la simulazione e ignorare una risposta tardiva
    Dato una simulazione sospesa dal servizio
    Quando scelgo Cancel e avvio una nuova richiesta
    E rilascio la risposta precedente dopo la nuova
    Allora il risultato visibile si riferisce solo alla seconda richiesta
    Quando avvio una terza simulazione e lascio Projects
    Allora il servizio riceve la cancellazione per quell'ID
    E il risultato tardivo non compare nel progetto successivo

  @distruttivo
  Scenario: M-827 Aggiungere e rimuovere una sorgente
    Quando uso Add input… con un percorso QA valido e una richiesta che indica come integrarlo
    E confermo e aspetto la build riuscita
    Allora Inputs mostra il nuovo ID e il riferimento fissato
    E Runs registra la versione e la modifica
    Quando elimino quell'input e approvo la nuova armonizzazione
    Allora spariscono le sole capacità introdotte dall'input
    E sugli input ancora presenti rimangono i collegamenti e le istruzioni personali

  Schema dello scenario: M-828 Spostamento di un pin con <variazione>
    Dato un input Git QA su un commit registrato
    Quando scelgo Move pin e indico il nuovo commit con <variazione>
    Allora <effetto>
    Quando riapro il progetto dopo il completamento
    Allora il pin corrisponde al commit richiesto
    E gli altri input non selezionati mantengono il proprio riferimento

    Esempi:
      | variazione                          | effetto                                                |
      | soli file non letti dalla factory    | il confronto consente lo spostamento senza chiamate AI |
      | modifica del testo della skill usata | viene riesaminato il contenuto con il simulatore QA     |

  Scenario: M-829 Pin congelato
    Dato una sorgente fissata a un commit statico
    Quando lascio Move to vuoto e tento lo spostamento
    Allora il modulo richiede il commit esplicito e non avvia il lavoro
    Quando scelgo Check for updates e leggo il commit proposto
    Allora il riferimento corrente non cambia finché non confermo la proposta

  Schema dello scenario: M-830 Gestire una modifica di istruzioni <caso>
    Quando apro Instructions… e preparo <modifica>
    E provo Save and harmonize
    Allora il messaggio spiega <vincolo>
    E non parte un lavoro e il digest precedente è invariato

    Esempi:
      | caso           | modifica                              | vincolo                                 |
      | assente        | nessuna variazione                    | almeno una modifica                     |
      | estensione     | un file prova.txt                     | estensione Markdown                     |
      | cartella       | un file con nome note//turni.md       | nomi di cartella non vuoti              |
      | duplicato      | QA.md e qa.md                         | unicità senza distinzione di maiuscole  |
      | dimensione     | un testo di 262145 byte UTF-8          | massimo 256 KiB                         |
      | numero di file | 51 file nuovi validi e distinti       | massimo 50 modifiche                    |

  @distruttivo
  Scenario: M-831 Scrivere, rinominare e rimuovere istruzioni
    Dato due file di istruzioni esistenti
    Quando modifico il primo, elimino il secondo e ne aggiungo uno sotto note/turni.md
    E approvo l'armonizzazione
    Allora riaprendo il progetto ritrovo esattamente i due file previsti con il testo originale del tester
    Quando rinomino solo il file nuovo e approvo una seconda modifica
    Allora il vecchio percorso scompare e il contenuto rimane identico

  @distruttivo
  Scenario: M-832 Creare, modificare e cancellare una decisione vincolante
    Quando in Records aggiungo una decisione senza data e senza testo
    Allora il modulo indica i due campi obbligatori e nessuna riga è salvata
    Quando inserisco data valida, riferimenti About, Decision e abilito Binding
    E salvo e riapro il progetto
    Allora il record mostra la decisione e i riferimenti attesi
    Quando modifico il testo e poi annullo la richiesta di eliminazione
    Allora rimane la versione modificata
    Quando confermo Delete su quello stesso record
    Allora il record scompare e il focus rimane nel pannello Records

  Scenario: M-833 Controllare armonizzazione e impedire lavori concorrenti
    Quando scelgo Harmonize again…, specifico la richiesta e approvo il passaggio di versione
    Allora la scheda del lavoro identifica progetto, modello, fase, tempo e budget applicabile
    E la barra di stato segue il lavoro anche cambiando sezione
    Quando tento una seconda operazione AI mentre la prima è attiva
    Allora l'interfaccia spiega l'attesa e il simulatore ha un solo lavoro attivo
    Quando rilascio il risultato valido
    Allora Runs mostra una sola versione current con la nuova voce di changelog
    E i pulsanti compatibili tornano disponibili

  @distruttivo
  Scenario: M-834 Cancellazione dalla cronologia e protezione della fase finale
    Dato un lavoro attivo prima della fase di salvataggio
    Quando in Activity scelgo Cancel e poi Keep running
    Allora il lavoro continua sullo stesso ID
    Quando ripeto e confermo Cancel run
    Allora il lavoro passa per lo stato di arresto e termina come annullato senza sostituire il file
    Quando ne avvio un altro e raggiungo la fase non interrompibile di build e salvataggio
    Allora il comando di annullamento non è offerto in quella fase
    E la conclusione aggiorna lo stato una sola volta

  Scenario: M-835 Conservare l'ultima build valida dopo un errore
    Dato il simulatore produce un pacchetto rifiutato dai controlli della factory
    Quando avvio una nuova armonizzazione
    Allora il risultato mostra errore, costo se disponibile e percorso del log ripulito
    Quando chiudo la scheda di esito con Dismiss e riapro il progetto
    Allora il digest è quello di partenza e nessuna versione fallita appare come current
    E Activity conserva l'errore

  Scenario: M-836 Adattare un plugin esterno con istruzioni personali
    Dato una sorgente non .mp senza istruzioni e Claude Code simulato configurato
    Quando apro gli strumenti del plugin e scelgo Open instructions folder
    E aggiungo note QA Markdown e uso Refresh
    Allora posso scegliere Build for e Budget in USD
    Quando avvio Adapt with AI per il client di prova
    Allora Activity identifica il plugin e la destinazione dell'adattamento
    Quando il lavoro riesce e ricontrollo la sorgente
    Allora la variante è disponibile per la prossima sincronizzazione
    E non è già stata installata sul profilo senza applicare il piano

  Scenario: M-837 Annullare un adattamento e invalidare una variante superata
    Dato un adattamento valido per v1 e una nuova esecuzione ancora in fase AI
    Quando scelgo Cancel adaptation e aspetto l'esito finale
    Allora l'ultima build valida non viene sostituita da file parziali
    Quando modifico solo le istruzioni e, in una prova separata, solo la sorgente
    Allora in entrambi i casi la configurazione precedente non vale come adattamento aggiornato
    E il controllo propone la rigenerazione o spiega perché la variante non è pronta

  Schema dello scenario: M-838 Incremento <scatto> durante l'armonizzazione
    Dato la versione 1.2.3 e il simulatore restituisce una modifica valida
    Quando scelgo Harmonize again… e la variante <scatto>
    E confermo il lavoro e attendo il completamento della build
    Allora Runs identifica <versione> come current e conserva la precedente 1.2.3
    E il changelog include una sola nuova voce per <versione>
    E nessuna pubblicazione è partita automaticamente

    Esempi:
      | scatto | versione |
      | Patch  | 1.2.4    |
      | Minor  | 1.3.0    |
      | Major  | 2.0.0    |

  Scenario: M-839 Proteggere decisioni lunghe e due record nella stessa data
    Dato un record esistente datato 2026-04-15
    Quando aggiungo nella stessa data una decisione di 20001 caratteri e tento il salvataggio
    Allora il limite di 20000 caratteri viene segnalato e il file rimane invariato
    Quando riduco a 20000 caratteri e salvo
    Allora dopo la riapertura appaiono due record con ID diversi
    E il testo della prima decisione è invariato
