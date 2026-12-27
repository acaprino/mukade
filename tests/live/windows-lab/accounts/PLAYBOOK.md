# Playbook di Mukade su Windows

## Connettore, harness e modelli locali

La [procedura del connettore](CONNECTOR-WINDOWS.md) copre i formati del registro, le chiamate delle CLI, le conversazioni riprese, le risposte HTTP, i profili, MCP e l’inferenza locale. Per un primo controllo su una VM già predisposta usa `test.ps1 -Lab $lab -Run conn01 -Connector`. I test dei modelli Qwen e SmolLM2, con download verificato, sono selezionabili separatamente. La procedura spiega come leggere una prova fallita e come comparare due build senza sovrascrivere i risultati.

## Plugin di Mukade

Per impostazione predefinita il playbook verifica la release portatile di Mukade 0.1.23. Per le misure .mp è anche possibile selezionare un diverso eseguibile del servizio plugin con `-MpCli` secondo la [guida .mp](MP-WINDOWS.md). Le altre suite usano sempre la distribuzione nella cartella Mukade del laboratorio. Usa i client Windows e i loro archivi di configurazione. Il modello di prova risponde sul loopback. Non richiede chiavi, credito o login. L’installazione delle dipendenze, la ricerca dei client e alcuni programmi nativi possono usare la rete.

## Esecuzione

In una VM Windows x64 dedicata crea uno snapshot, chiudi Mukade e mantieni il desktop accessibile. Usa Node 24, Git, npm, uv e WebView2 come indicato nel README. Se la cartella di laboratorio esiste già con questi client e pnpm, esegui solo il secondo comando. Usa un nome nuovo per ciascuna prova.

```powershell
$lab = 'C:\MukadeLab'
.\setup.ps1 -Lab $lab
.\test.ps1 -Lab $lab -Run prova01 -Plugins
```

Per ripetere una prova specifica su profili nuovi o ricalcolare i risultati esistenti senza eseguire i client, usa rispettivamente il primo o il secondo comando.

```powershell
node plugin-playbook.mjs --lab $lab --run prova02 --only codex,claude_code --suite maintenance,session
node plugin-playbook.mjs --lab $lab --run prova02 --only codex,claude_code --suite maintenance,session --collect
```

La modalità `-CoreOnly` limita il gruppo a Claude Code, Codex, Pi e OpenCode. Il programma esegue in sequenza le suite applicabili. Per Git crea un repository locale con due versioni di prova. Il comando `-Plugins` è separato dalle prove con provider esterni. Il test di sessione su Claude Code esegue un hook JavaScript che scrive una riga di controllo nella cartella di laboratorio. Il server MCP di prova espone solo uno strumento inerte.

## Apertura e aggiornamento di un file .mp

Il comando generale `-Plugins` comprende anche `store` e `opening`. Per ripetere solo queste misure con un profilo per client usa il comando seguente dalla cartella degli script. Scegli un nome breve e nuovo per evitare di sovrascrivere una prova.

```powershell
$lab = 'C:\MukadeLab'
$run = 'mp' + (Get-Date -Format 'yyMMddHHmmss')
.\test.ps1 -Lab $lab -Run $run -Plugins -Suite 'store,opening' -Only 'opencode,codex,claude_code'
```

Per riprodurre le attese lunghe di Hermes usa `-Suite opening -Only hermes` con un nuovo nome. Per esaminare i risultati esistenti senza avviare i client ripeti il comando originale con `-Collect`, lo stesso nome, le stesse suite e gli stessi client nello stesso ordine. Una prova incompleta rimane segnalata. La [guida alle misure .mp](MP-WINDOWS.md) spiega dove leggere i tempi mentre il client lavora, come usare una build diversa e come distinguere il controllo versioni dall’installazione.

## Ripetere i controlli mirati della correzione

Usa una distribuzione con la patch cumulativa applicata, copiata in una VM di laboratorio dedicata. I comandi seguenti eseguono 145 controlli sui percorsi interessati e 49 sulle aperture. La seconda serie verifica tutte le sette CLI. La prova della finestra con raccolta e il confronto dello store sono separati. Per evitare sovrapposizioni attendi il termine di ciascun comando. Non sono necessarie richieste a un provider AI.

```powershell
$lab = 'C:\MukadeLabFix'
$run = Get-Date -Format 'MMddHHmmss'
.\test.ps1 -Lab $lab -Run "c$run" -Plugins -Suite cycle -Only claude_code
.\test.ps1 -Lab $lab -Run "p$run" -Plugins -Suite maintenance -Only 'pi,deepseek_harness'
.\test.ps1 -Lab $lab -Run "h$run" -Plugins -Suite 'edge,cycle,maintenance' -Only hermes
.\test.ps1 -Lab $lab -Run "o$run" -Plugins -Suite opening
```

