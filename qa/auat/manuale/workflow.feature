# language: it
@manuale @plugins @workflow
Funzionalità: Istruzioni native, regole di sessione e destinazione degli strumenti

  Contesto:
    Dato Workflows nel registro QA con A abilitato, B sospeso e C indipendente
    E A ha le skill selezionabili Leggi e Ordina e una skill SoloManuale a invocazione esplicita
    E gli agenti rispondono solo tramite il simulatore locale

  Scenario: M-780 Distinguere le opzioni dei profili e l'assenza di skill
    Dato C non ha ancora plugin
    Quando apro Harness profile
    Allora A e C sono selezionabili e B non è proposto per una nuova configurazione
    Quando passo a C
    Allora leggo l'invito a installare o abilitare un plugin
    Quando installo un plugin su C e scelgo Refresh
    Allora la skill è disponibile in Configure… solo dove installata

  @rapida
  Scenario: M-781 Ordinare una sequenza e verificare le istruzioni generate
    Quando in Configure… scelgo New goal e digito "preparare i turni"
    E imposto Skip when su "solo lettura" e Optional shortcut su "turni"
    E aggiungo Ordina e poi Leggi tramite Next skill
    E sposto Leggi al primo posto con Move up
    Allora la lista è numerata da uno e Move up è disabilitato sulla prima riga
    Quando apro Preview instructions
    Allora Native session instructions riporta obiettivo, esclusione, scorciatoia e ordine Leggi poi Ordina
    Quando torno con Back e confermo una seconda anteprima con Approve and save
    Allora dopo Refresh la riga attiva conserva quell'ordine
    E sul profilo C l'obiettivo è assente

  Scenario: M-782 Passare da skill di un obiettivo a regola di sessione
    Dato Leggi è usata in un obiettivo attivo
    Quando ispeziono Session policy
    Allora Leggi non può essere assegnata anche come regola e SoloManuale non è suggerita
    Quando tolgo Leggi dai passi, la aggiungo come regola e approvo la revisione
    Allora Session rules la indica una volta come applicata a ogni richiesta
    E non è nuovamente selezionabile come passo dello stesso profilo

  Scenario: M-783 Bloccare obiettivi incompleti
    Quando creo un obiettivo senza nome né passi e provo Preview instructions
    Allora non ottengo un'approvazione registrabile per l'obiettivo vuoto
    Quando aggiungo nome e prima skill e riprovo
    Allora l'anteprima elenca il nuovo passo
    Quando torno indietro e uso Remove goal prima di annullare
    Allora Refresh restituisce la configurazione originale

  Scenario: M-784 Cercare anche oltre le prime otto righe
    Dato undici obiettivi di cui l'undicesimo usa Leggi con shortcut speciale11
    Quando scelgo Show all e poi Show fewer
    Allora il riepilogo torna a otto obiettivi
    Quando cerco "speciale11" in Filter workflows
    Allora trovo l'undicesimo e aprendolo modifico quell'obiettivo
    Quando azzero il filtro e cerco "Leggi"
    Allora trovo anche gli altri obiettivi che usano quella skill

  Scenario: M-785 Gestire una skill cambiata dopo l'approvazione
    Dato un obiettivo e una regola salvati con skill differenti
    Quando disabilito il plugin della skill usata dall'obiettivo e scelgo Refresh
    Allora Paused indica la ragione e Active non mostra quell'obiettivo
    E la regola indipendente continua a essere attiva
    Quando ripristino una versione modificata e apro la revisione
    Allora posso leggere il testo cambiato prima di approvarlo
    E solo dopo la nuova approvazione lo considero disponibile per la sessione successiva

  Scenario: M-786 Revisione obsoleta dopo modifica concorrente
    Dato la finestra Review instructions contiene una bozza per A
    Quando un secondo client modifica il profilo dopo la generazione dell'anteprima
    E scelgo Approve and save nella prima finestra
    Allora il servizio rifiuta l'approvazione superata
    E le modifiche concorrenti sono ancora presenti
    Quando aggiorno dati e anteprima
    Allora posso approvare solo la versione appena riletta

  Schema dello scenario: M-787 Consegna al client <client>
    Dato A è un profilo <client> con regola di sessione e istruzioni personali preesistenti
    Quando approvo la configurazione e seguo <passaggi>
    E apro una nuova sessione QA
    Allora il simulatore vede la regola una sola volta e le istruzioni personali rimangono intatte
    E una seconda sessione con C non riceve la regola di A

    Esempi:
      | client      | passaggi                                                        |
      | Codex       | Library, Check now e applicazione del piano controllato          |
      | Claude Code | collegamento manuale del SessionStart compatibile con target A   |

  Scenario: M-788 Preparare una bozza assistita senza salvare prima della revisione
    Quando apro Draft with AI…, scelgo il client QA e descrivo il risultato
    E espando Exact text to send
    Allora la richiesta contiene solo catalogo e istruzioni sintetiche del profilo scelto
    Quando torno indietro
    Allora il simulatore non ha ricevuto richieste e posso usare le proposte locali
    Quando ripeto e autorizzo una sola richiesta valida
    Allora la bozza restituita è modificabile e il registro su disco è ancora invariato
    E la persistenza richiede Preview instructions e Approve and save

  Scenario: M-789 Impedire richieste assistite oltre soglia
    Dato il prompt completo del catalogo supera 96 KiB in UTF-8
    Quando apro Draft with AI…
    Allora il messaggio cita il limite di 96 KiB e non posso inviare il catalogo
    Quando torno alle proposte locali
    Allora posso comporre un obiettivo e il contatore di richieste rimane zero

  Schema dello scenario: M-790 Installare e annullare la rimozione MCP su <client>
    Dato il profilo di <client> salvato senza server Mukade
    Quando modifico il percorso dell'eseguibile senza salvare
    Allora l'azione MCP rimane indisponibile fino al salvataggio
    Quando salvo il percorso QA e installo il server MCP di Mukade
    Allora il registro nativo indica quel programma per il profilo A
    E un client QA inizializza il server ed elenca gli strumenti della factory
    Quando rimuovo il server e scelgo Undo nell'avviso
    Allora una nuova lettura nativa mostra una sola registrazione ripristinata

    Esempi:
      | client      |
      | Codex       |
      | Claude Code |

  Scenario: M-791 Distinguere il server non supportato da una registrazione da aggiornare
    Quando apro il profilo Pi
    Allora non compare la gestione del server MCP della factory
    Quando apro un profilo Codex che punta a una precedente distribuzione QA
    Allora il comando disponibile è Update
    Quando lo approvo e rileggo la configurazione
    Allora il nuovo percorso ha sostituito il vecchio senza creare un secondo server
