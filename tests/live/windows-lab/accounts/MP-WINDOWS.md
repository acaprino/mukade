# Tempi di apertura e aggiornamento dei file .mp

La prova distingue la lettura delle versioni nello store, l’apertura di un file dalla pagina Progetti e il caricamento dei dettagli. Una raccolta può installare tre plugin. Il servizio originale esegue tutto durante l’apertura. La modifica permette al desktop di mostrare prima il progetto e completare l’installazione in background. Per dichiarare la prova riuscita si attendono entrambi i risultati.

## Ripetere la prova

Usa una VM Windows x64 con un normale utente di test, Node 24, Git e i requisiti del [README](README.md). Lavora dalla cartella degli script, separata dalla cartella del laboratorio. Se il laboratorio è già pronto salta la preparazione. Su una VM pulita esegui una sola volta il comando seguente con una cartella inesistente.

```powershell
$lab = 'C:\MukadeLab'
.\setup.ps1 -Lab $lab
```

Per impostazione predefinita l’installazione scarica Mukade 0.1.23 e i sorgenti di riferimento in `src` con controllo degli hash; per preparare direttamente un altro archivio portatile e un checkout aggiornato passa `-MukadeZip` (con `-MukadeSha256`) e `-SourceDir`. Per preparare solo Claude Code, Codex, Pi e OpenCode usa `-CoreOnly`. Le installazioni dei client possono usare la rete. Le prove .mp non inviano prompt né richiedono crediti o chiavi dei provider.

```powershell
$lab = 'C:\MukadeLab'
$run = 'mp' + (Get-Date -Format 'yyMMddHHmmss')
.\test.ps1 -Lab $lab -Plugins -Suite 'store,opening' -Only opencode -Run $run
```

Usa un nuovo nome di esecuzione per ogni replica. Il servizio predefinito è `Mukade\mukade-plugin-cli.exe --serve`. Per confrontare la baseline con una pre-release `dev-<commit>` generata da `release.yml` su GitHub Actions, scarica ed estrai lo ZIP portatile verificandone lo SHA-256 in una cartella separata (ad esempio `$lab\Modificata\Mukade`), quindi specifica `-MpCli` con il percorso di `mukade-plugin-cli.exe` (oppure `-MukadeDir` per cambiare l’intera distribuzione). Accanto all’eseguibile servono le sue risorse, compreso `resources\factory\mukade\baseline.py`. Per una misura confrontabile usa le stesse versioni di Python, Git e client e lascia libera la VM.

```powershell
.\test.ps1 -Lab $lab -Plugins -Suite 'store,opening' -Only opencode -Run "$($run)b" -MpCli "$lab\Modificata\Mukade\mukade-plugin-cli.exe"
.\test.ps1 -Lab $lab -Plugins -Suite opening -Only hermes -Run "$($run)h" -MukadeDir "$lab\Modificata\Mukade"
```

Per eseguire solo la lettura di versioni, usa `-Plugins -Suite store`. Per più client passa ad esempio `-Only 'opencode,codex,claude_code'`. Il gruppo completo `-Plugins` include entrambe le suite con la distribuzione portatile. L’opzione `-MpCli` è riservata alle due suite .mp per evitare che altre prove usino una build diversa da quella indicata.

## Cosa viene misurato

- **store** esegue `mp-store.mjs` una sola volta. Pubblica sei plugin nello stesso repository Git locale. Misura il primo controllo, le successive verifiche, la lista e l’ispezione. Aggiorna un solo plugin dalla 0.1.0 alla 0.2.0 e verifica che gli altri cinque restino alla 0.1.0. Danneggia un archivio e lo ripristina. Verifica anche due sorgenti che passano da `current` a `behind` dopo un commit, mantenendo lo stesso file .mp. Il risultato completo contiene 18 misure e `passed: true` in `runs\mp-<run>-store\mp.json`.
- **opening** esegue `plugin-opening.mjs` su un profilo vuoto per ogni harness. Crea un file semplice e una raccolta con due sorgenti e un coordinatore. Misura `open_project` per il file nuovo, la riapertura senza modifiche e la sostituzione del file con la versione 0.2.0. Invia `defer_native` e, se il servizio risponde con `native_pending`, avvia `sync_project` e la richiesta di dettaglio in parallelo. Per la raccolta richiede tre operazioni applicate entro la fine della sincronizzazione iniziale, zero alla riapertura e tre all’aggiornamento. Verifica le versioni installate con una scansione separata. Il tempo di questa scansione di controllo è escluso dall’apertura.
- **Dettaglio** misura la richiesta `project` separatamente. Per confrontare un percorso che apre anche la scheda somma le colonne temporali di apertura e dettaglio. Le misure iniziano all’invio della richiesta al servizio usato dal desktop. Restano esclusi selezione del file, attesa nella coda della finestra, rendering e lavori AI. Una sostituzione di file già preparato non misura la creazione di una nuova versione da parte di un modello.

