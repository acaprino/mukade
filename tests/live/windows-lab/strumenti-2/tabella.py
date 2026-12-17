"""Riassunto del registro: per ogni (programma, id, caso) vale l'ultima riga.  python -I tabella.py [PROGRAMMA] [FAIL|tutto]"""
import json, sys, collections
from pathlib import Path
sys.stdout.reconfigure(encoding="utf-8")
righe = {}
for r in Path(r"D:\Mukade Test\R019\prove\registro.jsonl").read_text("utf-8").splitlines():
    if r.strip(): x = json.loads(r); righe[(x.get("programma", "programma 0.1.9"), x["id"], x["caso"])] = x
quale = sys.argv[1] if len(sys.argv) > 1 else None; modo = sys.argv[2] if len(sys.argv) > 2 else "FAIL"
conti = collections.defaultdict(collections.Counter)
for (p, i, c), x in righe.items(): conti[(p, i)][x["stato"]] += 1
for (p, i), n in sorted(conti.items()):
    if quale in (None, p): print(f"{p:18} {i:6}", dict(n))
for (p, i, c), x in sorted(righe.items()):
    if quale in (None, p) and (modo == "tutto" or x["stato"] == "FAIL"): print(f"{x['quando'][11:]} {p} {i} {x['stato']} {c[:150]}")
