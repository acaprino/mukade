# Mukade su Windows · connettore, modelli e registro

## Cosa passa davvero per il connettore

* `mukade ask <harness>` avvia il programma installato. Il client può trasformare il prompt, aggiungere istruzioni o fare una seconda richiesta per il titolo. La prova controlla il contenuto ricevuto dal server e rilegge la sessione con `list` e `dump`.
* `mukade ask remote` è un client HTTP. Anche un server sulla stessa macchina può essere la destinazione. Gli adattatori hanno URL, campi, autenticazione e formati di risposta differenti.
* `mukade chat remote` usa il profilo per far partecipare il modello a una stanza. La prova invia un evento indirizzato, aspetta la risposta e verifica la consegna nella stanza.
* La matrice HTTP simula le risposte dei provider su 127.0.0.1. Le prove Qwen e SmolLM2 eseguono realmente i pesi su CPU. La riuscita con il simulatore non certifica la compatibilità con un servizio esterno autenticato, le sue quote o la qualità di un modello.

## Preparazione

Usa la VM dedicata e le dipendenze del [README](README.md). Apri PowerShell nella cartella degli script. In un laboratorio già preparato salta `setup.ps1`. I test dei modelli richiedono anche curl, spazio per gli archivi e almeno 2 GB liberi oltre alle installazioni. Il download iniziale e la verifica SHA-256 precedono la misura. Usa una cartella fuori da un progetto Git per i dati della chat e un nome nuovo per ogni prova. Chiudi le altre istanze e lascia la macchina senza compilazioni in corso per confrontare i tempi.

```powershell
$lab = 'C:\MukadeLab'
.\setup.ps1 -Lab $lab
.\test.ps1 -Lab $lab -Run giro01 -Connector
```

Per impostazione predefinita esegue HTTP, sei harness e il controllo di avvio della chat. Con `-CoreOnly` seleziona Claude Code, Codex, OpenCode e Pi. L'esecuzione continua dopo un errore di suite e restituisce un errore finale con i nomi delle suite fallite. Non combinare con `-Live` o `-Plugins`. Le credenziali del profilo personale non sono necessarie. I client nativi possono contattare i propri servizi di aggiornamento. Su una VM priva di accesso esterno prepara prima tutte le dipendenze e il catalogo.

## Matrice HTTP e catalogo

```powershell
$catalog = Join-Path $lab 'catalog-conn.json'
curl.exe -fsSL --max-time 60 --max-filesize 30000000 https://models.dev/api.json -o $catalog
if ($LASTEXITCODE) { throw 'Download catalogo fallito' }
Get-FileHash $catalog
.\test.ps1 -Lab $lab -Run base01 -Connector -ConnectorSuite http -Catalog $catalog
.\test.ps1 -Lab $lab -Run prova01 -Connector -ConnectorSuite http -Catalog $catalog -ConnectorExe 'C:\build-di-prova\mukade.exe'
```

