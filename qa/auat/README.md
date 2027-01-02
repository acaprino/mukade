# Mukade | Playbook Gherkin per UX e interfaccia

Questa guida raccoglie **580 casi in italiano**. I 317 scenari e schemi sono organizzati in 33 file. Ogni riga di `Esempi` vale una prova indipendente. I nomi dei comandi e i messaggi in inglese corrispondono all'interfaccia. Il punto di riferimento per Windows è la release portatile **v0.1.24**. Per l'anteprima si usa il sorgente del checkout in prova.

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
| Avvio rapido, cartelle recenti, permessi, profilo e terminale | [303](playbook/inventario.feature) | [580–594](anteprima/avvio-rapido.feature) | [757–759](manuale/harness.feature), [860–861 e 865](manuale/comandi-ui.feature) |
| Plugins, Library, sorgenti, profili, installazione e conflitti | [400–402](playbook/registro.feature), [405–409](playbook/plugins.feature) | [555](anteprima/ambiente.feature), [560](anteprima/sincronizzazione.feature) | [760–779](manuale/libreria.feature) |
| Pi, ricerca durante Sync, pacchetti, filtri, recupero e comandi nella sessione | [408–409 attesa di Codex](playbook/plugins.feature) | [560–561 simulati](anteprima/sincronizzazione.feature) | [870–888](manuale/pi.feature) · [Campione](#pacchetto-pi-per-sync) |
| Workflows, istruzioni native, regole, strumenti e MCP | [402](playbook/registro.feature) | [561](anteprima/sincronizzazione.feature) | [780–791](manuale/workflow.feature) |
| Projects, budget, apertura, versioni, file .mp e pubblicazione simulata | [404](playbook/registro.feature), [410–412](playbook/nuovo-progetto.feature) | — | [800–815](manuale/progetti.feature) |
| Impostazioni AI, simulazione, adattamento, armonizzazione e cronologia | [404](playbook/registro.feature) | — | [820–839](manuale/sintesi.feature) |
| Sincronizzazione, piani superati, ripristino, area di notifica e Activity | [403](playbook/registro.feature), [408–409](playbook/plugins.feature) | [560–561](anteprima/sincronizzazione.feature) | [840–855](manuale/sincronizzazione.feature) |

## Ambienti e conteggi

| Percorso | Scenari e schemi | Casi | Come verificarli |
| --- | ---: | ---: | --- |
| [playbook](playbook/) | 49 | 69 | Passi per AUAT sulla finestra Windows. Il sottoinsieme `@comune` di 61 casi gira anche in Chromium |
| [anteprima](anteprima/) | 44 | 64 | Passi per Chromium e servizi simulati del frontend |
| [integrazione](integrazione/hermes.feature) | 4 | 4 | Finestra web con Vago reale su Linux e un programma Hermes fittizio |
| [manuale](manuale/) | 220 | 443 | Operatore, archivi campione e osservazione diretta del laboratorio |
| Totale | 317 | 580 | 137 casi con passi automatici e 443 procedure manuali |

Un ID come `M-112` identifica uno schema. `M-112.02` indica il secondo esempio, la scheda Raw. Registra anche il valore dell'esempio per ritrovare la prova se cambia l'ordine delle righe. Le esecuzioni Windows e Chromium dello stesso caso hanno verbali separati. **125** è la somma dei 61 casi comuni e dei 64 di sola anteprima. Gli otto riservati ad AUAT sono `M-003` (riavvio), `M-103` (selettore nativo), `M-201` (mouse fisico) e `M-405–409` (registro plugin su disco).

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

Per le 22 prove di avvio in Chromium esegui dalla radice di Mukade

```sh
node qa/auat/strumenti/verifica.mjs --browser M-303 avvio-rapido.feature
```

M-303 verifica che **Ctrl+Shift+N** conservi il filtro di Harnesses. M-580 prova **Alt+1** fino ad **Alt+7**. M-581–587 verificano cartelle globali e per harness, selezione da tastiera, permessi e guida, cancellazione dei valori salvati, **Shift+S** e gestione di un rifiuto. Il terminale simulato di M-586 registra copia, percorso e flag.

M-588–593 coprono la matrice temporanea, il richiamo di una configurazione dopo il riavvio, la conferma separata di `--yolo`, il piano verso OpenCode, la palette, le ultime battute, la ripresa di una sessione precedente e il rifiuto di una copia mancante. M-594 verifica che il bypass di F4 resti nella cartella fissata anche quando si usa la palette. I casi che selezionano permessi estesi non avviano un client reale.

Per M-303 e M-757–759 su Windows serve una build di Quick launch con Focus e Matrix. La release v0.1.24 indicata in [app.mjs](app.mjs) precede la funzione. In laboratorio usa il client fittizio per verificare il profilo e gli argomenti ricevuti dalla portatile.

### AUAT sulla distribuzione Windows

Apri la [guida AUAT](../../docs/guides/AUAT.md) e seleziona l’unità da eseguire in **Actions → AUAT**. Il motore è in [engine](engine/auat.mjs). L’inventario Windows copre i 69 casi di `playbook/`. Il comando `node qa/auat/strumenti/verifica.mjs` copre anche le altre tre cartelle. Il controllo automatico su `develop` non avvia il programma.

- [app.mjs](app.mjs) indica repository, release, ZIP Windows x64, eseguibile, profilo, attesa di avvio e chiusura. AUAT scarica e verifica il pacchetto pubblicato. Per provare un'altra release cambia soltanto il riferimento della prova.
- [steps.mjs](steps.mjs) implementa le frasi di `playbook/`. `@fresh` chiede la riapertura dopo un errore, `@apart` riserva il desktop per il mouse. Mantieni la finestra accessibile e non muovere il puntatore durante `M-201`.
- Chiudi Mukade prima dell'esecuzione. Il motore mette temporaneamente da parte `%APPDATA%\dev.mukade.desktop` e lo ripristina. Lavora su un profilo di laboratorio privo di account, chiavi o conversazioni personali. Verifica il ripristino anche dopo un'interruzione.
- Per una prova a mano incolla dagli appunti del laboratorio. `desktop_type` può lasciare il campo vuoto. Chiudi con il pulsante della finestra, perché una chiusura esterna può lasciare un processo vivo senza finestra.

### Aggiunte alla libreria dei plugin

I [casi M-405–409](playbook/plugins.feature) usano un registro nuovo per ogni tentativo, 29 plugin in lista e quattro profili. Prima di aprire la finestra, `mukade-plugin-cli scan` legge i cinque plugin installati in un profilo Codex simulato. M-405 verifica che il plugin aggiunto rimanga in lista dopo un riavvio.

M-406 e M-407 ammettono **2 secondi per aggiunta** dal clic alla comparsa del plugin in lista e alla scomparsa del pulsante di aggiunta. M-407 include il tempo necessario perché il pulsante successivo sia utilizzabile. Una nuova scansione di Codex fa fallire entrambi i casi.

M-408 trattiene la risposta di Codex durante la sincronizzazione automatica. Il filtro deve mostrare il risultato entro **1 secondo** e prima della risposta. Il caso sblocca poi Codex e controlla su disco l'esito della sincronizzazione. Il simulatore interrompe comunque l'attesa dopo 15 secondi. I casi a tempo hanno un solo tentativo.

M-409 usa lo stesso blocco per aggiungere **pdf** durante la sincronizzazione. Verifica che il clic entri in coda, rilascia Codex e controlla che la lista a video e il registro su disco contengano una sola aggiunta.

## Pacchetto Pi per Sync

Per [M-870–888](manuale/pi.feature) prepara il [laboratorio Windows](../../docs/guides/AUAT.md) con un'installazione standard di Pi 1.12.0, senza credenziali o rete esterna. Riparti dallo snapshot per ogni esempio. Registra la versione di Mukade. I [casi M-560–561](anteprima/sincronizzazione.feature) simulano il servizio e non provano il caricamento in Pi.

1. Crea due cartelle agente separate, `C:\QA\Pi A` e `C:\QA\Pi B`. Usa in ciascuna un `settings.json` con `{"theme":"dark","enableSkillCommands":true,"packages":[]}`. In una terza cartella di progetto crea `.pi/settings.json` con `{"theme":"light"}`. Evita copie degli stessi comandi nelle risorse condivise. Tieni i dati di Mukade fuori da queste cartelle.
2. Nella sorgente separata `C:\QA\Città QA` salva il [package.json di Orari](../../docs/harnesses/pi.md#which-inputs-reach-pi) e i tre file sotto. Per M-870.02 copia l'intero pacchetto in `C:\QA\Rilascio\adapters\pi` e indica `C:\QA\Rilascio` come sorgente. Per la v2 cambia `version` in `2.0.0` e la notifica in `ORARI-2` nella sorgente, lasciando intatta la copia installata.
3. In **Plugins → Library** aggiungi entrambi i profili con i percorsi assoluti. Dove il caso parte da Orari installato, aggiungi la sorgente v1 con nome **Orari**, seleziona solo **Pi A**, controlla e applica il piano dalla finestra. Lascia la sorgente locale senza versione bloccata. Confronta i valori JSON prima e dopo. Per gli altri profili e per gli annullamenti conserva anche le impronte SHA-256 dei file.
4. Da una cartella neutra usa `pi --agent-dir "C:\QA\Pi A" list` per leggere la registrazione. Per la verifica interattiva avvia `pi --agent-dir "C:\QA\Pi A" --no-approve --no-session --no-mcp --offline`. Controlla il completamento digitando i prefissi dei comandi. Esegui solo `/qa-orari` quando è presente. Nessun prompt va inviato al modello. Chiudi Pi prima di modificare i file. Il vincolo di rete vale anche per le estensioni, che girano con i permessi di Pi.

| File del campione | Contenuto |
| --- | --- |
| `skills/turni-qa/SKILL.md` | Frontmatter YAML delimitato da `---` con `name: turni-qa` e `description: Leggi gli orari QA` su righe separate. Corpo `Leggi gli orari di prova.` |
| `prompts/turni-riepilogo.md` | `Riassumi gli orari di prova.` |
| `extensions/orari.js` | [Comando locale di Pi](https://github.com/earendil-works/pi/blob/v1.12.0/packages/coding-agent/docs/extensions.md) riportato qui sotto |

```js
export default function orari(pi) {
  pi.registerCommand("qa-orari", {
    description: "Mostra la versione QA",
    handler: async (_, ctx) => ctx.ui.notify("ORARI-1", "info")
  })
}
```

### Varianti del laboratorio

- **M-871 e M-872** convertono la stringa di Orari in un oggetto con lo stesso percorso in `source`. In M-871 aggiungi `"extensions":["extensions/orari.js"],"skills":[],"prompts":[],"themes":[]`. In M-872 aggiungi solo `"extensions":[]` dopo aver aperto **Review** e prima di confermare l'aggiornamento.
- **M-873** usa una copia in `C:\QA\Pi A\orari` e `"packages":["./orari",{"source":"npm:@qa/ferie@1.0.0","skills":[]},"git:github.com/qa/pausa@v1"]`. Osserva solo Mukade e il file. Non avviare Pi con queste sorgenti fittizie.
- **M-876** usa la [sessione sintetica Pi](../../fixtures/pi/source/) in una sottocartella di `C:\QA\Pi A\sessions`. Copia solo il file JSONL. Dopo ogni attesa riapri **Activity** per leggere gli eventi. Le finestre di 45 e 60 secondi sono limiti di osservazione del caso.
- **M-877** richiede il solo A abilitato. Disattiva **Keep this harness in sync** per B prima che il laboratorio imposti [`set_removal_policy`](../../docs/usage/plugins.md#explicit-cleanup-policy) su `remove` con la revisione corrente. Se il piano include altre rimozioni, annulla.
- **M-879** richiede un archivio QA `Turni.mp` già costruito con un solo input, la variante 1.2.3 in `adapters/pi`, `INSTALL.md` e la skill `turni-archivio`. Se manca, registra il blocco. Apri **Add plugin** in Library. [Aprire una raccolta in Projects](../../docs/usage/projects.md#open-a-collection) può già avviare installazioni.

### Ripristino, ricerca e sorgenti Pi

Per **M-880–888** serve una build di `develop` con il [ripristino e le sorgenti Pi](../../docs/harnesses/pi.md#pinned-pi-sources) e il supporto di `autoload` nelle ricevute.

1. **M-880** usa due snapshot. Nel primo Mukade ha già osservato `"extensions":[]` e lo ha memorizzato nella ricevuta. Nel secondo la ricevuta è precedente alla funzione e la voce va eliminata prima del primo controllo della nuova versione. In revisione verifica il filtro suggerito nel primo caso e imposta esplicitamente le estensioni escluse nel secondo.
2. **M-881, M-882 e M-884** usano un simulatore isolato di npm e Git con log delle richieste e dei processi. Servi Orari col nome `@qa/orari` per npm. Per Git sostituisci `SHA_QA` con i 40 caratteri del commit contenente Orari nel repository di prova. Non contattare servizi pubblici. Solo nei pacchetti simulati dichiara un `postinstall` innocuo che scriverebbe un file `POSTINSTALL-RAN` nella cartella temporanea del laboratorio. Verifica che il file sia assente prima e dopo ciascun caso.
3. **M-882** parte dalla 1.0.0 valida. Per la sola 2.0.0 altera un dato per esempio. Per gli ultimi due casi dichiara `"dependencies":{"a":"2.0.0"}` e includi `node_modules/a/package.json` con `"main":"dist/index.js"`. Nel primo fornisci la 1.0.0 col file presente. Nel secondo fornisci la 2.0.0 senza il file. Lascia validi gli altri dati.
4. **M-883** usa un profilo standard Pi vuoto in `%USERPROFILE%\.pi\agent` e un launcher in `%APPDATA%\npm\pi.cmd` sul PC QA. Aggiungi al registro il Codex simulato di M-408 con una sorgente già controllata. Aggiorna la versione del campione prima di attivare Sync. Trattieni la scansione, osserva **Add harness** e rilascia Codex anche se la prova si interrompe.
5. **M-887 e M-888** usano lo stesso simulatore di M-881 con Orari 2.0.0. Per la voce locale prepara la 1.0.0 col nome `@qa/orari` in `C:\QA\Pi A\orari`. Per la voce SSH registra solo l'indirizzo e lascia Pi chiuso. Mukade deve scaricare il commit via HTTPS dal simulatore.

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
