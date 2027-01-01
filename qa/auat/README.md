# Mukade | Playbook Gherkin per UX e interfaccia

Questa guida raccoglie **543 casi in italiano**. I 290 scenari e schemi sono organizzati in 32 file. Ogni riga di `Esempi` vale una prova indipendente. I nomi dei comandi e i messaggi in inglese corrispondono all'interfaccia. Il punto di riferimento per Windows è la release portatile **v0.1.24**. Per l'anteprima si usa il sorgente del checkout in prova.

## Parti dalla finestra

1. Apri **Mukade → Sessions**. Seleziona un titolo in elenco e segui [il primo percorso](playbook/sessioni.feature) da Overview a Conversation. Con [il secondo](playbook/lettore.feature) cambia scheda, cerca una frase, cambia sessione e verifica quale contenuto sparisce. Ripeti il passaggio su [un archivio del client](manuale/sessioni.feature) e confronta gli identificatori.
2. Scegli una schermata nella mappa. Riparti dal suo **Contesto** per ogni esempio. Osserva il comportamento del controllo prima dell'azione, al clic, dopo la risposta e al rientro. Prova il percorso con mouse e poi con tastiera, anche con una finestra stretta. Registra se un blocco impedisce di raggiungere i passi seguenti.
3. Per i 48 comandi di Mukade usa [la palette, i comandi contestuali e i nove stati di esclusione](manuale/comandi-ui.feature) e [le sette scorciatoie per harness](anteprima/avvio-rapido.feature). La verifica del checkout confronta ogni ID con la tabella in [keys.ts](../../apps/desktop/src/keys.ts). Input, selettori nativi, menu e componenti della shell hanno casi specifici nelle altre sezioni.
4. Per il difetto segnalato vai in **Harnesses → All copies → Hermes Agent → Uninstall…**. Verifica prima [annullamento, applicazione e recupero su Windows](manuale/harness.feature) con M-754–756. Nel paragrafo «Hermes sul posto» trovi come raccogliere le prove. Il piano della v0.1.24 pubblicata può riprodurre il problema. La verifica della correzione richiede un eseguibile ricavato dai sorgenti corretti.

## Mappa delle funzioni

Ogni collegamento porta al Gherkin originale con precondizioni, azioni, risultati osservabili e valori degli esempi. Le colonne raggruppano i casi per ambiente di esecuzione.

| Area e rischio | Finestra AUAT | Anteprima aggiuntiva | Laboratorio |
| --- | --- | --- | --- |
| Avvio, versione, tema, ripristino, accessibilità, dimensioni e guasti | [001–003](playbook/finestra.feature), [201](playbook/macchina.feature) | [550–553](anteprima/ambiente.feature) | [600–612](manuale/finestra.feature) |
| Tastiera, focus, palette, preferenze, guida, ricerca globale | [010–016](playbook/comandi.feature), [020–022](playbook/indice.feature) | [551–552](anteprima/ambiente.feature) | [620–631](manuale/ricerca.feature) |
| Sessions, scansione, filtri, gerarchia, lettore, ricerca e Raw | [101–103](playbook/sessioni.feature), [110–120](playbook/lettore.feature) | [530–539](anteprima/continuita.feature) | [640–654](manuale/sessioni.feature) |
| Ask, testo da inviare, consenso, limiti e riservatezza | [112](playbook/lettore.feature) | [535](anteprima/continuita.feature) | [660–669](manuale/ask.feature) |
| Hop, importazione, esportazione, ripresa, piano e integrità | [130–132](playbook/trasferimento.feature) | [530–536](anteprima/continuita.feature) | [680–694](manuale/trasferimenti.feature) |
| Servizio Chat, sala, membri, invio, bozze, errori e cancellazione | [320](playbook/servizio.feature) | [500–510](anteprima/chat.feature), [550](anteprima/ambiente.feature) | [700–714](manuale/sala.feature) |
| Hermes Agent di sistema, conservazione del profilo e piano superato | — | [570–573 con Vago reale](integrazione/hermes.feature) | [754–756](manuale/harness.feature) |
| Agenti, incarichi, permessi, attesa, controllo e Replay | — | [Chat](anteprima/chat.feature) | [720–730](manuale/swarm.feature) |
| Harnesses, Vago, copie portatili, manutenzione e rimozione | [300–302](playbook/inventario.feature) | [552–554](anteprima/ambiente.feature) | [740–756](manuale/harness.feature) |
| Avvio rapido, cartelle recenti, permessi, profilo e terminale | [303](playbook/inventario.feature) | [580–587](anteprima/avvio-rapido.feature) | [757–758](manuale/harness.feature), [860–861 e 865](manuale/comandi-ui.feature) |
| Plugins, Library, sorgenti, profili, installazione e conflitti | [400–402](playbook/registro.feature), [405–409](playbook/plugins.feature) | [555](anteprima/ambiente.feature), [560](anteprima/sincronizzazione.feature) | [760–779](manuale/libreria.feature) |
| Workflows, istruzioni native, regole, strumenti e MCP | [402](playbook/registro.feature) | [561](anteprima/sincronizzazione.feature) | [780–791](manuale/workflow.feature) |
| Projects, budget, apertura, versioni, file .mp e pubblicazione simulata | [404](playbook/registro.feature), [410–412](playbook/nuovo-progetto.feature) | — | [800–815](manuale/progetti.feature) |
| Impostazioni AI, simulazione, adattamento, armonizzazione e cronologia | [404](playbook/registro.feature) | — | [820–839](manuale/sintesi.feature) |
| Sincronizzazione, piani superati, ripristino, area di notifica e Activity | [403](playbook/registro.feature), [408–409](playbook/plugins.feature) | [560–561](anteprima/sincronizzazione.feature) | [840–855](manuale/sincronizzazione.feature) |

