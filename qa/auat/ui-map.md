# Mukade · Mappa UI

La [mappa per schermata e ambiente](README.md#parti-dalla-finestra) associa i comandi alle prove Windows, Chromium e di laboratorio. Parti dalla riga della schermata modificata.

| Ingresso | Stato e prova |
| --- | --- |
| Sessions | Due sessioni sintetiche di [setup.mjs](setup.mjs). Seleziona un titolo in [sessioni](playbook/sessioni.feature), verifica la scheda in [lettore](playbook/lettore.feature) e cambia sessione. |
| Finestra e navigazione | [finestra](playbook/finestra.feature) per barra del titolo, tema e riavvio. [macchina](playbook/macchina.feature) richiede il mouse esclusivo. |
| Harnesses, Plugins e Projects | [inventario](playbook/inventario.feature), [plugins](playbook/plugins.feature) e [nuovo progetto](playbook/nuovo-progetto.feature) distinguono i dati di prova dai profili reali. |
| Plugins → Library → Pi | Con i [due profili QA](README.md#pacchetto-pi-per-sync), cerca Pi in **Included** e controlla la cartella in **Review**. [M-870–879](manuale/pi.feature) coprono pacchetti locali, filtri, rimozione e comandi nella sessione Pi. M-880–882 verificano ripristino e sorgenti fissate. M-883 apre **Add harness** mentre Sync aspetta Codex. M-884–888 verificano adozione, autoload, conferme miste, permessi di ripristino e manifesti illeggibili. |
| Quick launch | Dalla barra del titolo o con Ctrl+Shift+N. [M-303](playbook/inventario.feature) conserva il filtro passando tra Focus e Matrix. [M-580–594](anteprima/avvio-rapido.feature) usano sessioni e avvii simulati. |
| Comandi | [comandi UI](manuale/comandi-ui.feature) e [avvio rapido](anteprima/avvio-rapido.feature) coprono il registro della versione in prova. |

Il verificatore controlla gli esempi nelle quattro cartelle e confronta i comandi con [keys.ts](../../apps/desktop/src/keys.ts). La convalida di una procedura manuale non ne esegue le azioni.