Le correzioni sono state provate in due build successive, documentate nel JSON finale con i rispettivi hash. La seconda corregge anche i percorsi Git lunghi di Windows. Le suite usano profili nuovi a ogni esecuzione. Il confronto dei risultati deve tenere conto del carico della VM e delle versioni dei client. Su Hermes ogni controllo di inventario può richiedere diversi secondi e l’intera serie di manutenzione può richiedere decine di minuti.

Per ripetere la verifica interattiva di una raccolta in WebView2, segui [Dal clic alla scheda](MP-WINDOWS.md#dal-clic-alla-scheda-in-webview2). I risultati di questa prova si trovano nel file `project-window.json` del profilo scelto.

## Come leggere un risultato

In `runs\pl-prova01` trovi `plugins.json`, `plugins.csv` e `commands.csv`. Il JSON conserva anche l’ora di inizio e fine. Ogni cartella `pl-prova01-<suite>-<client>` contiene il dettaglio della singola prova. La prova condivisa dello store viene salvata una sola volta in `mp-prova01-store`. Il piano delle cartelle è in `pl-prova01/plan.json`. Usa la terna client, suite e nome del controllo per confrontare due esecuzioni. Una singola riga può contenere più asserzioni. Un errore del comando è corretto nei test che prevedono un rifiuto.

| Stato | Significato |
|---|---|
| PASS | Il controllo ha ottenuto l’effetto atteso o il rifiuto previsto. |
| FAIL | Il risultato osservato viola l’aspettativa del test. Verifica prima di attribuirlo a Mukade. |
| BLOCKED | Manca un prerequisito o un errore precedente ha impedito il controllo. |
| N/A | Il client non espone l’opzione considerata. |
| Manuale | Le prove descritte più avanti restano separate dai conteggi automatici. |

I risultati storici in `risultati/Mukade-plugin.json` precedono queste due suite. Il processo restituisce un errore se trova FAIL o BLOCKED. Dopo un’interruzione usa `--collect` con le stesse opzioni per vedere i passi mancanti. Non sommare i tentativi corretti a quelli sostituiti. Conserva solo le misure e i dettagli ripuliti. Non condividere l’intera cartella della VM, i log di chat, i profili, il contenuto delle richieste o gli archivi VPN. Ripristina lo snapshot quando hai finito.

## Copertura automatica

Gli identificatori E e L rimandano al piano di regressione del repository. Quando la copertura è parziale, completa la riga corrispondente nella sezione manuale. Un controllo delle impostazioni dimostra lo stato nel client. Per dimostrare ciò che il modello riceve, la suite session apre una conversazione e verifica il corpo inviato all’endpoint locale.

| Suite | Destinazioni | Flusso e verifiche |
|---|---|---|
| store | Una volta per esecuzione | 18 misure su 6 plugin in uno store Git locale, letture ripetute, una nuova versione, file danneggiato e ripristino, due sorgenti che seguono lo stesso repository. La riga `store.verify` richiede il completamento dell’intera sequenza. |
| opening | Un profilo per ciascun client scelto | File .mp semplice e raccolta di due sorgenti con coordinatore. Prima apertura, riapertura senza modifiche e sostituzione sul posto con la versione 0.2.0. Verifica digest, dettaglio, operazioni applicate e inventario del client. Con il servizio aggiornato cronometra anche la sincronizzazione in background e ne attende l’esito. |
| window | Tutti e sette | WebView2 della release. Apertura di Plugins, Check now, installazione, nuova verifica, aggiornamento e rilettura dopo chiusura. Si misurano il clic e il primo stato visibile di completamento. |
| cycle | Tutti e sette | E.2, 6, 7, 9, 10, 15, 16, 24. Profilo vuoto, nomi Unicode, profilo sovrapposto o disabilitato, revisione superata, ispezione e risoluzione, anteprima senza modifiche, installazione, seconda verifica, rifiuto del riuso del piano, aggiornamento, reinstallazione, sorgente assente, conservazione, conferma e rimozione, verifica dei file di controllo. |
| maintenance | Tutti e sette | E.4, 5, 11–14, 18, 19, 25, 27, 28 e L.5, 9. Manifest errato, store riordinato o privato della voce, sottocartella Git, commit fissato, ritorno a HEAD e rollback, profilo rinominato, attivazione, istruzioni, modifica manuale, adozione della copia, consenso, sincronizzazione, operazioni miste, salta rimozioni e rimozione immediata. |
| edge | Tutti e sette | E.1, 19, 23. Individuazione di eseguibile e configurazione, migrazione con anteprima e rifiuto di note cambiate, importazione senza attivazione, esclusione dei due IDE, impostazioni non consentite, stato e lavori inesistenti, piano obsoleto, sincronizzazione manuale e in background, percorsi, hook e dispatch, tutela della copia non gestita. |
| recovery | Sei client escluso Hermes | E.26 e L.5. Due profili, modifica del primo, simulazione dello stato running nel journal dopo la prima scrittura, recupero, verifica del secondo e della convergenza, disattivazione e riattivazione. Nessun processo esterno viene terminato per simulare il guasto. |
| session | Pi, OpenCode, Codex, Claude Code | E.8, 10, 13, 14, 16, 18, 20–22. Due skill presenti nello stesso POST, sola versione nuova, sparizione dopo la rimozione. Su Codex e Claude Code anche abilitazione, disabilitazione e strumento MCP nell’elenco tools. Su Claude Code anche hook SessionStart e comando richiamato per nome. |
| project | OpenCode, Codex, Claude Code | L.1 e 2. Due archivi prodotti con la factory del repository, digest errato, formato incompatibile, sostituzione del file dopo l’anteprima, esportazione della sola variante, installazione, archivio danneggiato e ripristino. |

Il controllo del monitor locale crea e poi modifica dati sintetici nella posizione delle sessioni. Verifica l’impronta delle directory e distingue creazione e scrittura successiva. Per Pi e OpenCode rimuove anche la voce di configurazione e chiede esplicitamente la riconciliazione locale entro 60 secondi. Il controllo esegue una richiesta diretta. La latenza del timer dell’app in background richiede la prova manuale. Su OpenCode viene verificato anche il rifiuto di sovrascrivere una configurazione JSONC. Claude Code e Codex supportano la registrazione MCP della factory. Per le altre destinazioni si verifica il rifiuto.

Gli identificatori di riga validi per `--only` sono `claude_code`, `codex`, `opencode`, `pi`, `hermes`, `deepseek_harness` e `antigravity`. VS Code Copilot e Antigravity IDE espongono archivi di sessione. Il registro plugin della versione provata non offre questi due adattatori.

## Completamento manuale e prove esterne

Usa una copia nuova e vuota del profilo per ogni destinazione compatibile. Per ogni prova registra versione dell’app e del client, sorgente e revisione, stato iniziale, operazioni mostrate nel piano, durata, risultato su disco e nel client, esito di una seconda scansione ed eventuale messaggio in Activity. Scrivi «non eseguito» quando mancano le condizioni. Un’anteprima riuscita non vale come installazione. Una richiesta al modello locale non dimostra l’accesso gratuito al provider.

| Caso | Operazioni | Risultato da verificare |
|---|---|---|
| E.1, E.6, E.7 | In Plugins apri la gestione delle harness. Confronta rilevamento, aggiunta manuale, annulla, rinomina e cambio eseguibile. Prova cartelle vuote, esistenti, con spazi, accenti, alias e profili sovrapposti. Riavvia. | L’eseguibile corrisponde al profilo scelto. Nessuna doppia registrazione, nessuna modifica su Annulla. Versione e stato resistono al riavvio. |
| E.3–5 | Con un repository QA approvato prova la sintassi proprietario/repository, URL HTTPS, sottocartella e catalogo con due elementi. Inverti l’ordine del catalogo, poi rimuovi l’elemento scelto. Prova rete assente e sorgente privata senza login. | La selezione rimane stabile. L’assenza di accesso non sostituisce la copia già installata e non espone credenziali. Il test Git automatico usa un’origine file locale. |
| E.8, E.13, E.14, E.18 | Per Hermes, DeepSeek e Antigravity apri una sessione nuova nel client che usa il profilo dei plugin. Per DeepSeek usa tui. Ripeti con plugin singolo, coppia, spento, riattivato e aggiornato. In un ambiente di test autorizzato verifica il contenuto consegnato al modello. | Una descrizione per versione attiva. Le skill disabilitate o eliminate spariscono. Per il piano gratuito registra separatamente login, modello, ID della richiesta, risposta e consumo. Se l’account richiede verifiche o credito, fermati e annota il blocco. |
| E.9–12 | Su una sorgente di prova con due release stabili e una prerelease, alterna HEAD, versione stabile e commit fissato. Passa a una versione precedente, poi a quella più recente. Prova un riferimento inesistente e un aggiornamento mentre la pagina è aperta. | Il piano espone le versioni corrette. Il secondo controllo è vuoto. La copia funzionante resta disponibile quando la sorgente non si risolve. |
| E.15–19, L.5 | Con due profili e una copia manuale confronta conserva, chiedi conferma, salta, annulla e rimozione immediata. Verifica una rimozione cumulativa e la rimozione dalla sola lista. Controlla impostazioni, file residui e skill attive. Svuota solo un profilo QA, poi reinstallalo. | Nessuna voce estranea eliminata. Una sola copia per destinazione. I profili disabilitati e le impostazioni personali rimangono invariati. |
| E.20–22, L.9 | Su ogni client che lo supporta avvia il server locale, verifica inizializzazione, tools/list e chiamata allo strumento inerte. Controlla un hook, un comando e un agente con marcatore. Elimina la funzionalità dal pacchetto, aggiorna e riavvia. | Lo strumento risponde una volta e sparisce dopo l’aggiornamento. Il comando usa la versione corretta. Nessun processo figlio resta attivo. L’offerta dello strumento e la sua effettiva invocazione sono prove distinte. |
| E.23–26 | Prova build assente, errore di rete o firma, cartella di sola lettura, file occupato e spazio esaurito in uno snapshot limitato. Interrompi una sola volta la VM di prova durante un aggiornamento tra rimozione e sostituzione. Riavvia, esamina Activity, ripeti il controllo due volte. | Errore visibile, copia valida recuperabile, nessuna duplicazione. La simulazione del journal non copre la perdita di alimentazione durante una scrittura. |
| E.27, E.28 | Disattiva la sincronizzazione, elimina o disattiva la copia e attendi. Riattiva il monitor e usa anche la modalità in background. Misura il tempo di ripristino senza premere Check now. Crea una prima chat reale, poi una seconda. | Con consenso revocato non si applicano cambiamenti. Con controllo locale attivo il ripristino avviene entro un minuto senza interrogare la sorgente. La sola chat non introduce una sincronizzazione in Activity. |
| L.1–4 | In un progetto di prova prepara 16 skill, istruzioni personali e un comando esplicito. Installa la build solo su alcuni profili, esporta una variante e prova il comando nativo di installazione. | Una sola skill aggregata quando prevista, comando sempre disponibile, regole presenti una volta, istruzioni dell’utente intatte, export privo degli altri adattatori. |
| L.6–8, L.10 | Su un progetto di prova lancia la creazione, l’adattamento e la ricostruzione con modello simulato. Annulla durante l’esecuzione, poi ripeti variando solo le istruzioni e poi la sorgente. | Il lavoro annullato termina senza sostituire il progetto. Una modifica invalida l’adattamento precedente. La nuova build supera le verifiche della factory. Il test automatico di rifiuto dei lavori inesistenti non copre questi flussi. |

Controlla inoltre i filtri di risorse Pi nella configurazione a oggetti, le sezioni personali di AGENTS.md su Codex, gli ambiti utente e progetto di Claude Code, i plugin locali di OpenCode con configurazione preesistente, i bundle DeepSeek disattivati, la prima preparazione di uv su Hermes e la voce enable di Antigravity. Per ogni client verifica la parità tra l’elenco nativo e l’inventario di Mukade dopo modifica manuale, importazione e riavvio.

## Diagnostica della rete

Solo nello ZIP di consegna, la cartella network contiene una prova separata per Windows con Go 1.27.5. Il primo comando verifica due peer locali e una risoluzione DNS pubblica via UDP. Il secondo accetta lo ZIP originale dei profili di Milano, mantiene i parametri in memoria e confronta le risposte HTTPS di Mullvad prima e durante il tunnel. Richiede Go installato e accesso ai moduli ufficiali. Non includere i profili nei risultati.

```powershell
.\network\Test-WireGuard.ps1 -SelfCheck
.\network\Test-WireGuard.ps1 -Archive C:\Privato\mullvad_wireguard_windows_it_mil.zip -Profile 001
```

Sostituisci 001 con 002, 003, 201, 202 o 203 per scegliere un altro profilo. La prova riguarda il singolo processo IPv4. Il tunnel termina all’uscita, senza installare driver o cambiare il routing di Windows. Un esito positivo richiede handshake, uscita riconosciuta da Mullvad e IP diverso. Un errore non dimostra da solo che il conto sia scaduto.
