"""Clean vero sulle copie in B: toglie le build lasciate da Repair, la copia continua a funzionare."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from s4_giro import *
E = "S4b clean vero"
for h in sys.argv[2:]:
    x = copia(h, B); prima = lab.foto([x / HOME[h]]); g = libero_gb(); attesa = sys.argv[1]
    if len(list((x / "versions").iterdir())) > 1:
        r = vago(f"{E} {h} piano", env, "clean", str(x / ESEGUIBILE[h]), "--dry-run", "--json")
        if r["exit"]: print(h, "piano", breve(r["stderr"])[:300]); continue
        c = vago(f"{E} {h}", env, "clean", str(x / ESEGUIBILE[h]), "--json", "--confirm", r["json"]["id"])
    else: r = c = {"exit": 0, "secondi": "già fatto", "stderr": ""}
    d = lab.confronta(prima, lab.foto([x / HOME[h]]))
    print(h, "piano", r["secondi"], "s | conferma exit", c["exit"], c["secondi"], "s |", breve(c["stderr"])[-200:], "| build rimaste", [v.name for v in (x / "versions").iterdir()], "| liberi", g, "->", libero_gb(), "| profilo cambiato:", {k: [breve(q) for q in v][:4] for k, v in d.items() if v}, flush=True)
    s = sessione(f"{E} {h} dopo", h, x / ESEGUIBILE[h], env, SKILL[h], ESTERNO, limite=90)
    verifica("2.C", f"{h}: Clean toglie la build rimasta da Repair e la copia funziona ancora", c["exit"] == 0 and len(list((x / "versions").iterdir())) == 1 and visto(s["marche"]) == attesa, {"piano s": r["secondi"], "conferma s": c["secondi"], "marche": s["marche"]["prova-alfa"], "exit": s["exit"], "detto": corto(s["stdout"] or s["stderr"], 200)})
