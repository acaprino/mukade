#!/bin/bash
# Esegue una prova alla volta, un registro per ciascuna.  bash catena.sh "nome|comando" ...
cd "/d/Mukade Test/strumenti-2"; L="/d/Mukade Test/${GIRO:-R019}/prove/log"; mkdir -p "$L"; export BREVE=1
for x in "$@"; do [ "$(df -m /d | awk 'NR==2{print $4}')" -lt 900 ] && { echo "$(date +%H:%M:%S) fermata: meno di 900 MB liberi su D:"; exit 3; }; n="${x%%|*}"; c="${x#*|}"; echo "$(date +%H:%M:%S) inizio $n"; eval "$c" > "$L/$n.txt" 2>&1; e=$?; echo "$(date +%H:%M:%S) fine $n exit $e | $(tail -1 "$L/$n.txt" | cut -c1-200)"; done