Il download del catalogo pubblico è facoltativo. Per confronti affidabili conserva lo stesso file su disco. Gli script riportano l'hash del catalogo, dell'eseguibile e del programma `mukade-chat.exe` affiancato, quando presente. Per la CLI portatile metti il programma della chat della build da provare accanto alla copia di `mukade.exe`. Il parametro `-ConnectorExe` seleziona la CLI per tutte le suite del connettore (oppure usa `-MukadeDir` per puntare a un'intera cartella portatile estratta). La cartella standard della VM resta intatta. Per evitare sincronizzazioni automatiche viene usato `MUKADE_MODELS_SYNC=off`. Le importazioni e le inferenze dei profili di prova puntano solo al server di test. Lo snapshot pubblico viene letto localmente per sincronizzazione e ispezione.

Senza file pubblico si eseguono 413 casi sulla versione 0.1.23. Lo snapshot con cinque provider da ispezionare porta il totale a 419. La matrice parte da `endpoints protocols`. Se il numero cambia, verificare i nuovi protocolli prima di aggiornare le aspettative. Per ripetere da Linux basta Node 24 e un eseguibile costruito con il supporto per i modelli remoti.

```sh
node connector.mjs --exe /path/to/mukade --out /tmp/conn-giro01
```

| Area | Controllo |
| --- | --- |
| Adattatori | 42 nomi e due percorsi aggiuntivi per Vertex Claude e OpenCode Go MiniMax. Rotta, verbo, header, ruolo, testo utente, formato della risposta e limite di uscita. Baidu e Z.ai rifiutano un indirizzo personalizzato. |
| Modelli | Elenco remoto per protocollo. Vertex e Bedrock API non espongono la lista su questi endpoint. Pagine successive, cursori ripetuti, 10 pagine, 10.000 modelli, risposta oltre 16 MiB, metadati e chiave sintetica. |
| Profili | Salvataggio, duplicati, sostituzione, cancellazione, variabili mancanti, override, consumo al netto della cache, conflitti tra campi, vecchio profilo e riparazione. Vault temporaneo con dati sintetici, sostituzione e rimozione. |
| Formati | Argomento, stdin, file con percorso Unicode, BOM, CRLF, emoji, arabo, CJK, accenti composti, CSV, JSON, Markdown, virgolette, trattini, tabulazioni, NUL e UTF-8 errato. Confronto esatto dopo il trasporto. |
| Dimensioni | Da 1 byte a 4 MiB per richiesta e risposta. Sistema da oltre 256 KiB. Risposta multibyte divisa tra blocchi, troncamento, contenuto vuoto, HTML, JSON incompleto e ragionamento senza risposta. |
| Schema e opzioni | Schema nativo, modalità auto, strict, tool, json e prompt. Verifica del corpo effettivo, dei rifiuti previsti e dei livelli di ragionamento. I due casi marcati `limitation` segnalano i limiti della validazione locale. |
| MCP | Gemini Interactions con istruzioni native e anteposte. Il secondo invio deve contenere istruzioni, domanda e risultato dello strumento. Un solo uso dello strumento e conservazione disattivata. |
| Registro | Primo avvio offline, ETag e 304, documento corrotto, consenso all'URL, identificativo con slash, scelta della modalità, 5.000 varianti aggiuntive, divergenza e ripristino senza modificare il profilo. |
| Errori e carico | Redirect e 13 codici HTTP di errore, timeout a 1 s e senza limite, ripresa, conteggio degli invii. 12, 32 e 48 processi distribuiti rispettivamente su 1, 4 e 8 esecuzioni concorrenti. Ogni risposta deve corrispondere al proprio contenuto. |

I tempi comprendono l'avvio dei processi. I percentili usano il rango arrotondato verso l'alto. Ogni chiamata ha una risposta locale con un ritardo programmato da 0 a 12 ms nella prova di concorrenza. I tempi dipendono anche da CPU, antivirus, compilazioni e profilo della build. Ripetere almeno tre volte a macchina libera per stabilire una soglia di regressione.

## Avvio della chat in uno script

```powershell
.\test.ps1 -Lab $lab -Run avvio01 -Connector -ConnectorSuite start
.\test.ps1 -Lab $lab -Run avvio02 -Connector -ConnectorSuite start -ConnectorExe 'C:\build-di-prova\mukade.exe'
```

La prova ripete tre avvii di `mukade-chat.exe` e tre di `mukade.exe` con cartelle isolate. Misura l'uscita del processo e la chiusura dei flussi catturati. Il servizio deve restare attivo e i flussi devono chiudersi prima dello stop. Il controllo attende fino a 1,8 s dopo l'uscita e poi ferma solo la propria istanza. Se `closedBeforeStop` è falso, il tempo di chiusura dipende dal comando di arresto. La release 0.1.23 ha riprodotto questo problema nel percorso con la CLI portatile. Eseguire la prova anche con una coppia di eseguibili separati dopo una modifica alla gestione dei processi.

## CLI installate e ripresa

```powershell
.\test.ps1 -Lab $lab -Run tutte01 -Connector -ConnectorSuite harness
.\test.ps1 -Lab $lab -Run due01 -Connector -ConnectorSuite harness -Only claude_code,opencode
node connector-hermes.mjs --lab $lab --run conn-diagnosi01 --only hermes
```

Le sei CLI sono Claude Code, Codex, OpenCode, Pi, DeepSeek Harness e Hermes. Per ogni client verifica la prima domanda, la continuazione nella stessa sessione e una nuova conversazione con circa 34 KiB di prompt più 3,6 KiB di sistema. Per la continuazione controlla anche la presenza del turno precedente sul server. L'asserzione sui testi delle CLI verifica che il testo sia contenuto per intero in un campo dopo la normalizzazione CRLF. Le CLI possono aggiungere testo. Per identificare l'invio principale si usa anche il contenuto del sistema o del turno precedente. I titoli automatici vengono distinti. Lo stub Anthropic assegna un identificativo nuovo a ogni messaggio.

Controlla `beforeRequestMs` per il tempo fino alla richiesta primaria, `ms` per l'intero processo e `stored` per lettura e conteggio dei messaggi. La diagnostica di Hermes cronometra separatamente i sette comandi di sola lettura usati da `--no-tools`. Non sommare questi tempi a quello di `ask`, che già li comprende. `--oneshot` è una variante facoltativa dello script diretto di Hermes. Può non produrre una sessione visibile. Per il ciclo completo il playbook usa `--source cli`. Il conteggio degli strumenti osservato vale per la richiesta misurata. Per Codex la garanzia dichiarata da Mukade è parziale.

Antigravity CLI non ha in questa procedura una destinazione locale verificata. Antigravity IDE e VS Code Copilot sono sorgenti di sessioni. Nessuno dei tre è contato come chat locale verificata.

## Modelli veri su CPU

```powershell
.\local-model.ps1 -Lab $lab -Model qwen -PrepareOnly
.\local-model.ps1 -Lab $lab -Model smol -PrepareOnly
.\test.ps1 -Lab $lab -Run cpu01 -Connector -ConnectorSuite qwen,smol
.\test.ps1 -Lab $lab -Run tutto02 -Connector -ConnectorSuite http,harness,start,qwen,smol -Catalog $catalog
```

Le revisioni e gli hash sono fissati in `local-model.ps1`. Il server llama.cpp b13735 ascolta su 127.0.0.1, usa tre thread, un solo slot, finestra da 4096 token, temperatura zero e seed 41. Un processo viene chiuso al termine della propria prova. Per cambiare porta usa `local-model.ps1 -Lab $lab -Model qwen -Port 19746 -CheckRun conn-porta01`. Lo script controlla che la porta sia libera e che l’identità restituita coincida con quella richiesta. Il wrapper usa le porte 19746 e 19747. I modelli quantizzati Q4_K_M sono Qwen2.5 0.5B Instruct e SmolLM2 135M Instruct.

Il profilo limita l'uscita a 48 token. Le prove comprendono richiesta breve, sistema, Unicode, 1.024 e 3.072 ripetizioni, uscita da un token, schema, 5.200 ripetizioni oltre la finestra, ripresa, stanza di chat e Pi. Le ripetizioni non sono un conteggio di token. La sonda legge la stessa risposta restituita a Mukade e salva solo misure. Confronta `wire.serverMs` con `ms`, `wire.serverBytes` con `textBytes`, `wire.blank` con `kind` e `exactLime` con il risultato atteso. Il tempo esterno al server include anche il processo, il trasporto e la sonda. Un testo non vuoto conta per il trasporto e può essere semanticamente errato. HTTP 200 con testo vuoto fa fallire la prova. Un rifiuto per finestra superata è atteso solo se proviene dal server con la causa prevista. La stanza usa un partecipante di prova registrato come Pi per inviare un messaggio al modello. La chiamata `pi-local` usa invece il programma Pi installato.

## Risultati e ripetizione

* HTTP scrive `runs\conn-<Run>-http\connector.json`. Le righe di rifiuto atteso possono avere codice diverso da zero. `passed` esclude sia i difetti sia i limiti noti. Controlla sempre anche `limits`. Il processo termina con errore se `failed` è positivo.
* La prova di avvio scrive `runs\conn-<Run>-start\launch.json`. Le CLI scrivono `runs\conn-<Run>-harness\connector-harness.json`. L'inferenza scrive `inference.json` nella cartella con suffisso `-qwen` o `-smol`. La diagnostica separata di Hermes scrive `preflight.json`.
* Verifica che il campo `ended` sia presente. Un'interruzione può lasciare un documento parziale. Per indagare ripeti con un nome nuovo e lo stesso eseguibile. Conserva gli hash, le versioni e il carico della VM. Non condividere la cartella intera, che può contenere archivi di sessione, log e profili.
* Quando confronti una prima esecuzione con le ripetizioni eseguite dopo una correzione, non sommare le ripetizioni per aumentare il totale dei casi.

## Riepilogo senza ripetere le chiamate

```powershell
node connector-report.mjs --lab $lab --run tutto02 --suites http,harness,start,qwen,smol --out "$lab\report-tutto02"
```

Per l'esecuzione di base ometti `--suites`. Il comando legge solo i file di risultato delle suite, scrive `summary.json` e `checks.csv` in una cartella nuova e segnala eventuali prove fallite anche dopo aver scritto i file. `qualityMisses` conta separatamente i casi in cui il modello non ha restituito la parola attesa. Lo stesso caso può anche essere un errore di trasporto. Le osservazioni sulla qualità non entrano nel conteggio delle asserzioni di trasporto.

Per verificare una build aggiornata di `develop` senza compilare sulla macchina locale, avvia o scarica una pre-release `dev-<commit>` prodotta da `.github/workflows/release.yml` (`gh release download dev-<commit>`), controllane lo SHA-256 rispetto al digest dell'asset ed estrai lo ZIP portatile in una cartella separata mantenendo `mukade-chat.exe` accanto a `mukade.exe` (necessario per riprodurre la delega tra processi nella CLI portatile). Passa quindi la cartella con `-MukadeDir` oppure l'eseguibile con `-ConnectorExe`: nessun file installato in `$lab\Mukade` viene sostituito automaticamente.
