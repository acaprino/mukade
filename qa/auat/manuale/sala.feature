# language: it
@manuale @chat @integrazione
Funzionalità: Servizio, sale, invio e controllo dei membri sul desktop

  Contesto:
    Dato la cartella dati QA separata e il servizio locale della stessa distribuzione
    E una sala qa-rosso con agenti simulati guida come lead, ponte come peer e opera come worker
    E una seconda sala qa-blu senza messaggi in comune

  @rapida
  Scenario: M-700 Associare il servizio al profilo e ritrovare la sala dopo il riavvio
    Quando confronto l'endpoint e la cartella di mukade chat status con il laboratorio
    E creo la sala turno_9 tramite N e mi unisco come peer desk
    E invio "traccia-700" e arresto il servizio dal menu della sala
    Allora lo stato della CLI isolata è stopped
    Quando riapro Mukade e scelgo Start the service
    Allora turno_9 contiene un solo messaggio "traccia-700"
    E la cartella dati coincide con quella iniziale

  Schema dello scenario: M-701 Diagnosticare il servizio <stato>
    Dato <configurazione>
    Quando apro Chat
    Allora leggo "<avviso>"
    Quando eseguo <ripristino>
    Allora la lista torna leggibile e il processo che risponde è quello del laboratorio

    Esempi:
      | stato             | configurazione                             | avviso                              | ripristino                                           |
      | inattivo          | servizio fermo                             | The chat service is not running     | Start the service                                    |
      | senza risposta    | servizio registrato che non risponde       | The chat service does not answer   | ripristino del servizio QA seguito da rientro in Chat |
      | di altra versione | servizio locale compatibile più vecchio    | The chat service is another version | Stop the service… seguito da Start the service        |

  Scenario: M-702 Annullare la conferma di arresto
    Quando scelgo Stop the service… e poi Cancel
    Allora il processo conserva lo stesso PID
    E un nuovo messaggio sintetico inviato dal membro ponte compare in Conversation

  Scenario: M-703 Gestire l'errore di creazione senza perdere il nome
    Dato il servizio rifiuta la prima apertura di turno-703
    Quando confermo il nome in New room
    Allora il motivo è visibile nello stesso dialogo con il nome ancora modificabile
    Quando tolgo il guasto e riprovo
    Allora compare una sola sala turno-703 sia nella barra laterale sia nell'elenco della CLI

  Scenario: M-704 Cambiare sala durante il caricamento di più pagine
    Dato qa-rosso ha tre pagine di eventi e la seconda risposta è ritardata
    Quando apro qa-rosso, passo a qa-blu e rilascio la risposta ritardata
    Allora nessun evento rosso appare nella sala blu
    Quando torno in qa-rosso e raggiungo il primo evento
    Allora gli ID del registro completo coincidono con quelli della CLI senza buchi né duplicati
    E l'evento appena inviato in qa-blu non è presente

  Schema dello scenario: M-705 Verificare i limiti di <campo> a <numero> caratteri
    Dato un nome di <numero> lettere minuscole non ancora usato
    Quando lo immetto in <campo> e provo a confermarlo
    Allora <esito>
    E la lista riletta dal servizio contiene <creati> nuovi elementi con quel nome

    Esempi:
      | campo             | numero | esito                                              | creati |
      | New room          | 64     | la sala si apre                                    | 1      |
      | New room          | 65     | il limite è indicato accanto al campo               | 0      |
      | Join to write, as | 32     | il compositore identifica il nuovo membro           | 1      |
      | Join to write, as | 33     | il nome viene respinto e il campo resta editabile   | 0      |

  Scenario: M-706 Scrittura multilinea e invio senza duplicati
    Dato desk unito come peer e il servizio ritarda la conferma
    Quando digito "prima", Shift+Enter e "seconda"
    Allora il registro non contiene nessuna delle due righe
    Quando premo Invio due volte durante la consegna
    Allora il compositore è in sola lettura fino alla risposta
    Quando il servizio conferma
    Allora il registro contiene un unico evento con le due righe separate da un ritorno a capo
    E la bozza è vuota

  Schema dello scenario: M-707 Il limite di un messaggio è in byte UTF-8 per <dimensione>
    Dato desk unito come peer e un testo composto da <testo>
    Quando provo a inviarlo
    Allora <esito>
    E il registro contiene <eventi> nuovi eventi di messaggio

    Esempi:
      | dimensione | testo                               | esito                                                | eventi |
      | 65536      | 32768 lettere è                     | la conferma svuota il compositore                     | 1      |
      | 65537      | 32768 lettere è e una lettera a      | l'errore indica 65537 e 65536 e conserva la bozza     | 0      |
      | vuoto      | tre spazi                           | non viene accettato alcun messaggio                  | 0      |

  Scenario: M-708 Ricomporre i destinatari quando un membro esce
    Dato desk unito come peer con ponte e guida scelti in To
    Quando ponte abbandona la sala prima della consegna
    Allora il menu identifica ponte come unavailable
    E l'invio della bozza non genera un evento indirizzato a un nuovo utente di nome ponte
    Quando deseleziono ponte e invio il testo senza menzioni
    Allora il registro contiene un solo destinatario con l'ID di guida

  Scenario: M-709 Recuperare l'appartenenza scaduta
    Dato desk unito e il suo identificatore reso obsoleto dal servizio QA
    Quando provo a inviare "conserva-709"
    Allora l'avviso propone Rejoin e la bozza rimane leggibile
    Quando scelgo Rejoin e invio la bozza una volta
    Allora il nuovo ID di desk è quello dell'autore dell'unico evento "conserva-709"

  Scenario: M-710 Distinguere destinatario esplicito, menzione e tutti
    Dato desk unito come lead con From the message attivo
    Quando apro Members, scelgo opera e premo Mention
    Allora il compositore indica opera e il pulsante diventa Send instruction
    Quando sostituisco la bozza con "@all verifica il turno" e invio
    Allora ciascun worker attivo riceve un incarico per lo stesso evento
    E il registro non duplica il messaggio per il numero dei destinatari

  Scenario: M-711 Controllare No reply e la sua rimozione
    Dato un messaggio diretto dell'host al peer ponte senza risposta
    Quando osservo Members prima di un minuto e al primo aggiornamento successivo al minuto
    Allora No reply compare solo dopo la soglia e il dettaglio indica No reply since
    Quando ponte invia una risposta a desk
    Allora al successivo aggiornamento l'avviso scompare
    E un messaggio a tutti non genera un falso allarme individuale

  Scenario: M-712 Separare valutazione e copia dalla consegna
    Quando copio un messaggio con due righe e lo incollo nell'editor QA
    Allora testo e interruzioni di riga coincidono con il messaggio originale
    Quando alterno Good answer e Bad answer e tolgo il voto
    Allora cambia solo lo stato locale del singolo messaggio
    E il registro del servizio conserva lo stesso numero di eventi

  @distruttivo
  Scenario: M-713 Eliminazione confermata di una sala chiusa
    Dato una sala temporanea cestino-713 chiusa con un solo messaggio sintetico
    Quando scelgo Delete the room… e verifico nome e conseguenze
    E confermo Delete cestino-713
    Allora la sala non appare più dopo il riavvio del servizio
    E il suo ID non è più apribile
    E le due sale di controllo mantengono lo stesso elenco di eventi

  @distruttivo
  Scenario: M-714 Rifiutare una conferma di cancellazione obsoleta
    Dato la conferma di eliminazione aperta su una sala chiusa
    Quando un secondo client QA la riapre e aggiunge "preserva-714"
    E confermo dal dialogo precedente
    Allora la vecchia revisione non elimina la sala
    E dopo il ricaricamento è possibile leggere "preserva-714"