## Ambienti e conteggi

| Percorso | Scenari e schemi | Casi | Come verificarli |
| --- | ---: | ---: | --- |
| [playbook](playbook/) | 49 | 69 | Passi per AUAT sulla finestra Windows. Il sottoinsieme `@comune` di 61 casi gira anche in Chromium |
| [anteprima](anteprima/) | 37 | 57 | Passi per Chromium e servizi simulati del frontend |
| [integrazione](integrazione/hermes.feature) | 4 | 4 | Finestra web con Vago reale su Linux e un programma Hermes fittizio |
| [manuale](manuale/) | 200 | 413 | Operatore, archivi campione e osservazione diretta del laboratorio |
| Totale | 290 | 543 | 130 casi con passi automatici e 413 procedure manuali |

Un ID come `M-112` identifica uno schema. `M-112/02` indica il secondo esempio, la scheda Raw. Registra anche il valore dell'esempio per ritrovare la prova se cambia l'ordine delle righe. Le esecuzioni Windows e Chromium dello stesso caso hanno verbali separati. **118** è la somma dei 61 casi comuni e dei 57 di sola anteprima. Gli otto riservati ad AUAT sono `M-003` (riavvio), `M-103` (selettore nativo), `M-201` (mouse fisico) e `M-405–409` (registro plugin su disco).

## Da dove iniziare

1. **Controllo veloce del frontend** — Lancia il gruppo breve riportato sotto. Verifica navigazione, filtro, lettore, chat, registro e convalida dei progetti.
2. **Modifica a una funzione** — Scegli la riga della mappa, esegui le varianti positive e negative, poi controlla l'uscita e la riapertura. Per una scrittura confronta anche l'archivio prima e dopo.
3. **Prova di una distribuzione** — Registra versione, piattaforma e impronta dello ZIP. Esegui le unità native, poi le 57 varianti `@rapida` in laboratorio e le procedure delle aree coinvolte. Per una regressione estesa includi il resto del catalogo e indica i casi bloccati.
4. **Difetto** — Salva il primo passo divergente, la sequenza minima, l'esito atteso e quello osservato. Ripeti sul profilo iniziale e conserva entrambe le prove.

## Verificare i file e i collegamenti ai passi

In un ambiente di sviluppo isolato usa Node 24 o successivo. Esegui dalla radice di Mukade. Le dipendenze in [strumenti](strumenti/package.json) sono locali al playbook. Se hai ricevuto solo il pacchetto QA, colloca `qa/auat` nella stessa posizione nel checkout della versione da provare.

```sh
npm ci --prefix qa/auat/strumenti --ignore-scripts
node qa/auat/strumenti/verifica.mjs
```

Il parser ufficiale Gherkin compila gli esempi e controlla la lingua, gli ID univoci, i titoli espansi, le variabili rimaste, la presenza di precondizioni e azioni e l'esito finale. Ogni passo automatico deve trovare una sola definizione nel proprio ambiente. Le procedure del laboratorio hanno un controllo strutturale. Il comando termina con errore alla prima anomalia. Per verificare il comportamento occorre eseguire le prove.

### Chromium con dati simulati

Prepara le dipendenze del frontend nel checkout di prova. Se Chromium è già disponibile puoi saltare il download e indicare il percorso dell'eseguibile nella variabile `CHROMIUM`.

