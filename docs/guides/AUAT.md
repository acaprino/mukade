# Mukade · AUAT Windows

## Scegli l’ambiente

Verifica lo stato delle [macchine del progetto](#macchine-del-progetto) con la skill `windows-vm`. Se l’utente ha indicato un ambiente per questa esecuzione, verifica che sia utilizzabile e usa quello. Se è inadatto o non verificabile, segnala il blocco senza sostituirlo.

Se l’utente non ha indicato l’ambiente, usa il selettore a scelta singola dell’harness. Quando la scelta è aperta, mostra le tre opzioni con il loro stato. Per una prova specifica offri solo gli ambienti compatibili e verificati.

- **Google VM** per il desktop Windows con mouse, tastiera e schermate.
- **AWS VM** per WSL2, Linux e PowerShell, senza mouse e tastiera.
- **GitHub Actions** per le prove automatiche su Windows, senza desktop interattivo.
- **Annulla** anche quando c’è una sola opzione.

Se manca il selettore, usa un elenco numerato. Se nessun ambiente è idoneo, segnala il blocco. Attendi la scelta prima di accedere alla VM, accenderla o avviare un workflow. Se l’utente annulla, fermati. Per un avvio a pagamento verifica anche l’autorizzazione alla spesa.

## Prova interattiva

L’[agente AUAT](../../.claude/agents/auat.md) legge i Gherkin pertinenti e segue la [skill per il PC remoto](../../.claude/skills/windows-vm/SKILL.md). Scegli i casi dalla [guida alle suite](../../qa/auat/README.md), comprese le [procedure manuali](../../qa/auat/manuale/) e gli esempi pertinenti. Verifica prima che la versione contenga la funzione richiesta e che l’archivio sia di prova.

Prepara un profilo isolato con le sessioni di prova necessarie. Per ogni esempio usa Mukade per creare le condizioni richieste dal `Contesto` e dai passi `Dato`. Verificale a schermo. Esegui l’azione (`Quando`) e confronta il risultato visibile con quello atteso (`Allora`). Se manca uno scenario, segnala la lacuna nel verbale. Scrivi nuovi Gherkin solo su richiesta di estendere la copertura.

Apri la finestra Windows di Mukade e segui i passi con mouse e tastiera. Per esempio, da **Sessions** seleziona un titolo e verifica il passaggio da **Overview** a **Conversation**. Registra per ID i gesti, il risultato atteso, quello osservato e le schermate. Se manca un prerequisito, indica il blocco e il punto raggiunto. Mantieni separati i casi Chromium e i casi Linux con Vago. Il filtro `connected` riguarda solo la CI.

## Automazione su GitHub

In **Actions → AUAT → Run workflow** seleziona il ramo `develop` e nel campo `cases` indica `finestra`, `sessioni lettore`, un esempio come `m-112.02` o `connected`. Il [workflow](../../.github/workflows/auat.yml) esegue ogni unità scelta su Windows con un profilo temporaneo, fino a quattro unità in parallelo. Scarica `auat-report` e apri `index.html`. I casi mancanti, bloccati o di un altro ambiente restano separati.

Il motore AUAT 1.5.0 è nel checkout. Il test desktop usa la portatile fissata in [app.mjs](../../qa/auat/app.mjs) e le sessioni create da [setup.mjs](../../qa/auat/setup.mjs). Verifica che la release contenga la funzione richiesta. La v0.1.24 precede Quick launch. Non provare su un profilo personale. Prima di avviare casi con impatto esterno segui i vincoli del [playbook](../../qa/auat/README.md).

### Catalogo e controlli

A ogni push AUAT su `develop` la CI valida Gherkin, collegamenti e registro dei comandi senza avviare Mukade. Usa la [mappa UI](../../qa/auat/ui-map.md) e consulta [steps.mjs](../../qa/auat/steps.mjs) solo per la manutenzione dell’automazione. I comandi della CI con Node 24 sono

```sh
npm ci --prefix qa/auat/engine --ignore-scripts
node qa/auat/engine/auat.mjs inventory
node qa/auat/engine/auat.mjs check connected
npm ci --prefix qa/auat/strumenti --ignore-scripts
node qa/auat/strumenti/verifica.mjs
```

Per Chromium, Linux con Vago e procedure manuali usa i [percorsi separati](../../qa/auat/README.md#ambienti-e-conteggi). Il sottoinsieme comune si conta una sola volta. Per giudicare un errore Windows salva ID, `code`, `type` (`bug`, `test` o `machine`) e `note` in [judgments.json](../../qa/auat/judgments.json).

### Macchine del progetto

Se manca il file privato `qa/auat/machines.env`, copialo da [machines.env.example](../../qa/auat/machines.env.example). Imposta `VM_WINDOWS_ENABLED=GOOGLE,AWS,GITHUB` per abilitare i tre ambienti in questo progetto. Il file è escluso da Git. In sua assenza aggiungi `--env` per leggere solo le variabili `AUAT_VM_WINDOWS_*` del progetto.

Per Google indica progetto, zona e nome della VM. Solo nel file privato puoi indicare un account già autenticato in gcloud con `VM_WINDOWS_GOOGLE_ACCOUNT` e lasciare vuota `VM_WINDOWS_GOOGLE_CHIAVE`. In cloud usa la chiave del progetto. Per AWS imposta `VM_WINDOWS_AWS_URL` e `VM_WINDOWS_AWS_CHIAVE`. Il workflow GitHub non richiede le credenziali delle VM.

Esegui `node qa/auat/engine/auat.mjs machines --status` per controllare i tre ambienti senza avviarli. Per limitare il controllo usa `machines desktop --status` per Google, `machines wsl2 --status` per AWS o `machines actions --status` (alias `ci`) per GitHub. Lo stato attivo di `GITHUB` indica che il workflow AUAT è abilitato. L’esito delle prove si verifica separatamente.
