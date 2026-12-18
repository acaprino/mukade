# Mukade · Manuale utente

**Desktop e riga di comando** · Versione di riferimento 0.1.12 · [Scarica Mukade per Windows](https://github.com/acaprino/mukade/releases/latest) · [Guide in inglese](usage/README.md)

Con Mukade puoi iniziare una sessione in Claude Code e riprenderla in Pi, interrogare un modello locale dal terminale, far collaborare agenti diversi in una stanza e distribuire lo stesso plugin su più profili. Puoi anche creare un plugin unico a partire da più plugin e skill.

Per consultare questo manuale offline, scarica il file Markdown con **Download raw file** su GitHub. Gli esempi e la sintassi dei comandi sono inclusi qui. I collegamenti esterni servono per approfondire.

## Indice

| Obiettivo | Capitolo |
| --- | --- |
| Installare l'app e capire dove scrive | [1. Primo avvio](#1-primo-avvio) |
| Scegliere agente, programma e profilo | [2. Harness e profili](#2-harness-e-profili) |
| Trovare una chat, leggere i turni, esportare | [3. Sessioni](#3-sessioni) |
| Passare da un agente a un altro | [4. Trasferimento](#4-trasferimento) |
| Ripartire dai file del progetto | [5. Lavoro su disco](#5-lavoro-su-disco) |
| Interrogare un modello locale o un servizio API | [6. Modelli e prompt](#6-modelli-e-prompt) |
| Salvare endpoint, usare JSON, MCP e immagini | [7. API e strumenti](#7-api-e-strumenti) |
| Coordinare agenti e modelli in uno swarm | [8. Chat](#8-chat) |
| Unire plugin e skill | [9. Plugin Synthesis](#9-plugin-synthesis) |
| Installare, aggiornare e sincronizzare plugin | [10. Plugin sync](#10-plugin-sync) |
| Gestire installazioni e copie portatili | [11. Vago](#11-vago) |
| Automatizzare le operazioni | [12. Automazione](#12-automazione) |
| Risolvere problemi e leggere gli esiti | [13. Diagnostica](#13-diagnostica) |
| Cercare un comando o un parametro di build | [14. Factory CLI](#14-factory-cli) |

## 1. Primo avvio

Su Windows x64 usa l'installer oppure estrai **tutto** lo ZIP in una cartella locale scrivibile. Lascia insieme `resources`, `mukade-ui.exe`, `mukade.exe`, `mukade-chat.exe` e `vago.exe`. La finestra usa WebView2. Su Linux e macOS puoi [compilare dal sorgente](development.md).

Apri `mukade-ui.exe` per lavorare dalla finestra. Per provare i comandi, apri PowerShell nella cartella estratta.

```powershell
.\mukade.exe --version
.\mukade.exe --identity
.\mukade.exe harnesses
.\vago.exe list
```

Nel resto del manuale i programmi sono nel `PATH`. Per ottenere lo stesso risultato dalla cartella estratta, aggiungila al percorso solo per il terminale corrente.

```powershell
$env:Path = "$($PWD.Path);$env:Path"
mukade --help
```

**Come leggere gli esempi.** Sostituisci `ID`, `MODELLO`, `PERCORSO` e gli altri segnaposto maiuscoli. Le parentesi quadre indicano parti facoltative. La barra verticale separa alternative. Nei blocchi di sintassi scegli una forma alla volta. In PowerShell, racchiudi i percorsi con spazi tra virgolette.

### Dove finiscono i dati

Per impostazione predefinita i programmi usano `mukade-data` accanto agli eseguibili. Se vuoi una cartella diversa, imposta `MUKADE_DATA_DIR` prima di avviare i programmi. Per la chat serve un percorso assoluto, locale e privato, esterno a repository Git e cartelle sincronizzate.

```powershell
$env:MUKADE_DATA_DIR = Join-Path $env:LOCALAPPDATA 'Mukade\Data'
mukade chat status
```

Questa variabile vale nel terminale corrente e nei processi avviati da lì. Per usarla anche da Esplora file, impostala come variabile utente e riavvia l'app. Cambiare il percorso seleziona un archivio diverso. Per spostare i dati, ferma prima la sincronizzazione, chiudi l'app e arresta la chat.

| Cartella o file | Contenuto |
| --- | --- |
| `exports`, `manifests`, `handoffs` | Esportazioni, rapporti di conversione e note per riprendere il lavoro |
| `registry` | Collegamenti tra originali e copie. `MUKADE_REGISTRY=off` disattiva la registrazione. |
| `bus`, `endpoints.json` | Stanze, credenziali locali del servizio e profili API |
| `models/registry.db` | Catalogo locale dei modelli |
| `plugins`, `portables.json` | Configurazione della sincronizzazione, build, ricevute e registrazioni delle copie portatili |
| `cache`, `tmp` | Cache e file temporanei |

Le conversazioni originali restano negli archivi dei rispettivi harness. Prima di fare un backup verifica quali profili usi. Proteggi anche le esportazioni, che possono contenere codice privato, percorsi e risultati degli strumenti.

### Scorciatoie della finestra

| Dove | Tasti |
| --- | --- |
| Ovunque | **Ctrl+K** cerca un comando, **Ctrl+,** impostazioni, **Ctrl+Shift+F** ricerca globale, **F6** cambia area, **Esc** torna indietro, **Shift+?** scorciatoie |
| Viste | **C** chat, **M** harness, **Ctrl+F** filtro dove disponibile, **O** scansione cartella, **R** ricarica |
| Sessioni | **D** dettagli, **Invio** trascrizione, **H** trasferimento, **E** esportazione, **I** importazione, **Shift+R** riprendi, **S** avvia da cartella |
| Trascrizione | **J** e **K** scorrono, **G** inizio, **Shift+G** fine, **T** ultimi turni o tutti |
| Chat | **N** crea stanza, **L** avvia agente, **1** Feed, **2** Graph, **J** e **K** cambiano evento |
| Harnesses | **U** cerca aggiornamenti, **D** dettagli della copia |

La sintassi di avvio è `mukade-ui [--scan CARTELLA]... [--turns N] [--background]`. La finestra apre gli ultimi 50 turni per impostazione predefinita. Con zero li apre tutti. Su schermi stretti cerca i comandi aggiuntivi in **Actions**.

## 2. Harness e profili

Un **harness** è il programma che esegue un agente, per esempio Codex. L'**installazione** identifica una copia del programma. Il **profilo** raccoglie configurazione, accessi e plugin. L'**archivio** contiene le sessioni. Due installazioni possono usare lo stesso profilo. La **cartella di lavoro** contiene invece i file del progetto.

| Programma | ID CLI | Variabile archivio | Destinazione | `ask` e lancio in chat |
| --- | --- | --- | --- | --- |
| Claude Code | `claude_code` | `CLAUDE_CONFIG_DIR` | Sì | Sì |
| Codex CLI | `codex` | `CODEX_HOME` | Sì | Sì |
| OpenCode | `opencode` | `OPENCODE_DB` | Importazione nativa | Sì |
| Pi | `pi` | `PI_CODING_AGENT_DIR` | Sì | Sì |
| Hermes Agent | `hermes` | `HERMES_HOME` | Importazione con strumenti in testo | Sì |
| DeepSeek Harness | `deepseek_harness` | `DSH_HOME` | Sì | Sì |
| Antigravity CLI | `antigravity` | `MUKADE_AGY_HOME` | Strumenti in testo | Sì |
| Antigravity IDE | `antigravity_ide` | `MUKADE_AGY_IDE_HOME` | Solo lettura | No |
| VS Code Copilot | `vscode_copilot` | `MUKADE_VSCODE_COPILOT_HOME` | Solo lettura | No |

`mukade harnesses` mostra programmi, versioni, archivi e conteggi. `mukade harnesses pi --json` mostra le capacità di Pi senza leggere le conversazioni. Per tutti gli agenti ometti `pi`. Con `vago list` vedi anche le diverse installazioni.

Per le sessioni indica `--root PERCORSO` oppure imposta la variabile dell'archivio. Per OpenCode usa il percorso del database. Con Copilot seleziona la cartella `Code/User`. Per Antigravity IDE usa sempre il nome esplicito, perché la struttura coincide con quella della CLI. `MUKADE_AGY_HOME` cambia il percorso letto da Mukade, mentre `agy` continua a usare il proprio.

I comandi che avviano un programma accettano le opzioni pertinenti fra `--claude-exe`, `--codex-exe`, `--opencode-exe`, `--pi-exe`, `--hermes-exe`, `--dsh-exe` e `--agy-exe`. Seguono le variabili `MUKADE_*_EXE`, il PATH e le posizioni conosciute. Per l'esportazione da OpenCode usa `MUKADE_OPENCODE_EXE`.

## 3. Sessioni

In **Sessions** scegli installazione, progetto e sessione. **All** mostra tutti i progetti. **Unknown** raccoglie i percorsi mancanti. Filtra per titolo, ID o cartella. Nei dettagli controlla **Lineage** per genitori e sessioni derivate e **In rooms** per le stanze collegate. Apri **Raw** per vedere i record originali. Se la sessione è ancora attiva, attendi la fine del turno.

### Trovare un archivio e leggere una conversazione

```powershell
$origine = Join-Path $HOME '.claude'
mukade detect $origine
mukade list claude_code --root $origine --children
$id = Read-Host 'ID completo della sessione'
mukade overview claude_code $id --root $origine
```

Controlla `title`, `cwd`, `location` e `unreadable`. Se il percorso è incerto, usa `mukade scan 'D:\Agenti' --depth 5`. La profondità standard è 8. Se `truncated` è vero, restringi la ricerca. `detect` identifica il formato di un percorso. `scan` cerca le installazioni sotto una cartella. `vago scan` registra anche le copie portatili.

```text
mukade harnesses
mukade harnesses [HARNESS] --json
mukade detect PERCORSO
mukade scan CARTELLA [--depth N]
mukade list HARNESS [--root ARCHIVIO] [--archived true|false] [--children]
mukade overview HARNESS ID [--root ARCHIVIO]
mukade dump HARNESS ID [--root ARCHIVIO] [--output FILE]
```

`list` produce un oggetto JSON per riga. Include le sessioni archiviate, salvo `--archived false`. `--children` include i sottoagenti. Se `--root` identifica un solo formato, puoi omettere il nome dell'harness sorgente in `list`, `overview`, `dump`, `work`, `handoff` e `hop`.

### Conversazioni molto grandi

```powershell
mukade dump claude_code $id --root $origine --clip 4096 --output .\anteprima.json
mukade dump claude_code $id --root $origine --stream --output .\voci.jsonl
```

`--clip` limita ogni stringa, con un minimo di 1.024 byte. `--stream` restituisce una riga completa per voce e una riga finale con `meta`. Usali separatamente, senza `--from-file`, `--children`, `--all-branches` o compattazione. Per importare altrove serve un normale `dump` completo.

## 4. Trasferimento

In **Sessions → Hop**, scegli l'installazione di destinazione e controlla la cartella in **More options**. Per la prima prova lascia vuoto il prompt. Controlla il piano e conferma una volta. **Show in sessions** apre la copia. **Resume in terminal** avvia l'agente quando supportato.

### Prima prova da Claude Code a Pi

Continua nello stesso PowerShell del capitolo precedente. L'esempio scrive in un nuovo archivio di prova. Usa una cartella di progetto già esistente.

```powershell
$progetto = (Resolve-Path -LiteralPath (Read-Host 'Cartella del progetto') -ErrorAction Stop).Path
$prova = Join-Path $HOME ("pi-prova-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $prova | Out-Null
$risposta = mukade hop claude_code $id pi --root $origine --dest-root $prova --cwd $progetto
$esito = $LASTEXITCODE
$risposta
```

Se `$esito` è diverso da zero, consulta la [diagnostica](#13-diagnostica) prima di ripetere l'operazione. Altrimenti leggi la nuova sessione.

```powershell
$copia = $risposta | ConvertFrom-Json
$copia.manifest.losses
mukade overview pi $copia.id --root $prova
```

Verifica anche l'ultimo turno e i risultati degli strumenti. Nel caso di esempio del repository, otto messaggi arrivano in Pi e due chiamate `Agent` diventano testo. Il conteggio da solo non descrive quello che è cambiato.

L'originale resta disponibile. Le due cronologie evolvono separatamente. Per lavorare nella tua installazione abituale seleziona il suo archivio come destinazione. Usa il comando `resume` della ricevuta nella cartella corretta. I file di progetto e le credenziali vanno portati a parte.

### Altri percorsi

```text
mukade hop ORIGINE ID DESTINAZIONE --root ARCHIVIO --dest-root ALTRO_ARCHIVIO
mukade dump ORIGINE ID --root ARCHIVIO --output sessione.json
mukade write DESTINAZIONE sessione.json --root ALTRO_ARCHIVIO [--cwd PROGETTO]
mukade document opencode ORIGINE ID --root ARCHIVIO --project-id PROGETTO --model-provider PROVIDER --model MODELLO
mukade intents
```

Per cambiare computer usa **Export** e **Import**, oppure `dump` e `write`. Trasferisci il documento in modo sicuro. `document opencode` mostra il formato nativo e il rapporto prima di un'importazione. Per leggere un file nativo supportato con `dump`, `hop` o `document`, aggiungi `--from-file FILE` mantenendo l'argomento ID.

### Che cosa portare

| Opzione | Effetto |
| --- | --- |
| `--children` | Scrive anche le sessioni dei sottoagenti. In caso di esportazione e importazione usalo su entrambi i comandi. |
| `--all-branches` | Legge i rami disponibili di Claude Code, Codex e Pi. Una destinazione lineare può ometterli. Un fork con un proprio ID si trasferisce separatamente, dopo l'originale. |
| `--without-tools` | Omette chiamate e risultati storici. Altri messaggi possono contenere gli stessi dati. |
| `--interrupted keep` o `drop` | Mantiene il lavoro interrotto oppure elimina i passaggi incompleti dell'agente conservando la domanda. |
| `--reasoning drop_foreign`, `as_text` o `drop` | Conserva solo dati compatibili, rende leggibile il testo disponibile oppure lo esclude. |
| `--dest-shell NOME`, `--dest-protocol NOME` | Seleziona la shell e il protocollo di destinazione. Con `none` come shell si limita la conversione dei comandi. I protocolli principali sono `anthropic-messages`, `openai-responses` e `openai-chat`. |
| `--tool-map FILE` | Indica conversioni esplicite per chiamate con un preciso insieme di argomenti. |

Alcune destinazioni richiedono `--model-provider ID`, `--model ID`, `--dest-version VERSIONE` o `--project-id ID`. OpenCode accetta `--dest-agent NOME` e `--metadata-file FILE`. Per `hop` e `write`, `--manifest FILE` salva il rapporto e `--resume-prompt TESTO` fa partire subito un turno, con i permessi e i costi dell'agente.

### Compattazione

- `none` è la modalità iniziale e conserva la cronologia selezionata.
- `--compaction portable` su `dump` o `hop` riusa l'ultimo riassunto leggibile già presente e i turni successivi.
- `--compaction summary` su `dump` o `hop` chiede un nuovo riassunto al modello di origine. Può avere un costo. `--intent NOME` implica questa modalità. `mukade intents` elenca i modelli di istruzioni. `--keep-turns N` mantiene gli ultimi N turni, normalmente zero. `--summary-model ID` e `--summary-timeout SECONDI` cambiano modello e scadenza, normalmente 300 secondi. Evita `--all-branches`.
- `--compaction native` su `hop` e `document` conserva lo storico e aggiunge un limite di contesto quando serve. Richiede `--context-window N`. `--max-output-tokens N` parte da 16.000. `--text-token-factor F` accetta un moltiplicatore almeno pari a 1. La supportano Claude Code, Codex, Pi e OpenCode.

## 5. Lavoro su disco

Se una chat di Codex è ospitata su ChatGPT o la trascrizione è scomparsa, cerca **Work on disk** nei dettagli. Con **Start in…** puoi aggiungere obiettivo, decisioni e verifiche mancanti alla nota che riceverà un nuovo agente.

```powershell
$codex = Join-Path $HOME '.codex'
mukade list codex --root $codex
$thread = Read-Host 'ID del thread'
mukade work codex $thread --root $codex --json
mukade handoff codex $thread claude_code --root $codex
```

`work HARNESS ID [--json]` mostra modifiche, rami e commit assenti dai riferimenti remoti locali. Non esegue un fetch. Leggi anche `note` ed eventuali errori Git. `handoff HARNESS ID DESTINAZIONE [--run]` salva una nuova nota e mostra il comando proposto. Aggiungendo `--run` l'agente parte subito. Le destinazioni disponibili sono `claude_code`, `codex` e `antigravity`. La nota ricostruisce il lavoro dai file disponibili. La conversazione mancante resta irrecuperabile da questa funzione.

## 6. Modelli e prompt

`ask` esegue un turno. Puoi usare l'agente installato con la sua configurazione oppure chiamare direttamente il server del modello. Per sapere dove finisce il testo verifica il provider configurato. Anche un programma locale può inoltrare richieste a un servizio cloud.

### Passare da un harness

```powershell
mukade harnesses pi --json
mukade models pi --json
mukade ask pi "Suggerisci due test per un parser CSV."
```

Il terzo comando usa la configurazione predefinita di Pi. Se hai configurato un provider locale chiamato `ollama`, scegli l'ID del modello elencato e usa quel provider esplicitamente.

```powershell
$modello = Read-Host 'ID del modello in Pi'
mukade ask pi --provider ollama --model $modello --no-tools --ephemeral "Proponi due test per un parser CSV."
```

### Chiamare un server locale compatibile con OpenAI

Avvia prima il tuo server con un modello di chat caricato. L'esempio presuppone che esponga l'API sulla porta 11434. `remote` seleziona il client API anche quando il server è sullo stesso computer.

```powershell
$api = 'http://127.0.0.1:11434/v1'
mukade models remote --base-url $api
$modello = Read-Host 'ID restituito dal server'
mukade ask remote --base-url $api --model $modello --json "Proponi due test per un parser CSV."
```

Per il protocollo nativo di Ollama usa `--protocol ollama --base-url http://127.0.0.1:11434` senza `/v1`. Se il server non pubblica un elenco, passa un ID noto. Non tutti i modelli elencati supportano la chat.

### Sintassi di models e ask

```text
mukade models [HARNESS] [--json] [--offline] [--timeout SECONDI]
mukade models remote (--endpoint NOME | --base-url URL [--protocol PROTOCOLLO] [--key-env VAR])
mukade ask HARNESS [PROMPT|-] [--model ID] [--provider ID] [--effort LIVELLO] [-- ARGOMENTI...]
mukade ask remote [PROMPT|-] (--endpoint NOME | --base-url URL --model ID [--protocol PROTOCOLLO] [--key-env VAR])
```

| Parametri | Quando usarli |
| --- | --- |
| `--json` | Per uno script. In `mukade.models/1` esamina `harnesses`, `ok`, `source`, `note` e `spec`. In `mukade.ask/1` leggi `ok` prima di `text`, poi `session_id`, `reported_model`, `usage` e `duration_ms`. |
| `--timeout SECONDI` | Scadenza di 120 secondi per la lista, 600 per un prompt. Zero disattiva la scadenza. |
| `--offline` | Usa il catalogo locale per le liste supportate. Una richiesta al server richiede comunque la connessione al server. |
| `--prompt-file FILE` | Legge un file UTF-8. In alternativa passa il prompt come argomento o via stdin con `-`. Scegli una sola fonte. |
| `--root ARCHIVIO`, `--cwd PROGETTO` | Selezionano il profilo e la cartella di esecuzione per una richiesta locale. |
| `--session ID` | Continua una sessione locale esistente. Una normale continuazione può modificarne la cronologia. |
| `--ephemeral` | Evita la persistenza nell'archivio di Claude Code, Codex, OpenCode o Pi. Non annulla le modifiche ai file e non governa la conservazione dei dati del provider. |
| `--no-tools` | Chiede di disattivare gli strumenti. Su Codex il risultato è parziale. Controlla `no_tools.remaining` in `harnesses --json`. Antigravity CLI rifiuta l'opzione. |
| `--model`, `--provider`, `--effort` | Scelgono modello, fornitore e livello di ragionamento se supportati. Le opzioni dopo `--` vanno all'harness locale. |

Per Claude Code scegli il provider nella configurazione dell'agente. Per Pi e OpenCode indica il modello quando specifichi il provider. OpenCode usa la variante del modello per lo sforzo di ragionamento. DeepSeek richiede modello e provider insieme e legge lo sforzo dal profilo. Hermes consente i tre parametri. Antigravity CLI usa le proprie impostazioni. Solo Claude Code, Codex, Pi e OpenCode espongono qui una lista di modelli, con alias di catalogo per Claude Code.

## 7. API e strumenti

### Salvare una connessione

Continua dall'esempio del server locale. Imposta i limiti reali del modello caricato. Qui la finestra vale 8.192 token e il budget di risposta 1.024.

```powershell
mukade endpoints add locale --protocol openai-chat --base-url $api --model $modello --context-window 8192 --max-output 1024
mukade endpoints list
mukade ask remote --endpoint locale --max-tokens 512 "Genera un esempio di campo CSV con una virgola."
```

Il nome del profilo può contenere fino a 32 lettere minuscole, cifre, trattini o underscore. Inizia con una lettera o una cifra. `all` è riservato. Per un provider che richiede autenticazione usa per esempio `--key-env OPENAI_API_KEY`. Passa solo il nome della variabile. Non inserire chiavi nell'URL o negli argomenti. Per trasmettere una chiave fuori dal computer serve HTTPS.

```text
mukade endpoints [list]
mukade endpoints protocols
mukade endpoints add NOME --protocol PROTOCOLLO --base-url URL --model ID --context-window N
mukade endpoints add NOME --from PROVIDER/MODELLO [--offline] [--protocol PROTOCOLLO]
                      [--base-url URL | --use-catalog-url] [--context-window N]
mukade endpoints remove NOME
```

`protocols` elenca gli adattatori disponibili senza collegarsi al provider. Entrambe le forme di `add` accettano `--key-env VAR`, `--max-output N`, `--schema-mode MODO` e `--replace`. Su OpenAI Chat, `--output-field` sceglie `max_tokens` o `max_completion_tokens`. Verifica il dominio prima di accettare `--use-catalog-url`. La finestra è tra 1.024 e 100.000.000 token e l'uscita può usare al massimo metà della finestra.

### Catalogo locale

```text
mukade models sync [--previous] [--json]
mukade models status [--json]
mukade models search TESTO [--provider ID] [--offline] [--json]
mukade models inspect (PROVIDER/MODELLO | --endpoint NOME) [--offline] [--json]
```

`sync` scarica una copia di models.dev. `status` legge lo stato locale. `search` cerca nel catalogo e `inspect` mostra una variante o un profilo collegato. Solo la prima barra separa provider e ID. Un risultato non garantisce accesso dal tuo account.

Le ricerche, le ispezioni e `endpoints add --from` controllano gli aggiornamenti al primo uso e dopo 24 ore. `--offline` salta il controllo. `MUKADE_MODELS_SYNC=off` disattiva gli aggiornamenti automatici. `MUKADE_MODELS_URL` sceglie una fonte alternativa. `sync --previous` ripristina la copia precedente. I profili salvati restano invariati.

### Risposte strutturate

`--json` formatta il risultato di Mukade. `--schema` specifica il formato desiderato per il testo prodotto dal modello. Salva questo esempio in `risposta.json`.

```json
{"type":"object","properties":{"esempio":{"type":"string"}},"required":["esempio"],"additionalProperties":false}
```

```powershell
mukade ask remote --endpoint locale --schema .\risposta.json --schema-mode auto --json "Dammi un esempio di campo CSV."
```

Verifica `ok`, `truncated` e `structured_via`. Decodifica `text` e convalida i valori. `--schema-name NOME` assegna un nome allo schema. `strict` usa il formato nativo, `tool` forza una funzione per ottenere l'oggetto, `json` richiede un oggetto e `prompt` invia istruzioni al modello. `auto` sceglie una modalità prima della richiesta. Un rifiuto non provoca nuovi tentativi in altri formati.

`--system TESTO` aggiunge istruzioni. `--max-tokens N` limita una risposta e `--effort` accetta, se il modello lo permette, `zero`, `none`, `minimal`, `low`, `medium`, `high`, `xhigh` o `max`. Il ragionamento può consumare parte del budget.

### MCP e immagini

Per impostazione predefinita le richieste API dirette non hanno strumenti. Se controlli un server MCP che espone un'operazione di stato, puoi provarla così.

```powershell
mukade ask remote --endpoint locale --mcp http://127.0.0.1:8765/mcp --max-tool-rounds 1 --json "Leggi lo stato e riassumi gli errori."
```

`--mcp` accetta un URL Streamable HTTP, JSON o un file di configurazione. Ripetilo per più server. Una configurazione con `command` avvia un processo locale. `--max-tool-rounds` parte da 20 e arriva a 200. Evita `--no-tools` e `--schema-mode tool` quando usi MCP.

`--vision` autorizza tutti i server MCP di quella richiesta a inoltrare immagini PNG o JPEG al modello attraverso `openai-chat`, `openai-responses` o `anthropic`. Rimuovi dati privati da pixel e metadati. Senza consenso passa un segnaposto. Ogni immagine può pesare fino a 4 MiB. Il limite complessivo è 128 MiB prima della codifica. Riducilo con `--max-vision-bytes N`. Controlla `tool_calls` e `tool_rounds`. In caso di errore, le azioni già eseguite possono avere modificato lo stato.

## 8. Chat

La stanza condivide messaggi e assegnazioni. Ogni agente mantiene il proprio contesto, la propria identità e i propri permessi. Se due agenti devono modificare gli stessi file, valuta due worktree Git separati.

### Avviare uno swarm

Apri due terminali sul progetto con la stessa cartella dati. Nel primo avvia il coordinatore.

```sh
mukade chat launch claude_code --room review --role lead --listen 300
```

Nel secondo avvia il partecipante che svolgerà il compito.

```sh
mukade chat launch pi --room review --role worker --listen 300
```

In **Chat → review** controlla i nomi dei membri. Chiedi al coordinatore di inviare al worker un incarico preciso, per esempio eseguire i test del parser. Un messaggio rivolto a tutta la stanza non risveglia chi è in attesa. Usa il destinatario esplicito o una menzione.

| Ruolo | Compito |
| --- | --- |
| `lead` | Invia messaggi e assegna compiti ai worker |
| `worker` | Risponde all'incarico con `done` oppure `blocked` e una motivazione |
| `peer` | Scambia messaggi liberi. È il ruolo predefinito per il lancio. |
| `observer` | Legge e osserva una versione ridotta della sessione associata a un membro |

Puoi entrare dalla finestra come peer o lead, controllare **To**, inviare con **Invio** e andare a capo con **Shift+Invio**. Segui i messaggi in **Feed**, ripercorri gli eventi in **Graph** e controlla le assegnazioni. Con **Rejoin** recuperi una partecipazione rimasta aperta.

### Avvio, connessione e autorizzazioni

```text
mukade chat start [--port N]
mukade chat status
mukade chat stop
mukade chat serve [--port N]
mukade chat tools
mukade chat connect|disconnect|trust HARNESS [--dry-run]
mukade chat launch HARNESS --room NOME [--role RUOLO] [--listen SECONDI] [--max-wakes N] [-- ARGOMENTI...]
mukade chat endpoints ...
mukade chat remote PROFILO --room NOME [--name NOME] [--role peer|lead] [--max-replies N] [--max-tokens N] [--listen SECONDI]
```

- `start` avvia il servizio in background. Per una porta automatica ometti `--port`. `serve` resta in primo piano. `status` mostra stato e cartella. `stop` conserva stanze e messaggi. `tools` elenca gli schemi delle operazioni.
- `launch` avvia anche il servizio quando serve. `--listen` attende dopo un turno fino a 3.600 secondi. `--max-wakes` limita le riattivazioni, di norma a 10. Ogni turno attivo può comportare costi.
- `connect` registra gli strumenti MCP nel profilo di Claude Code, Codex, OpenCode, Pi o Antigravity CLI. `disconnect` rimuove la registrazione. Usa prima `--dry-run` e riavvia la sessione per caricare le modifiche.
- Prima del lancio con Codex verifica `mukade chat trust codex --dry-run` e ripeti senza `--dry-run` per autorizzare i tre hook. Per Hermes usa `trust hermes` per installare il plugin. Ripeti dopo aggiornamenti o spostamenti di Mukade. OpenCode entra al primo prompt. DeepSeek usa una patch privata per l'esecuzione.
- Antigravity CLI lascia la chiave `mukade` in `.agents/hooks.json` nel progetto. Evita di commetterla e rimuovi solo quella chiave per annullare il cambiamento. Per rispondere serve anche `connect antigravity`.

### Invitare un modello tramite API

```sh
mukade chat remote locale --room review --name critico --role peer --max-replies 3 --listen 600
```

Controlla il nome nel messaggio `joined` e scrivi, per esempio, «@critico Quale caso limite ci manca?». Il membro può leggere parte della cronologia e rispondere. Non ha strumenti o accesso ai file. Avvisa i partecipanti prima di trasmettere la conversazione a un provider.

Il limite predefinito è 10 risposte e 3.600 secondi di inattività. I massimi sono 1.000 e 86.400. `--max-tokens` limita la singola risposta. `replied` indica l'invio, `withheld` un contenuto trattenuto, `failed` un errore e `done` la conclusione. Usa **Ctrl+C** per uscire prima. `mukade chat endpoints` gestisce gli stessi profili di `mukade endpoints`.

### Pilotare una stanza senza avviare un modello

L'esempio crea due partecipanti di prova. Usa una stanza nuova. Chi esegue lo script interpreta entrambi i ruoli. I rispettivi `member_handle` consentono di agire come quei membri e vanno tenuti privati.

```powershell
mukade chat start
$stanza = (mukade chat open --name prova-csv --json | ConvertFrom-Json).room_id
$capo = (mukade chat join --room-id $stanza --harness claude_code --name piano --role lead --json | ConvertFrom-Json).member_handle
$agente = (mukade chat join --room-id $stanza --harness pi --name test --role worker --json | ConvertFrom-Json).member_handle
$incarico = mukade chat send --room-id $stanza --member-handle $capo --recipients test --text "Controlla il CSV" --json | ConvertFrom-Json
mukade chat wait --room-id $stanza --member-handle $agente --timeout-seconds 1
mukade chat signal --room-id $stanza --member-handle $agente --instruction-event-id $incarico.event_id --signal done
mukade chat members --room-id $stanza
mukade chat ledger --room-id $stanza
```

Verifica `last_signal.state` nel membro `test`. Per segnalare un problema usa `--signal blocked --reason "Manca il file"`. La ragione di un blocco deve stare su una riga di massimo 200 caratteri. Omettila con `done`.

### Tutte le operazioni di stanza

Anteponi `mukade chat` a ogni riga. Sostituisci `STANZA` con `--room-id ID` e `MEMBRO` con `--room-id ID --member-handle HANDLE`. Le modifiche accettano `--request-id UUID`. Conserva l'UUID stampato su stderr e riusalo sugli stessi argomenti se l'esito è incerto. `--json` compatta l'output.

```text
rooms [--cursor C] [--limit N]
open --name NOME
close STANZA
reopen STANZA
delete STANZA --expected-revision REVISIONE --confirm
join STANZA --harness HARNESS --role RUOLO [--name NOME] [--session-id ID] [--host]
rejoin STANZA --member-id ID [--session-id ID] [--host]
members STANZA [--cursor C] [--limit N]
leave MEMBRO
candidates --harness HARNESS [--cwd CARTELLA] [--cursor C] [--limit N]
bind MEMBRO --harness HARNESS --session-id ID [--source-ref RIF]
unbind MEMBRO
send MEMBRO (--text TESTO | --text-file FILE) [--recipients NOME,NOME]
signal MEMBRO --instruction-event-id ID --signal done|blocked [--reason MOTIVO]
peek MEMBRO [--budget-chars N]
read MEMBRO [--budget-chars N] [--ack-batch-id ID] [--through-event-id ID]
wait MEMBRO [--timeout-seconds N] [--addressed-only] [--budget-chars N] [--ack-batch-id ID]
ack MEMBRO --batch-id ID
observe MEMBRO --target-member-id ID [--latest] [--last-turns N] [--budget-chars N] [--ack-batch-id ID]
ledger STANZA [--member-handle HANDLE] [--actor NOME] [--kind TIPO] [--since ID] [--until ID] [--mention NOME] [--text TESTO] [--cursor C] [--limit N]
export STANZA [--member-handle HANDLE] [--cursor C] [--limit N] [--output FILE_NUOVO]
set-role MEMBRO --member-id ID --role RUOLO
retire MEMBRO --member-id ID
```

`candidates` cerca le sessioni che puoi associare con `bind` e scollegare con `unbind`. `observe` segue una sessione associata. `peek` lascia gli eventi da leggere. `read` li consuma, `wait` li attende per 30 secondi salvo diversa indicazione, massimo 300. La CLI conferma la ricezione dopo la stampa. Un client MCP usa `ack` con il `batch_id`.

`ledger` filtra gli eventi e `export --output FILE_NUOVO` salva la cronologia in JSON Lines. `close` conserva i messaggi e `reopen` riapre la stanza. **`delete` elimina la cronologia** e richiede una stanza chiusa e la revisione corrente.

`join --host` identifica l'utente e `rejoin --host` recupera il suo ruolo. Con l'handle dell'host, `set-role` cambia il ruolo di un partecipante e `retire` lo rimuove. Gli strumenti degli agenti non ricevono la credenziale dell'host. Un programma con accesso alla shell dello stesso utente può comunque leggerla.

## 9. Plugin Synthesis

Usa questa pagina per ottenere **un solo plugin da più sorgenti**. Per esempio, puoi riunire due plugin di revisione del codice e una skill che propone test di regressione. Per distribuire un plugin già pronto vai direttamente al [capitolo 10](#10-plugin-sync).

1. Apri **Plugin Synthesis → AI settings** e scegli Claude Code, OpenCode o Hermes Agent, già installato e autenticato. Claude Code consente un tetto di spesa in dollari. Gli altri due non hanno questo limite nell'interfaccia. L'agente può eseguire comandi e leggere file con i tuoi permessi.
2. Scegli **New project**. Assegna un nome, un **Plugin id** permanente come `review-kit`, un autore e una cartella di destinazione. Specifica il repository solo se vuoi predisporre la pubblicazione.
3. In **Inputs** inserisci un percorso completo o un indirizzo HTTPS per riga. Per una sottocartella del repository aggiungi `#percorso`. Puoi indicare tutte le sorgenti nello stesso progetto.

   ```text
   C:\Sorgenti\review-plugin
   C:\Sorgenti\style-review
   C:\Sorgenti\skills\regression-tests
   ```

4. In **Your request** spiega come risolvere i conflitti. Per esempio, «Produci una sola revisione, elimina i controlli di stile duplicati e proponi un test di regressione quando la correzione cambia il comportamento».
5. Avvia il lavoro. L'agente analizza le sorgenti e decide come combinare le funzioni. La factory controlla pacchetto, revisioni, licenze e varianti. Verifica personalmente i diritti di riuso prima di distribuire il risultato. Una licenza assente indicata come `NOASSERTION` non conferisce diritti.
6. In **Inputs** seleziona ogni sorgente per vedere dove confluiscono le sue funzioni. In **Examples** segui i passaggi numerati sul grafo. In **Records** controlla le decisioni e i vincoli. In **Runs** esamina gli esiti delle esecuzioni.
7. Prova una richiesta che dovrebbe attivare il suggerimento di test e una che riguarda solo lo stile. La simulazione può usare Claude Code, Codex o un'API compatibile con OpenAI. Riprodurre una decisione registrata è diverso dal chiedere una nuova valutazione a un modello.
8. Scegli **Install via Plugins** per distribuire alle installazioni desiderate o **Export to folder** per estrarre una sola variante. Scegli una nuova cartella. Per Hermes può esserci anche `hermes-mcp`. La variante Copilot, se presente, si può esportare.

### Manutenzione di un progetto

Il file `review-kit.mp` comprende gli input fissati alle rispettive revisioni, istruzioni, decisioni, cronologia, prove e build. Puoi riaprirlo con **Open project file…**. Fai una copia prima di interventi importanti. Togliere una voce dall'elenco mantiene il file. **Delete** lo cancella.

| Azione | Quando usarla |
| --- | --- |
| **Add input**, **Move pin**, **Remove** | Aggiungi una sorgente, modifica la revisione seguita o escludi un input. |
| **Edit details** | Cambia i metadati o la destinazione di pubblicazione. L'ID resta fisso. |
| **Harmonize again** | Chiedi all'agente di riconsiderare le decisioni dopo modifiche alle sorgenti o alle istruzioni. |
| **Rebuild (no AI)** | Rigenera le varianti con le decisioni attuali e incrementa la versione. Controlla i file prima di distribuirli. |
| **Release** | Invia l'archivio al repository configurato. Verifica prima ramo, versione, prefisso dei tag e workflow. |

Per migrare da Muro, disattiva la vecchia sincronizzazione e conserva registri, progetti e cartelle esterne. `mukade plugins import_muro --input migrazione.json` con `{"directory":"C:/Muro/data","include_ai":false}` produce un'anteprima. Per confermare aggiungi la `revision` numerica restituita e il campo `confirm` con il valore di `review`. Verifica in seguito profili, sorgenti e registrazioni MCP. Alcuni percorsi restano riferimenti ai file originali. [Procedura di migrazione](usage/projects.md#move-a-muro-registry).

## 10. Plugin sync

La pagina **Plugins** rappresenta un plugin per riga e un profilo per colonna. Una casella selezionata indica la destinazione desiderata. Per distribuire lo stesso plugin a Codex e Pi, crea una riga e seleziona entrambe le colonne.

1. **Add harness** aggiunge un profilo. Controlla sia il programma sia la cartella di configurazione. Se più installazioni usano quel profilo, la modifica le riguarda tutte.
2. **Add plugin** accetta una cartella locale, un archivio `.mp`, un repository Git HTTPS o `proprietario/repository`. Usa `#sottocartella` oppure `#nome.mp` per scegliere un elemento preciso.
3. **Check source** elenca le varianti. In uno store scegli il singolo plugin. **Install on** seleziona i profili. Puoi salvare la riga senza installare nulla.
4. **Updates and builds** sceglie l'ultima release stabile, l'ultimo commit o un riferimento Git preciso. Per una cartella locale la versione fissata deve coincidere con quella del plugin.
5. **Check now** confronta sorgenti e installazioni. Esamina percorsi, conflitti, sostituzioni e avvisi. Applica la singola variante o il piano approvato. Verifica **Activity** e ripeti il controllo.

### Installazioni esistenti e aggiornamenti

- **Installed, not in your list** mostra copie già presenti. Con **Adopt as** puoi associarle a una voce senza alterare gli altri profili. Controlla l'origine prima di adottare una copia.
- **Still installed** indica una copia rimasta dopo la deselezione. Di norma eliminare la riga smette di seguirla lasciando il plugin installato.
- La sincronizzazione automatica parte disattivata. Se la abiliti, controlla subito, all'avvio e ogni ora. Una revisione aperta sospende le modifiche automatiche. Puoi controllare separatamente aggiornamenti e ripristini.
- **Keep syncing in the system tray** mantiene il servizio quando chiudi la finestra. **Quit Mukade** lo arresta. Su Windows **Start this copy** registra questa copia all'accesso. Disattivalo prima di spostarla.
- **Also sync when local .mp files or harness settings change** ricontrolla i metadati locali ogni 15 secondi. Le novità remote e le rimozioni richiedono un controllo completo.
- Il criterio `keep` conserva le copie fuori elenco. `remove` propone le rimozioni. `immediate` può cancellare automaticamente anche plugin installati a mano sui profili abilitati. Controlla ogni percorso prima di cambiarlo.
- Se le build della factory espongono oltre 15 skill sullo stesso profilo, controlla `fleet_folding`. Mukade può raggruppare le voci per pacchetto e aggiornare una sezione delimitata di `AGENTS.md` nel profilo Codex.

### Controllo da terminale

```sh
mukade plugins list
mukade plugins discover
mukade plugins scan
mukade plugins check
```

Il controllo restituisce `snapshot`, `plan` ed `errors`. Esamina `plan.operations`, `plan.warnings` e `plan.blockers`. Per eseguire il piano approvato, salva `{"plan_id":"ID_DEL_PIANO"}` in `approvazione.json` usando il valore esatto di `plan.id`, poi esegui `mukade plugins apply --input approvazione.json`. Se il piano è cambiato ripeti il controllo. **`sync_now` può applicare modifiche anche con l'automatismo desktop spento.**

La forma generale è `mukade plugins [list|AZIONE] [--input FILE|-]`. Il trattino legge un oggetto JSON da stdin. Per modificare il registro usa la `registry.revision` corrente. Per aprire un progetto usa `open_project` con `{"path":"C:/Plugins/review-kit.mp"}`, poi `project` con l'`id` restituito.

| Gruppo | Azioni disponibili |
| --- | --- |
| Stato e registro | `list`, `registry`, `snapshot`, `status`, `watch_status` |
| Individuazione e profili | `discover`, `scan`, `save_target`, `remove_target` |
| Sorgenti e selezioni | `inspect_plugin_source`, `save_plugin`, `remove_plugin`, `select_plugin_target`, `settings`, `set_removal_policy` |
| Piani e sincronizzazione | `resolve`, `plan`, `check`, `apply`, `recover_sync`, `sync_now` |
| Istruzioni e adattamento | `custom_instructions`, `open_custom_instructions`, `adapt`, `import_muro` |
| Archivio progetti | `projects`, `project`, `open_project`, `open_folder`, `remove_project`, `delete_project` |
| Creazione e modifica | `create_project`, `project_job`, `edit_project`, `rebuild_project`, `project_updates`, `jobs`, `cancel_job` |
| Simulazione e configurazione | `simulate`, `cancel_simulation`, `models`, `env_present` |
| Distribuzione | `install_project`, `extract_project`, `extract_plugin`, `release_project` |
| Server MCP della factory | `mcp_status`, `install_mcp`, `remove_mcp` con il `target_id` salvato |

**Mukade MCP server** nel profilo Claude Code o Codex consente alle nuove sessioni di usare le funzioni della factory. Aggiorna una registrazione che punta a un'altra copia. La connessione MCP della chat va configurata separatamente.

## 11. Vago

Apri **Harnesses → Copies on this computer**. Controlla versione, metodo di installazione, percorso, accesso e profili condivisi. **Open terminal** apre la copia scelta. **Check for updates** consulta i servizi esterni. **History** mostra gli ultimi 100 eventi.

```text
vago --identity
vago --version
vago --help
vago list [HARNESS] [--check-updates] [--json]
vago describe TARGET [--json]
vago scan CARTELLA... [--json]
vago forget CARTELLA [--json]
vago versions HARNESS [--offline] [--json]
vago run TARGET
vago history [--json]
```

Copia `TARGET` dal campo `target` di `vago list --json`. `describe` mostra una copia. `scan` registra le installazioni riconosciute tramite `vago-portable.json` fino a sei livelli. `forget` rimuove la registrazione e conserva i file. `versions --offline` usa il catalogo locale.

### Manutenzione

```text
vago install HARNESS [--method npm|native|standalone|script|winget] [--portable CARTELLA] [--to-version VERSIONE]
vago update TARGET [--to-version VERSIONE]
vago repair TARGET
vago rollback TARGET
vago clean TARGET [--deep]
vago reset TARGET
vago recover TARGET
vago uninstall TARGET
```

Per prima cosa chiedi una **simulazione**. Ad esempio, `vago update codex --dry-run --json`. Verifica il piano e chiudi le sessioni che usano i file interessati. Per confermare interattivamente ometti `--dry-run`. Da uno script sostituiscilo con `--confirm ID_PIANO`. Se qualcosa cambia, controlla di nuovo. `--yes` non autorizza eliminazioni o script di installazione scaricati.

| Operazione | Conseguenze |
| --- | --- |
| `install`, `update` | Installano o aggiornano il programma con un metodo supportato. Le copie portatili sono disponibili per Codex, Claude Code, Pi, OpenCode e DeepSeek. |
| `repair`, `rollback` | Riparano l'installazione o riportano un eseguibile portatile alla versione precedente. Il profilo mantiene i dati attuali. |
| `clean` | Elimina i dati temporanei elencati. Su Claude Code `--deep` può includere piani, attività, backup e download. |
| `reset` | **Cancella il profilo**, incluse le sessioni, le impostazioni, i plugin e gli accessi locali. I portachiavi di sistema possono conservare credenziali. |
| `recover` | Gestisce un reset interrotto. Verifica se il piano ripristina il profilo o conclude la cancellazione. Un reset completato resta definitivo. |
| `uninstall` | Per una copia di sistema elimina il programma e mantiene il profilo. Per una copia portatile elimina l'intera cartella, profilo compreso. |

Prima di un reset salva una copia del profilo e sospendi la sincronizzazione dei plugin. Per spostare un'installazione portatile chiudi il programma, sposta tutta la cartella, riapri dal nuovo percorso, esegui **Scan folder** e aggiorna l'inventario dei plugin. Se compare **Moved folder** segui **Repair** sul computer originale. I percorsi di progetto già registrati nella trascrizione di Pi possono richiedere la vecchia posizione.

## 12. Automazione

### Trasferimenti ripetibili

Su `hop` usa `--expect-sha256 HASH` per rifiutare una sorgente cambiata e `--dest-id ID` per impedire una seconda scrittura con lo stesso identificativo. Salva entrambi i valori prima di iniziare. Per file singoli usa l'hash SHA-256 del file. Per archivi a database o conversazioni su più file usa `source.content_sha256` nel manifest di una cattura precedente.

Per Claude Code, Codex, Pi e Antigravity CLI usa un UUID. DeepSeek accetta anche `session-UUID`. OpenCode usa `ses_…` e richiede un database persistente. Hermes assegna l'ID. Per Claude Code, Codex e Pi, `--dest-path FILE` su `hop` e `write` riserva un percorso assoluto interno all'archivio. `--timing` mostra le durate su stderr sui comandi supportati.

### Client persistenti

`mukade serve` legge una richiesta JSON per riga. All'avvio risponde con lo schema `mukade.serve/1` e la versione. Prova una lettura in PowerShell.

```powershell
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
'{"id":1,"op":"sessions","args":{"installation":"claude_code"}}' | mukade serve
```

La risposta ha `id`, `ok` e `result` oppure `error`. Possono essere attive 32 richieste contemporaneamente. Associa le risposte per ID e attendi quelle necessarie prima di proseguire. Il limite è 16 MiB per riga. Chiudere stdin fa completare le operazioni accettate.

| Ambito | Operazioni |
| --- | --- |
| Installazioni | `installations`, `harness_inventory`, `system_roots`, `scan_folder` |
| Conversazioni | `sessions`, `transcript`, `session_stamp`, `raw` |
| Copia e ripresa | `hop_options`, `hop`, `export`, `import`, `resume` |
| Stato su disco | `work`, `handoff_options`, `handoff` |
| Plugin | `plugins` con `action` e `payload` |
| Chat | `chat_status`, `chat_rooms`, `chat_members`, `chat_ledger`, `chat_write`, `chat_start`, `chat_stop`, `chat_launch` |

Prima di operare con un ID elenca l'installazione. Dopo una scrittura richiama `installations` per aggiornare la cache. `hop` richiede una struttura `args` annidata. Per il formato preciso consulta la [specifica operativa](usage/automation.md#operations).

Nella distribuzione Windows le richieste chat usano `mukade-chat --serve`. Senza trattini, `mukade-chat serve` avvia il servizio delle stanze. `mukade-chat OPERAZIONE` equivale a `mukade chat OPERAZIONE`. Verifica il programma con `--identity`, `--version` o `--help`.

## 13. Diagnostica

| Esito della CLI principale | Come procedere |
| --- | --- |
| `0` | Operazione completata. Controlla comunque avvisi, perdite e risultati vuoti. |
| `1` | Sintassi o opzione errata. Apri l'aiuto del comando interessato. |
| `2` | Richiesta rifiutata. Verifica percorso, ID, permessi, funzionalità supportata e corrispondenza dell'hash. |
| `4` | Operazione fallita. Controlla eseguibile, provider, limite di tempo e azioni degli strumenti già svolte. |
| `5` | Lettura fallita, importazione incerta, operazione parziale o sessione temporanea residua. Verifica la destinazione prima di riprovare. |

`vago` usa 0 e 1. La factory può assegnare significati specifici ai singoli comandi. `chat launch` e `handoff --run` possono restituire l'esito del programma avviato.

- **La copia sembra fallita.** Ricarica la destinazione e cerca l'ID o il percorso della ricevuta. Se è fallito soltanto il prompt, riprendi la sessione già scritta. Se sono falliti i sottoagenti, verifica quali copie esistono. Evita un altro trasferimento completo alla cieca.
- **La chat non si apre.** Confronta `mukade chat status` nei due terminali. Per `data_folder_refused` scegli una cartella locale esterna al progetto. Dopo un aggiornamento riavvia il servizio. Per `stale_member` recupera il partecipante con `rejoin`.
- **Il modello non risponde.** Verifica `key_set`, URL, ID, finestra e budget. Usa il nome indicato da `joined` e indirizza il messaggio al destinatario. Per `ask` controlla `leftover` prima di ripetere una richiesta fallita.
- **Il plugin non si aggiorna.** Controlla **Activity**, sorgente e revisione. Risolvi le richieste di adozione. Una revisione aperta mette in pausa le modifiche automatiche.
- **La finestra non trova un componente.** Confronta percorsi e versioni in **Settings → About**. Ripristina la cartella completa della stessa release.

Per segnalare un problema indica sistema, versioni, passaggi, esito ed esempio minimo. Rimuovi chiavi, handle, codice privato e percorsi personali prima di condividerlo.

## 14. Factory CLI

Il pacchetto di esempio **Pressroom** combina due sorgenti fittizie in otto funzionalità. Puoi usarlo per i due controlli offline qui sotto. Per generare una build servono repository reali e raggiungibili. Per una valutazione completa occorrono anche i casi di contesto del tuo progetto.

`mukade factory` lavora sui pacchetti e sugli archivi `.mp`. Da una copia del repository puoi provare questi due controlli senza avviare un modello.

```sh
mukade factory validate --manifest factory/tests/fixtures/package/sources.json
mukade factory check-sources --manifest factory/tests/fixtures/package/sources.json --offline-pins
```

| Fase | Comandi |
| --- | --- |
| Preparazione | `init` inizializza una sorgente. `intake` prepara l'analisi di un input, `harmonize` prepara le istruzioni comuni, `review` prepara la revisione. Questi passaggi lasciano le decisioni all'agente. |
| Controlli | `validate` verifica la struttura. `check-sources` controlla identità, revisioni e licenze. `license-check` cerca testi di licenza. `baseline` confronta le revisioni e restituisce 1 per sorgenti arretrate o incerte. `repin` aggiorna un riferimento invariato o richiede una revisione con esito 2. |
| Esecuzione | `agent` usa un'API compatibile con OpenAI per un passaggio. `absorb` prende una singola sorgente e può arrivare fino all'installazione. Per più sorgenti insieme usa **Plugin Synthesis**. |
| Build | `build` genera la release, `install` installa una variante, `marketplace` genera i cataloghi Claude Code e Codex, `mcp` avvia il server stdio della factory. |
| Valutazione | `eval design` prepara la copertura, `eval check` verifica i casi, `eval prepare` genera la prova senza le risposte attese, `eval score` confronta i risultati. |
| Archivi | `project pack` crea l'archivio, `unpack` lo apre in una cartella nuova, `extract` estrae una variante. `info`, `version` e `verify` mostrano dati e controllano il contenuto. Controlla `error` anche con esito 0 per `info --summary`. |
| Modifica | `project new` avvia un progetto, `edit` cambia i metadati, `commit` costruisce e registra la nuova versione. |
| Simulazione | `project simulate-prepare` genera il contesto, `simulate-check` valida una risposta e `simulate` chiede la classificazione a un endpoint. |
| Pubblicazione | `project migrate-store` stampa una patch da esaminare. `project release` può pubblicare nel repository del progetto. Usa prima `--dry-run`. |

### Sintassi completa della factory

Anteponi `mukade factory` a ciascuna riga. Per le descrizioni dei parametri aggiungi `--help` al sottocomando. I nomi degli adattatori della factory possono differire da quelli delle sessioni, per esempio `claude-code` e `deepseek`.

```text
validate [--manifest MANIFEST]
check-sources [--manifest MANIFEST] [--offline-pins]
build [--manifest MANIFEST] [--out OUT] [--host-root HOST_ROOT]
intake [--manifest MANIFEST] source_id
harmonize [--manifest MANIFEST]
review [--manifest MANIFEST] [--adversarial]
baseline [--manifest MANIFEST] [--json]
repin [--manifest MANIFEST] [--to TO] [--dry-run] [--json] source_id
init [--slug SLUG] [--license LICENSE_NAME] --goal GOAL [--select PATH] [--release RELEASE] [--static] [--head] repo_url directory
install --harness {claude-code,codex,opencode,pi,antigravity,deepseek,hermes} --home HOME adapter_dir
marketplace repository folder
license-check folder
mcp [--manifest MANIFEST] [--tools NAME[,NAME...]]
agent [--manifest MANIFEST] [--api-base API_BASE] --model MODEL [--api-key-env API_KEY_ENV] [--rounds ROUNDS] {intake,harmonize,review} [source_id]
absorb [--slug SLUG] [--license LICENSE_NAME] --goal GOAL [--select PATH] [--release RELEASE] [--static] [--head] [--api-base API_BASE] --model MODEL [--api-key-env API_KEY_ENV] [--rounds ROUNDS] [--harness {claude-code,codex,opencode,pi,antigravity,deepseek,hermes}] [--home HOME] [--out OUT] repo_url directory
eval design [--manifest MANIFEST] [--cases CASES] [--out OUT]
eval check [--manifest MANIFEST] [--cases CASES]
eval prepare [--manifest MANIFEST] [--fleet PKG_OR_MP [PKG_OR_MP ...]] [--budget BUDGET] [--unmanaged-skills UNMANAGED_SKILLS] [--cases CASES] [--cache DIR] [--context] [--trigger] [--runs RUNS] [--out OUT]
eval score [--manifest MANIFEST] [--fleet PKG_OR_MP [PKG_OR_MP ...]] [--budget BUDGET] [--unmanaged-skills UNMANAGED_SKILLS] [--cases CASES] [--cache DIR] [--context] [--trigger] decisions
project pack [--manifest MANIFEST] --out OUT [--sources-cache DIR] [--release DIR]
project unpack --out OUT mp
project extract --harness HARNESS --out OUT [--expect-digest EXPECT_DIGEST] [--cache DIR] mp
project info [--summary] [--cache DIR] mp
project version mp
project verify [--build-info] [--cache DIR] mp
project new [--repository URL] [--branch BRANCH] [--tag-prefix TAG_PREFIX] --name NAME --slug SLUG --author AUTHOR [--version VERSION] folder
project edit [--repository URL] [--branch BRANCH] [--tag-prefix TAG_PREFIX] --expect-digest SHA256 [--name NAME] [--author AUTHOR] [--no-repository] [--records FILE] [--changelog FILE] mp
project commit --out OUT (--expect-digest SHA256 | --create) --operation OPERATION [--step {patch,minor,major,none}] [--summary FILE] [--engine ENGINE] [--budget BUDGET] [--cost COST] [--packaged-inputs] [--slug SLUG] [--name NAME] [--author AUTHOR] folder
project release [--expect-digest SHA256] [--init] [--dry-run] [--cache DIR] mp
project migrate-store [--commit COMMIT] repository
project simulate [--manifest MANIFEST] [--cache DIR] --task TASK [--stack TOKEN] --model MODEL [--api-base API_BASE] [--api-key-env API_KEY_ENV] [mp]
project simulate-prepare [--manifest MANIFEST] [--cache DIR] --task TASK [--stack TOKEN] [mp]
project simulate-check [--manifest MANIFEST] [--cache DIR] --context CONTEXT --answer ANSWER [mp]
```

Per la sintassi della versione installata usa `mukade --help`, `mukade ask --help`, `mukade models --help`, `mukade endpoints --help`, `mukade chat --help`, `mukade plugins --help`, `mukade factory --help` e `vago --help`.

[Torna all'indice](#indice) · [Guide per harness](usage/harnesses/README.md) · [Esempi dei provider](usage/remote-models.md#adapter-reference) · [Documentazione tecnica](README.md)