```sh
npm ci --ignore-scripts
npm --prefix qa/auat/strumenti exec -- playwright install chromium
node qa/auat/strumenti/verifica.mjs --browser M-001 M-102 M-112 M-500 M-401 M-411
node qa/auat/strumenti/verifica.mjs --browser lettore.feature continuita.feature
node qa/auat/strumenti/verifica.mjs --browser
```

La prima selezione esegue tutte le righe degli ID indicati, la seconda seleziona per file. L'ultimo comando esegue l'intera anteprima. Con un browser di sistema in Linux puoi usare `CHROMIUM=/usr/bin/chromium node qa/auat/strumenti/verifica.mjs --browser`. Una selezione sconosciuta produce errore. Ogni caso ha un contesto del browser nuovo. Un errore di pagina o di un passo produce `FAIL` e il processo esce con stato diverso da zero.

Il runner apre Vite sul loopback e limita le richieste della pagina a quell'origine. La pagina usa [il simulatore di Mukade](../../apps/desktop/src/mock.ts) e le risposte plugin di anteprima. Per `@profilo` [l'adattatore](strumenti/profilo.mjs) mostra le due conversazioni di [app.mjs](app.mjs) e il servizio fermo. L'anteprima permette di controllare componenti, stati, messaggi, focus e tastiera. Restano da verificare separatamente il backend Rust, gli archivi nativi, WebView2, i processi, la ricerca con modello locale e le integrazioni di sistema.

### Avvio rapido

Per le 15 prove di avvio in Chromium esegui dalla radice di Mukade

```sh
node qa/auat/strumenti/verifica.mjs --browser M-303 avvio-rapido.feature
```

M-303 verifica che **Ctrl+Shift+N** conservi il filtro di Harnesses. M-580 prova **Alt+1** fino ad **Alt+7**. M-581–587 verificano cartelle globali e per harness, selezione da tastiera, permessi e guida, cancellazione dei valori salvati, **Shift+S** e gestione di un rifiuto. Il terminale simulato di M-586 registra copia, percorso e flag. I casi che selezionano permessi estesi non avviano un client reale.

Per M-303 e M-757–758 su Windows serve una build con Quick launch. La release v0.1.24 indicata in [app.mjs](app.mjs) precede la funzione. In laboratorio usa il client fittizio per verificare il profilo e gli argomenti ricevuti dalla portatile.

### AUAT sulla distribuzione Windows

Il motore AUAT risiede in un progetto separato. Dentro quel progetto imposta `AUAT_PROJECT` sul percorso assoluto del checkout Mukade. Esempio per una shell POSIX nel laboratorio con i due progetti disponibili.

```sh
export AUAT_PROJECT=/workspace/mukade
node auat.mjs inventario mukade
node auat.mjs verifica mukade
```

Questi comandi elencano le unità e verificano l'associazione ai passi. Per una prova reale scegli le unità indicate dall'inventario nel laboratorio Windows autorizzato. Il comando `node auat.mjs vm esegui mukade` avvia la prova su VM Google a pagamento. Controlla prima il costo e spegni la VM a fine lavoro. Raccogli il verbale con `node auat.mjs verbale mukade`. L'installazione di Chromium per l'anteprima è indipendente da AUAT.

- [app.mjs](app.mjs) indica repository, release, ZIP Windows x64, eseguibile, profilo, attesa di avvio e chiusura. AUAT scarica e verifica il pacchetto pubblicato. Per provare un'altra release cambia soltanto il riferimento della prova.
- [passi.mjs](passi.mjs) implementa le frasi di `playbook/`. `@fresh` chiede la riapertura dopo un errore, `@apart` riserva il desktop per il mouse. Mantieni la finestra accessibile e non muovere il puntatore durante `M-201`.
- Chiudi Mukade prima dell'esecuzione. Il motore mette temporaneamente da parte `%APPDATA%\dev.mukade.desktop` e lo ripristina. Lavora su un profilo di laboratorio privo di account, chiavi o conversazioni personali. Verifica il ripristino anche dopo un'interruzione.
- Per una prova a mano incolla dagli appunti del laboratorio. `desktop_type` può lasciare il campo vuoto. Chiudi con il pulsante della finestra, perché una chiusura esterna può lasciare un processo vivo senza finestra.

### Aggiunte alla libreria dei plugin

I [casi M-405–409](playbook/plugins.feature) usano un registro nuovo per ogni tentativo, 29 plugin in lista e quattro profili. Prima di aprire la finestra, `mukade-plugin-cli scan` legge i cinque plugin installati in un profilo Codex simulato. M-405 verifica che il plugin aggiunto rimanga in lista dopo un riavvio.

