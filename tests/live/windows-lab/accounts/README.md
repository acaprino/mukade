# Mukade su Windows · test ripetibili

Eseguire da PowerShell in una VM Windows x64 dedicata, con desktop sbloccato, rete, Git, Node.js 24 con npm, WebView2, tar e curl. Serve anche uv per Hermes e Antigravity. I comandi assumono di essere nella cartella degli script. Chiudere le altre finestre di Mukade e non usare la VM durante le misure.

## Installazione

Scegliere una cartella nuova, corta e fuori dal checkout. Per impostazione predefinita `setup.ps1` scarica Mukade 0.1.23 e i sorgenti di riferimento verificandone gli SHA-256, legge le versioni bloccate dei client da `lab-harnesses.json` e usa le procedure di installazione dei singoli prodotti; accetta inoltre `-MukadeZip`, `-MukadeSha256` e `-SourceDir` per preparare direttamente una pre-release `dev-<commit>` e i sorgenti correnti (mentre `test.ps1` accetta `-MukadeDir` per provare un'altra cartella portatile senza toccare `$lab\Mukade`). Le dipendenze indirette npm possono variare. Se un download cambia, verificare versione e provenienza prima di aggiornare gli hash.

```powershell
$lab = 'C:\MukadeLab'
.\setup.ps1 -Lab $lab -DesktopClients
```

Con `-DesktopClients` vengono installati anche VS Code portatile, Copilot e Antigravity IDE. Quest'ultimo usa un installer per l'utente di Windows. Senza questa opzione si installano solo le CLI. Con `-CoreOnly` si installano Claude Code, Codex, OpenCode e Pi. Usare lo stesso parametro in test.ps1. I client possono usare dati di sistema oltre alle cartelle di prova. Per la pulizia è preferibile ripristinare lo snapshot della VM.

## Connettore e inferenza locale

Segui il [playbook del connettore](CONNECTOR-WINDOWS.md) per la matrice HTTP, il registro models.dev, le sei CLI locali e due modelli GGUF. Il comando `test.ps1 -Connector` ha profili dedicati e non richiede credenziali dei provider.

## Plugin e archivi .mp

Per misurare apertura, riapertura e sostituzione con una nuova versione segui il [playbook dei plugin](PLAYBOOK.md) e la [guida .mp](MP-WINDOWS.md). Esegui `test.ps1 -Plugins` per l’intero gruppo oppure filtra le suite e i client. Le prove degli archivi usano il servizio plugin su Windows e dati di prova locali. Le prove con account e richieste ai modelli sono separate.

## Verificare le correzioni

Per il confronto dei tempi delle cartelle usa due copie fidate del file `apps/desktop/src/tree.ts` con Node 24 su Windows.

```powershell
node folder-timing.mjs .\prima.ts .\dopo.ts
```

Per misurare anche il clic con il nuovo JavaScript, usa una build Vite fidata dello stesso progetto nella VM di prova. Il parametro opzionale `--frontend` è disponibile per la prova con `--folders` e per `project-window.mjs`. Carica i file JavaScript temporaneamente nella finestra WebView2 del portatile. La shell nativa, il CSS e il modello di ricerca rimangono quelli della distribuzione installata. L’hash del modulo principale viene scritto nel risultato. Non usare contenuti di terzi perché il codice ha accesso alle API locali dell’applicazione.

```powershell
node desktop.mjs --lab $lab --run dopo01 --folders 2000 --frontend 'C:\build\apps\desktop\dist'
```

Per cronometrare separatamente la lettura del profilo Pi, riusa la raccolta sintetica creata sopra. Fornisci due versioni di `mukade.exe` compilate con le stesse opzioni. Lo script alterna le build, confronta tutte le righe in ordine e salva sei misure in `runs\dopo01\list-pi-2000.json`.

```powershell
node list-pi.mjs --lab $lab --run dopo01 --folders 2000 --before 'C:\prima\mukade.exe' --after 'C:\dopo\mukade.exe'
```

## Prova di lentezza senza account

Questa parte funziona anche con la sola distribuzione portatile estratta in `$lab\Mukade`. Crea sessioni Pi sintetiche in raccolte nuove e lascia intatto il profilo di Pi. Apre mukade-ui.exe con WebView2, seleziona tre righe diverse e salva un PNG e un JSON per raccolta in `runs\perf`. I tempi partono subito prima dell'invio del clic e terminano quando la riga risulta selezionata e, separatamente, al secondo fotogramma. Il primo elenco CLI viene misurato prima di aprire la finestra.

```powershell
foreach ($n in 10,250,500,1000,2000) {
    node desktop.mjs --lab $lab --run perf --folders $n
    if ($LASTEXITCODE) { throw "Errore con $n cartelle" }
}
```

## Conversazioni reali con OpenRouter

Le richieste usano un account esistente e possono consumare credito. Fornire la chiave tramite la variabile di processo OPENROUTER_API_KEY usando il proprio gestore di segreti. Non scriverla nel comando, nei file, nei log o nel repository. La prova principale usa Claude Haiku 4.5 in Claude Code e GPT-4.1 mini negli altri client. Il nome DeepSeek Harness indica il client.

```powershell
.\test.ps1 -Lab $lab -Run qa -Live -Transfers -AllStores -Rounds 3
```

- Senza `-Live` si rileggono le sessioni già create in quel profilo. `-Transfers` aggiunge due richieste per la ripresa. `-AllStores` include i tre archivi di esempio, in cartelle vuote. Senza questa opzione la suite verifica le sei CLI.
- `guarded.mjs` tiene la chiave nel processo padre. Su 127.0.0.1 porta 19562 accetta al massimo 15 richieste per avvio con le stringhe di prova, rimuove le definizioni degli strumenti, limita l'output a 100 token e rifiuta le richieste di strumenti nelle risposte. Eseguire in una VM a utente singolo. Ogni cliente può fare altre richieste, ad esempio per il titolo. Le risposte vengono inoltrate dopo averle ricevute in memoria. I tempi di ask comprendono client, rete e modello.
- `live.mjs` chiede la somma delle colonne numeriche in una riga CSV, controlla il valore 107, cerca lo stesso ID in list e verifica il codice di prova e la risposta in dump. `--live` senza bridge passa la chiave OpenRouter al client. Per tenere la chiave fuori dai client usare guarded.mjs.
- `check.mjs` verifica gli eseguibili, gli archivi e le copie in `transfers`. Ogni hop crea una nuova sessione. La ripresa usa l'ultimo ID trasferito. I profili reali e i campioni locali sono identificati separatamente. La prova dell'IDE usa un campione dello schema condiviso con la CLI.
- `desktop.mjs` misura selezione, Conversation e Raw. Usa il protocollo di debug WebView2 su 127.0.0.1 porta 19561. Il ritardo di osservazione può variare in base al carico. Rileva le attività lunghe, senza misurare il tempo di risposta di un modello.
- `guarded.mjs` fornisce il filtro locale autonomo sulla VM; i tempi di `ask` dipendono anche dalla latenza di rete della VM verso OpenRouter.

## Riprodurre i casi limite

Eseguire dopo la preparazione del profilo qa. Il primo test Codex torna con errore quando la sessione importata manca di informazioni sugli agenti. Il secondo verifica il rifiuto del cambio di provider. Il terzo conserva il provider originario e usa la sandbox in sola lettura. Il codice casuale da recuperare compare solo nel messaggio trasferito.

```powershell
node guarded.mjs --lab $lab --run qa --live --resume --only codex
node guarded.mjs --lab $lab --run qa --live --resume --only codex --codex-switch
node guarded.mjs --lab $lab --run qa --live --resume --only codex --codex-readonly
node guarded.mjs --lab $lab --run qa --live --resume --only claude_code
node guarded.mjs --lab $lab --run qa --live --only hermes --oneshot
node guarded.mjs --lab $lab --run qa --live --only hermes
```

Con `--oneshot` Hermes può rispondere correttamente e rimanere nascosto nell'elenco normale. Il test restituisce errore e verifica anche list --children. Il percorso predefinito passa --source cli. Per verificare la disponibilità gratuita di un modello OpenCode senza OpenRouter si può usare il comando seguente. La quota e il catalogo dipendono dal servizio.

```powershell
node live.mjs --lab $lab --run zen --native --only opencode --zen opencode/nemotron-3.5-lightning-free
```

## Accessi diretti e piani gratuiti

Usare un nome dedicato per ogni prova. Eseguire i comandi su una VM pulita. Il profilo di prova isola le cartelle dei client e le variabili d'ambiente. Alcuni client possono comunque consultare l'archivio credenziali di Windows. Le credenziali salvate dai programmi rimangono nella VM. Il kit non salva password, codici di accesso o output dei comandi di login.

### Controllo senza credenziali

Su un nuovo profilo i due comandi seguenti possono terminare con codice 1. È l'esito atteso se manca l'accesso. Il primo salva in status.json i soli dati di stato riconosciuti per Codex, Claude Code e Antigravity. Il secondo esegue la domanda di prova e salva gli esiti in live.jsonl. Un errore di accesso non dimostra l'assenza di un piano gratuito.

```powershell
node account-status.mjs --lab $lab --run untouched
node live.mjs --lab $lab --run untouched --native --only claude_code,codex,pi,deepseek_harness,hermes
```

### Prova con un account

Completare un accesso per volta sul sito ufficiale attraverso il browser della VM. Per esempio, con un account ChatGPT Free scegliere l'accesso ChatGPT nel flusso di Codex. Controllare il piano nell'interfaccia del servizio quando lo stato della CLI riporta `unknown`. Prima di inviare la domanda, verificare che il modello selezionato sia incluso nel piano desiderato e che non sia attiva alcuna fatturazione a consumo.

```powershell
node login.mjs --lab $lab --run chatgpt --only codex
node account-status.mjs --lab $lab --run chatgpt --only codex
if ($LASTEXITCODE) { throw 'Accesso a Codex da completare' }
node live.mjs --lab $lab --run chatgpt --native --only codex
```

Ripetere la sequenza con `--run google --only antigravity` oppure `--run anthropic --only claude_code` se abilitato. Una Gmail verificata può servire per gli accessi separati. La registrazione a Claude Free da sola non garantisce l'accesso a Claude Code. Consultare [i requisiti di Claude Code](https://code.claude.com/docs/en/quickstart) e [i piani Codex](https://developers.openai.com/codex/pricing/).

Per Pi, Hermes e OpenCode usare `login.mjs` e `live.mjs` con lo stesso nome di esecuzione e il relativo ID. In Pi digitare `/login` e poi `/quit`. Hermes apre `hermes model` e OpenCode apre `opencode auth login opencode --standalone` per evitare conflitti con il servizio in background. Scegliere OpenCode account e approvare il dispositivo nel browser. Controllare il piano in Console. Il comando `node account-status.mjs --lab $lab --run zenfree --only opencode` verifica il collegamento OAuth per il profilo zenfree senza fare richieste al modello. Per la prova con account, riutilizzare quel profilo nel comando Zen al posto di zen. Se il servizio segnala il limite, controllare Usage prima di riprovare. Verificare nel client il provider e il modello predefiniti. Un accesso al provider del modello vale solo per quel provider. DeepSeek Harness in configurazione predefinita richiede credenziali API DeepSeek. Il [listino API](https://api-docs.deepseek.com/quick_start/pricing) è distinto dalla chat web.

In `live.jsonl`, `mode: native` indica che il kit ha lasciato al client la scelta delle credenziali. Per dimostrare un piano gratuito servono anche il riscontro del piano nel servizio e la verifica della risposta nella stessa sessione. I risultati `mode: openrouter` e `mode: zen` sono separati.

Antigravity CLI non offre la stessa opzione --no-tools. Eseguire la prova solo in un profilo vuoto e sacrificabile. Mukade tratta Antigravity IDE e VS Code Copilot come origini di sola lettura. Con una conversazione IDE generata nell'account Windows di prova, usare `& "$lab\Mukade\mukade.exe" list antigravity_ide --root "$env:USERPROFILE\.gemini\antigravity"` per controllare la presenza dell'ID.

## VS Code Copilot con un modello esterno

```powershell
node guarded.mjs --lab $lab --run realvs --live --copilot
```

1. Nella finestra VS Code scegliere di continuare senza accesso. Aprire Chat, Add Models, Custom Endpoint. Creare il gruppo Mukade Lab. Come chiave locale usare il segnaposto `qa-local-only` e scegliere Chat Completions.
2. Nell'editor di chatLanguageModels.json sostituire l'oggetto nella lista models con il contenuto di `runs\realvs\model.json`. Conservare il riferimento alla chiave gestito da VS Code. Salvare e chiudere l'editor.
3. In una nuova chat selezionare QA GPT e incollare il contenuto di `runs\realvs\question.txt`. Il programma attende fino a otto minuti. Verifica sia la cronologia letta da Mukade sia gli eventi di Copilot salvati nel profilo. `native-only` indica una risposta nell'archivio nativo assente in Mukade.
4. Si può ripetere la verifica senza rete sostituendo il codice di esempio con le otto cifre esadecimali della domanda.

```powershell
node copilot.mjs --lab $lab --run realvs --verify 80aaab28
```

## Risultati

Ogni profilo ha una cartella `runs\<nome>`. Consultare live.jsonl per i tentativi, checks.json per archivi e trasferimenti, roundN.json e le schermate per il desktop. Un codice di uscita 1 indica una prova fallita. Un esito nullo indica che la richiesta al modello è stata saltata. Scegliere un nome nuovo per conservare i risultati precedenti. I dati dei client e le schermate possono contenere materiale privato. Condividere solo i risultati verificati, mai l'intera cartella della VM.

## Verifica delle due app con accesso nativo

Questi due comandi aprono i client in profili di prova separati. Eseguirli uno alla volta. Completare l'accesso nell'interfaccia ufficiale. Inserire in una nuova chat la domanda che lo script mostra e salva in question.txt. Il codice controlla la rilettura della chat per otto minuti. Il percorso dell'IDE dipende anche dalla cartella home riconosciuta da Google nella VM.

```powershell
node copilot.mjs --lab $lab --native --only vscode_copilot --run github
node copilot.mjs --lab $lab --native --only antigravity_ide --run googleide
```

## Copie nelle 30 direzioni

Dopo la prova reale delle sei CLI, eseguire il comando seguente con lo stesso profilo.

```powershell
node matrix.mjs --lab $lab --run qa
```

Per ripetere solo i sei trasferimenti in cui mancava un titolo, usa le sessioni di prova già presenti nel laboratorio con la CLI corretta. Il controllo salva `matrix-titles.json`, fallisce anche se manca il titolo e non chiama un modello. Quando manca un nome esplicito, il nuovo titolo può contenere l’inizio della prima domanda. In Codex l’indice resta intatto se è bloccato o contiene una riga incompleta in coda.

```powershell
node matrix.mjs --lab $lab --run qa --titles
```

Per ogni origine lo script sceglie una conversazione leggibile che contiene il codice di prova e 107. Scrive una copia verso ciascuna delle altre cinque destinazioni in una cartella nuova. OpenCode usa un solo database di destinazione per esecuzione e il progetto creato dalla sua CLI. Lo script cerca l'ID restituito da hop, poi legge i messaggi con dump. Salva il riepilogo in matrix.json e i dettagli, inclusi i manifesti, sotto matrix-<identificativo>. Il titolo viene annotato a parte. Il test di copia non richiede una nuova risposta al modello. Per un sottoinsieme usare per esempio --only claude_code,codex,pi.

## Diagnosi di OpenCode senza chiamare il modello

Con Node 24, eseguire il comando sul profilo di test interessato. Sostituire `zenfree` con `zen` per confrontare il profilo senza accesso.

```powershell
node opencode-errors.mjs --lab $lab --run zenfree
```

Lo script legge il database SQLite di OpenCode 2.4.2 in sola lettura. Scrive `opencode-errors.json` nel profilo di prova. Per le domande di test esporta le risposte di errore dell'assistente, senza duplicarle per gli eventi idle. I contatori provengono dalla sessione intera. Un eventuale retryAfterMs è l'attesa suggerita in millisecondi, senza garanzia di sblocco. Lo script non effettua tentativi automatici.

Nella Console confrontare Usage, Logs → Requests e Logs → Errors. Confrontare anche il modello e l'ID di sessione nel dettaglio delle richieste. Una singola domanda della CLI può generare più richieste HTTP. I contatori a zero nella pagina Usage sono compatibili con richieste respinte o annullate. Non sommare le righe del registro HTTP alle sessioni.

## Installazione e manutenzione dei plugin

Per provare i plugin senza consumare token, segui [il playbook](PLAYBOOK.md). In una VM preparata usa `test.ps1 -Lab $lab -Run prova01 -Plugins`. Il playbook fornisce i filtri per harness e suite, i controlli manuali e la lettura delle prove incomplete.
