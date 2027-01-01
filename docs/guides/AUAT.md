# Mukade · AUAT Windows

In **Actions → AUAT → Run workflow** seleziona il ramo e indica `finestra`, `sessioni lettore`, un esempio come `m-112.02` o `connected`. Il [workflow](../../.github/workflows/auat.yml) esegue ogni unità scelta su Windows con un profilo temporaneo, fino a quattro unità in parallelo. Scarica `auat-report` e apri `index.html`. I casi mancanti, bloccati o di un altro ambiente restano separati.

Il motore AUAT 1.1.1 è nel checkout. Il test desktop usa la portatile fissata in [app.mjs](../../qa/auat/app.mjs) e le sessioni create da [setup.mjs](../../qa/auat/setup.mjs). Verifica che la release contenga la funzione richiesta. La v0.1.24 precede Quick launch. Non provare su un profilo personale. Prima di avviare casi con impatto esterno segui i vincoli del [playbook](../../qa/auat/README.md).

### Catalogo e controlli

Su `develop` la CI valida Gherkin, collegamenti e registro dei comandi senza avviare Mukade. Usa la [mappa UI](../../qa/auat/ui-map.md) e modifica le frasi Windows in [steps.mjs](../../qa/auat/steps.mjs). I comandi della CI con Node 24 sono

```sh
npm ci --prefix qa/auat/engine --ignore-scripts
node qa/auat/engine/auat.mjs inventory
node qa/auat/engine/auat.mjs check connected
npm ci --prefix qa/auat/strumenti --ignore-scripts
node qa/auat/strumenti/verifica.mjs
```

Per Chromium, Linux con Vago e procedure manuali usa i [percorsi separati](../../qa/auat/README.md#ambienti-e-conteggi). Il sottoinsieme comune si conta una sola volta. Per giudicare un errore Windows salva ID, `code`, `type` (`bug`, `test` o `machine`) e `note` in [judgments.json](../../qa/auat/judgments.json).

### Macchine del progetto

Copia [machines.env.example](../../qa/auat/machines.env.example) in `qa/auat/machines.env` solo se servono VM. Il file è escluso da Git. Senza file aggiungi `--env` per leggere le variabili `AUAT_VM_WINDOWS_*` del progetto. Le due fonti restano separate.

Usa `node qa/auat/engine/auat.mjs machines desktop` per elencare le macchine configurate con mouse e tastiera. Con `--status` interroghi lo stato senza avviarle. Per WSL2 seleziona `machines wsl2` su AWS. Il comando non assegna la macchina e non autorizza spese.