M-406 e M-407 ammettono **2 secondi per aggiunta** dal clic alla comparsa del plugin in lista e alla scomparsa del pulsante di aggiunta. M-407 include il tempo necessario perché il pulsante successivo sia utilizzabile. Una nuova scansione di Codex fa fallire entrambi i casi.

M-408 trattiene la risposta di Codex durante la sincronizzazione automatica. Il filtro deve mostrare il risultato entro **1 secondo** e prima della risposta. Il caso sblocca poi Codex e controlla su disco l'esito della sincronizzazione. Il simulatore interrompe comunque l'attesa dopo 15 secondi. I casi a tempo hanno un solo tentativo.

M-409 usa lo stesso blocco per aggiungere **pdf** durante la sincronizzazione. Verifica che il clic entri in coda, rilascia Codex e controlla che la lista a video e il registro su disco contengano una sola aggiunta.

## Hermes sul posto

### Partire dalla UI sulla VM Windows

1. Apri **Settings → About Mukade**. Registra **Version**, **Finder program** e la versione del finder. Verifica che il percorso corrisponda al programma in prova. Scegli il profilo di laboratorio in cui si trova la copia e chiudi il gateway. Fai uno snapshot e usa esclusivamente dati sintetici.
2. Vai in **Harnesses → All copies** e seleziona **Hermes Agent**. Leggi nella riga **System copy (script)** e confronta percorso dell'eseguibile e Home con l'installazione di prova. Una portatile ha una politica di rimozione diversa.
3. Premi **Uninstall… → Preview changes**. Cattura il piano prima della conferma. Il comando deve contenere `uninstall` e `--yes` senza `--full` o `--data`. Se manca il consenso non interattivo, registra il difetto del piano e annulla. La scritta «Preview the changes before applying them» può ricomparire anche dopo un errore in applicazione. Controlla History e il momento del clic.
4. Affianca alla finestra il riscontro locale di Node 24, usando il percorso letto in About. I comandi seguenti partono dalla radice di Mukade e vanno lanciati nello stesso ambiente dell'app. Il primo salva la situazione su disco e il piano in sola anteprima. I due comandi conclusivi sono alternativi.

```powershell
$vago = 'D:\Software\Mukade\vago.exe'
$prova = Join-Path $env:TEMP ('mukade-qa-' + [guid]::NewGuid().ToString() + '.json')
node .\qa\auat\strumenti\in-loco.mjs prima $vago $prova
```

5. Per M-755 premi **Back → Cancel**, poi esegui `node .\qa\auat\strumenti\in-loco.mjs annullato $vago $prova`. Nella stessa sessione di PowerShell usa un nuovo verbale e riparti da `prima` per M-754. Solo se compare `PRONTO_PER_PROVA_UI`, il piano mostrato coincide e il profilo è sacrificabile, conferma dalla finestra. Attendi l'esito, riapri **History** e aggiorna le copie. Esegui `node .\qa\auat\strumenti\in-loco.mjs dopo $vago $prova`. Verifica anche **Home only** e la persistenza dopo riavvio.
6. Il [riscontro](strumenti/in-loco.mjs) legge identità, piano, file, inventario e History. Non conferma operazioni. `DIFETTO_PIANO` indica argomenti diversi da quelli previsti. `BLOCCATO` e `DATI_INSUFFICIENTI` richiedono di sistemare il laboratorio. `DA_VERIFICARE` richiede di confrontare le differenze. `RISCONTRO_OK` riguarda soltanto file, programma ed eventi. Per superare il caso servono anche le osservazioni sulla UI. Conserva localmente i JSON con percorsi e impronte. Non allegare credenziali, contenuti di .env, testi personali o chat reali.

### Riprodurre il difetto in sviluppo

In una sessione cloud Linux con Rust e le dipendenze dell'anteprima, dalla radice del progetto esegui i comandi seguenti. Se il programma è altrove imposta `VAGO_QA` sul percorso del binario di prova.

```sh
cargo test --locked -p vago --test maintenance hermes_uninstall
cargo build --locked -p vago --bin vago
node qa/auat/strumenti/verifica.mjs --vago
```

[I casi M-570–573](integrazione/hermes.feature) azionano la schermata Harnesses. Un adattatore ristretto invia a Vago le richieste di inventario, dettaglio, piano, conferma e cronologia. Il piccolo programma Hermes del laboratorio annulla con codice zero se riceve il solo `uninstall`. Con gli argomenti corretti può rimuovere soltanto il proprio file temporaneo. La prova verifica i file prima e dopo e rifiuta il falso successo. La shell Tauri e il programma originale di Hermes richiedono ancora la prova Windows.