## Leggere una prova lunga

Da una seconda PowerShell con le stesse variabili, per la prova Hermes sopra puoi vedere la fase attiva e l’ora UTC di inizio.

```powershell
$file = "$lab\runs\pl-$($run)h-opening-hermes\opening.json"
$result = Get-Content -LiteralPath $file -Raw | ConvertFrom-Json
$result.pending
$result.steps | Format-Table action,ms,exit
```

Le righe `open.single` descrivono il file semplice e le righe `open.collection` la raccolta. I suffissi `new`, `repeat` e `update` indicano le tre fasi. Le righe `.detail`, `.sync` e `.inventory` sono richieste a parte. In modalità `deferred`, la durata prima che siano pronti sia il dettaglio sia i plugin è approssimativamente apertura + massimo tra dettaglio e sincronizzazione. In modalità `blocking` l’apertura include già l’installazione. Nella scheda reale anche il tempo in coda dipende dalle altre modifiche in corso. Per un file nuovo la prima azione aggiunge la voce all’elenco. Il dettaglio è una misura ulteriore. I file registrano gli hash SHA-256 del servizio e della parte Python che controlla gli aggiornamenti. Il campo `pending` elenca le richieste in corso. Lo script attende al massimo 1.200 secondi per singola apertura o sincronizzazione, 180 per le altre richieste e 15 per l’avvio del servizio. Una singola installazione Hermes nella build modificata ha un limite di 300 secondi. Una raccolta ne può richiedere più di una. I client possono raggiungere prima i propri limiti. Un errore nativo o un inventario incompleto impedisce di considerare superata l’apertura.

Per ricostruire il riepilogo della prima prova senza riaprire i file usa le stesse opzioni. Il comando produce `plugins.json`, `plugins.csv` e `commands.csv` in `runs\pl-<run>`. Confronta le azioni omonime tra esecuzioni. Non confrontare una lista già caricata con la prima apertura di una raccolta.

```powershell
.\test.ps1 -Lab $lab -Plugins -Suite 'store,opening' -Only opencode -Run $run -Collect
```

## Dal clic alla scheda in WebView2

Questa prova aggiuntiva richiede una distribuzione con l’apertura differita dei progetti (ad esempio una pre-release `dev-<commit>` passata con `--mukade-dir`, oppure installata in un laboratorio dedicato), le risorse corrispondenti e un client installato. Se la distribuzione include già la nuova interfaccia ometti `--frontend`. Altrimenti carica solo una build attendibile del progetto nel profilo isolato di prova come descritto nel README. Usa un nome nuovo con prefisso `pl-` e un solo client alla volta.

```powershell
$lab = 'C:\MukadeLab'
$build = "$lab\Modificata\Mukade"
$run = 'pl-ui' + (Get-Date -Format 'yyMMddHHmmss')
node project-window.mjs --lab $lab --mukade-dir $build --run $run --only claude_code
Get-Content "$lab\runs\$run\project-window.json" -Raw | ConvertFrom-Json
```

Per ripetere su Hermes scegli `--only hermes` con un nuovo nome. Il test registra una raccolta senza installarla, verifica che il profilo sia vuoto e apre dal vero elenco Progetti. Misura il tempo dal clic fino alla comparsa della versione nella scheda e controlla che la sincronizzazione sia indicata mentre è in corso. Alla fine di ogni passaggio chiede al client l’inventario e richiede tre plugin gestiti della versione attesa. La seconda apertura avviene dopo aver sostituito il file. I tempi `visibleMs` e `completedMs` hanno la stessa origine. Il tempo di controllo esterno dell’inventario è escluso da entrambi. La selezione di un file nella finestra di Windows non rientra nella misura. Se la sincronizzazione termina prima che lo script riesca a osservare il messaggio, la prova non può dimostrare la sovrapposizione e la segnala come errore.
