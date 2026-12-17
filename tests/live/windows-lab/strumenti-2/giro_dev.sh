#!/bin/bash
# Il giro sulla build dev: i casi falliti con la 0.1.9 e i controlli di regressione, uno alla volta.
#   PROGRAMMA="D:/Mukade Test/programma dev-<commit>/Mukade" bash giro_dev.sh uno|due|tre|quattro
cd "/d/Mukade Test/strumenti-2"; [ -n "$PROGRAMMA" ] || { echo "manca PROGRAMMA"; exit 2; }
P="python -I -X utf8"
case "$1" in
uno) bash catena.sh "dev-invalidi|$P s1.py invalidi" "dev-assente|$P cartella_assente.py" "dev-rimessa|$P tolta_rimessa.py" "dev-copiato|$P tolta_rimessa.py copiato" "dev-spostato|$P profilo_spostato.py" "dev-spenta|$P spenta.py" "dev-limiti|$P s2.py limiti" ;;
due) bash catena.sh "dev-s4b|$P s4_giro.py b" "dev-gemelli|$P s4_extra.py gemelli" "dev-doppia|$P s4_extra.py doppia" "dev-ritorno|$P s4_extra.py ritorno" "dev-ritorno-auto|$P s4_extra.py ritorno_auto" "dev-ritorno-due|$P s4_extra.py ritorno_due" "dev-riuso|$P s4_extra.py riuso" "dev-adozione|$P s4_extra.py adozione" "dev-s4a|$P s4_giro.py a" "dev-s4c|$P s4_giro.py c" "dev-s4d|$P s4_giro.py d" ;;
tre) for h in codex claude_code opencode pi; do bash catena.sh "dev-s2-npm-$h|$P s2.py npm $h" "dev-s2-portabile-$h|$P s2.py portabile $h" || exit; done; bash catena.sh "dev-reset|$P s2_reset.py" "dev-conc|$P concorrenza.py insieme due_cartelle revisione interrotto" "dev-s1-npm|$P s1.py npm" "dev-s1-nativo|$P s1.py nativo" "dev-s1-portabili|$P s1.py portabili" ;;
quattro) bash catena.sh "dev-vuoto-codex|$P s1_vuoto.py codex" "dev-vuoto-claude|$P s1_vuoto.py claude_code" "dev-vuoto-opencode|$P s1_vuoto.py opencode" "dev-vuoto-pi|$P s1_vuoto.py pi" ;;
esac