## Preparare la regressione manuale

| Gruppo | Preparazione minima | Controllo indipendente |
| --- | --- | --- |
| Desktop e guida | Profilo QA nuovo, due sessioni di app.mjs, finestra 1440 × 900 e una ridotta, rete esterna disattivata | Stato focus, scala Windows, schermata prima e dopo, riapertura a freddo |
| Sessions, Hop e Ask | Copie dei [campioni](../../fixtures/), ID e titoli distinti, marcatori T01–T10 in dieci turni e risposte distinguibili | Conteggi e impronte di sorgente e destinazione, manifest, registro delle richieste, lettura dal client di arrivo |
| Chat e Swarm | Sale qa-rosso e qa-blu, guida lead, ponte peer, opera worker, desk come operatore. In qa-rosso ponte scrive «caffè della stazione» | ID dei membri e degli eventi, richieste effettive per destinatario, stato del processo e registro dopo riavvio |
| Harnesses | Programma e profilo distinti. Una copia di sistema e una portatile in `D:\QA\Città (A)`. Profilo B indipendente con file di controllo | Percorsi e versioni della CLI, conferma del piano, History, file rimasti, operazioni sul solo profilo A |
| Library, Workflows e Sync | Registro vuoto, A attivo, B sospeso, C indipendente. Pacchetto Orari v1, seconda versione modificata in Git locale, skill Leggi e Ordina. Sincronizzazione spenta salvo richiesta | Differenze tra file, stato dei client, copie estranee intatte, ordini e orari degli eventi in Activity |
| Projects e AI | Turni v1.2.3 con due input e due capacità, un esempio e un record. Salva una copia di riserva esterna al progetto | Riapertura del file .mp, richieste, spesa simulata, cronologia ed effetti della cancellazione |

- Prepara una VM di prova con snapshot, una Home isolata per ciascun client e `MUKADE_DATA_DIR` assoluta e diversa a ogni giro. La variabile separa i dati di Mukade. I client e Windows possono avere percorsi propri. Per creare solo i due JSONL di prova in una cartella **nuova**, usa il comando seguente e poi Scan folder… su quella cartella.

```powershell
$campione = Join-Path $env:TEMP ('MukadeCampione-' + [guid]::NewGuid().ToString())
node --input-type=module -e "import app from './qa/auat/app.mjs'; app.seed({home:process.argv[1]})" $campione
```

- Per i client, i registri e i progetti segui il [laboratorio Windows](../../tests/live/windows-lab/accounts/PLAYBOOK.md), il [connettore](../../tests/live/windows-lab/accounts/CONNECTOR-WINDOWS.md), i [file .mp](../../tests/live/windows-lab/accounts/MP-WINDOWS.md) e il [piano degli harness](../../docs/verification/harness-regression-plan.md). Specifica la distribuzione corretta al laboratorio quando il suo valore predefinito è diverso. Il [modello di prova](../../tests/live/mock-model.mjs) registra richieste locali. Servono simulatori dedicati per guasti, budget, orologi, revisioni concorrenti o pubblicazione. Se manca la condizione richiesta, registra il caso come bloccato.
- Ogni cancellazione, reset, sostituzione di programma o interruzione intenzionale si esegue esclusivamente su una copia sacrificabile. I tag `@distruttivo`, `@simulatore`, `@lunga` e `@rapida` aiutano a pianificare le prove. Ripristina la situazione iniziale tra esempi. Interrompi al primo percorso estraneo al laboratorio. Non inviare messaggi a persone né pubblicare release o contattare provider reali durante il collaudo.

## Verbale per esempio

Annota ID e valori dell'esempio, build, data e fuso orario, sistema operativo, versione WebView2, risoluzione e scala, profilo, azioni, primo passo divergente, risultato atteso e osservato, evidenze, stato finale, ripristino e riferimento al difetto. Usa **Superato** solo quando tutte le verifiche sono osservate. Usa **Fallito** per uno scostamento, **Bloccato** per una dipendenza indisponibile, **Non applicabile** con motivazione per una configurazione estranea. Lascia **Da eseguire** per una prova ancora da iniziare. Un'anteprima riuscita non certifica l'applicazione del piano.

Nel pacchetto scaricabile il file `Mukade-playbook.html` mostra i passi già compilati per ogni variante. Scegli la schermata, cerca una voce e salva esito e note. Esporta il verbale JSON prima di cambiare ambiente o di chiudere la sessione. Le prove eseguite durante la preparazione hanno un resoconto separato.
