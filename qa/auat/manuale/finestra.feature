# language: it
@manuale @desktop @ux
Funzionalità: Avvio, ripristino e accessibilità della finestra Windows

  Contesto:
    Dato una VM Windows con WebView2 e la distribuzione completa nel laboratorio QA
    E un profilo isolato con le due conversazioni sintetiche di app.mjs

  @rapida
  Scenario: M-600 Avvio a freddo e identità dei programmi
    Quando avvio mukade-ui.exe dalla cartella estratta
    Allora Sessions mostra entrambe le conversazioni sotto Claude Code
    E la barra del titolo identifica Sessions e Mukade
    Quando apro Settings e raggiungo About Mukade
    Allora Version coincide con la versione del pacchetto in prova
    E Finder program indica vago.exe di quella distribuzione
    E Harness finder riporta versione e piattaforma del comando vago di prova

  Scenario: M-601 Ripristinare la CLI a finestra già aperta
    Dato una copia QA avviata senza il proprio mukade.exe
    Quando apro Sessions e poi Plugins
    Allora entrambe indicano "Mukade's command line is not available"
    E nessuna offre una scrittura su una sessione
    Quando ripristino il file originale verificato
    E attivo Retry
    E torno in Sessions
    Allora posso leggere la risposta sugli orari senza rilanciare la finestra

  Scenario: M-602 Distinguere il mancato avvio di Vago da un archivio vuoto
    Dato una copia QA avviata senza vago.exe ma con mukade.exe disponibile
    Quando apro Harnesses e scelgo All copies
    Allora compare l'errore del rilevatore con Retry
    Quando rimetto vago.exe e attivo Retry
    Allora riappare la copia QA già registrata
    E il suo percorso coincide con quello della scheda in By harness

  @tastiera
  Scenario: M-603 Percorso di sola tastiera e ritorno dal dialogo
    Quando uso F6 per raggiungere la lista delle sessioni
    E sposto la selezione con le frecce
    Allora il contorno del focus identifica una sola riga
    E il titolo in Overview segue quella riga
    Quando apro Settings con Ctrl+, e percorro i controlli con Tab fino al primo
    Allora il focus rimane nel dialogo e ogni controllo ha un nome leggibile
    Quando chiudo con Escape e premo Shift+F6
    Allora il focus torna a una regione visibile della finestra
    E la sessione scelta prima del dialogo resta selezionata

  Scenario: M-604 Controllare le scorciatoie contestuali e la priorità dei livelli
    Quando apro Keys con Shift+? dalla lista
    Allora leggo il significato di Enter, Space, Escape e dei due sensi di F6
    Quando premo H mentre Keys è aperto
    Allora rimane visibile solo Keys
    Quando esco con Escape e premo H sulla riga leggibile
    Allora il piano Hop usa l'ID della riga corrente

  @responsive
  Schema dello scenario: M-605 Riduzione a un pannello in <vista>
    Dato la finestra larga 1440 pixel con <selezione>
    Quando riduco la larghezza finché la navigazione passa al piede
    E riapro la barra laterale dal menu
    Allora trovo <voce> e posso selezionarla senza scorrere in orizzontale
    Quando chiudo il pannello laterale e riallargo a 1440 pixel
    Allora <risultato>
    E il controllo attivo non resta dietro un pannello nascosto

    Esempi:
      | vista     | selezione                       | voce       | risultato                                        |
      | Sessions  | la sessione degli orari aperta  | Claude Code | la conversazione e la lista sono affiancate      |
      | Chat      | una sala qa-rosso con due agenti | qa-rosso   | il titolo e il registro sono della sala qa-rosso |
      | Harnesses | il filtro claude-lab impostato   | Portable   | il filtro mostra solo la copia portatile attesa  |
      | Plugins   | la libreria aperta              | Activity   | vedo i filtri di Activity                         |

  Scenario: M-606 Ripristinare la larghezza della lista dopo il riavvio
    Quando trascino il separatore Resize the sessions list verso destra
    E misuro la nuova larghezza della lista
    E chiudo e riapro Mukade con la stessa geometria
    Allora il separatore è nella posizione registrata entro due pixel di arrotondamento
    E le schede della sessione rimangono raggiungibili
    Quando restringo fino alla vista singola e scelgo una sessione
    Allora il pulsante Sessions riporta alla lista sulla riga di partenza

  @accessibilita
  Schema dello scenario: M-607 Leggibilità di <elemento> con contrasto e zoom
    Dato il tema <tema> e lo zoom di sistema <zoom>
    Quando raggiungo <elemento> con la sola tastiera
    Allora il testo è leggibile per intero nel contenuto o nel dettaglio accessibile
    E il focus è distinguibile dallo stato selezionato
    E il lettore di schermo annuncia <informazione>
    E il comando di ritorno resta raggiungibile senza diminuire lo zoom

    Esempi:
      | elemento                         | tema   | zoom | informazione                       |
      | la riga live in Sessions         | scuro  | 150% | titolo e stato live                |
      | la conferma di Reset in Harnesses | chiaro | 200% | avviso e campo del percorso        |
      | la libreria in formato schede    | scuro  | 200% | plugin e profilo per ogni azione   |
      | i filtri di Replay              | chiaro | 150% | nome e stato dei filtri            |

  Scenario: M-608 Seguire il tema del sistema e poi imporre un tema esplicito
    Dato Windows in tema chiaro
    Quando scelgo il tema di sistema dalla palette e passo Windows al tema scuro
    Allora la finestra e il dialogo Settings usano entrambi il tema scuro
    Quando scelgo esplicitamente il tema chiaro e riavvio Mukade
    Allora la finestra è chiara mentre Windows è ancora scuro

  Scenario: M-609 Preferenze di movimento e riduzione richiesta dal sistema
    Quando apro Motion e modifico un preset in Presets, easing and pace
    E ispeziono Each movement e disattivo Animations
    Allora l'apertura e la chiusura della barra laterale raggiungono lo stato finale senza transizioni
    Quando abilito la riduzione del movimento in Windows e riattivo Animations
    Allora la preferenza di sistema ha precedenza durante il cambio di sezione
    E il focus arriva comunque alla sezione scelta

  Scenario: M-610 Suoni delle interazioni
    Quando abilito Interaction sounds e modifico Sound volume con le frecce
    E seleziono una voce in Sound library e uso Listen
    Allora sento un solo esempio al livello indicato
    Quando cambio un evento in Sounds by event e riapro Settings
    Allora ritrovo la scelta dell'evento e la percentuale impostata
    Quando disattivo Interaction sounds ed eseguo quell'azione
    Allora l'azione conserva il proprio esito visibile senza suono

  Scenario: M-611 Effetto vetro nativo
    Dato una finestra Windows con effetto acrilico supportato
    Quando alterno Glass window in Settings
    Allora lo sfondo cambia senza coprire testo, menu o pulsanti
    Quando riapro la palette e cambio di nuovo Glass
    Allora lo stato di Glass window in Settings riflette l'ultima scelta

  Scenario: M-612 Ridurre a icona durante la lettura
    Dato la finestra su una conversazione lunga con una ricerca attiva
    Quando riduco a icona con il mouse e ripristino dalla barra delle applicazioni
    Allora titolo, scheda e testo cercato sono invariati
    E la corrispondenza selezionata è ancora visibile
    E il successivo Invio nel campo passa a quella seguente
