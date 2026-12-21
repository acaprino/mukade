"""1.I: due profili dello stesso harness, stessa riga. Uno viene lasciato fuori (deselezionato o disabilitato), la sorgente passa alla 2.0.0 e si sincronizza:
il profilo lasciato fuori deve continuare a dare al modello la 1.0.0.  python -I isolamento.py [deselezionato|disabilitato] [HARNESS...]"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from tolta_rimessa import *
import tolta_rimessa
MODI = ("deselezionato", "disabilitato")


def due_profili(nome, h):
    base, env = prepara(nome, h); home = home_di(h, env); due = home.parent / "secondo È (due)"; due = due / "opencode" if h == "opencode" else due; due.mkdir(parents=True)
    r = muk(nome, env, "save_target", {"revision": rev(nome, env), "target": {"id": "due", "name": "due", "harness": REG[h], "root": str(due), "executable": str(EXE[h]), "enabled": True}})
    r2 = muk(nome, env, "save_plugin", {"revision": rev(nome, env), "plugin": plugin(base, "alfa", [h, "due"]) | {"id": "riga-uno"}})
    if r["exit"] or r2["exit"]: print("preparazione", r["stderr"][:300], r2["stderr"][:300])
    return base, env, home, due


def isola(modo, h):
    nome = f"isola {h} {modo}"; base, env, home, due = due_profili(nome, h); c, p, a = piano(nome, env)
    _, u1 = vede(f"{nome} uno prima", h, env, home); _, d1 = vede(f"{nome} due prima", h, env, due)
    sorgente(base, "alfa", "2.0.0"); reg = leggi(dati_plugin(env) / "registry.json")
    if modo == "deselezionato": r = muk(nome, env, "save_plugin", {"revision": rev(nome, env), "plugin": next(g for g in reg["plugins"] if g["id"] == "riga-uno") | {"targets": [h]}})
    else: r = muk(nome, env, "save_target", {"revision": rev(nome, env), "target": next(t for t in reg["targets"] if t["id"] == "due") | {"enabled": False}})
    foto = lab.foto([due]); c, p2, a2 = piano(nome, env); d = lab.confronta(foto, lab.foto([due]))
    _, u2 = vede(f"{nome} uno dopo", h, env, home); _, d2 = vede(f"{nome} due dopo", h, env, due)
    stato = {"prima": {"uno": u1, "due": d1}, "scelta": (r["exit"], r["stderr"][:200]), "operazioni": ops(p2), "apply": a2 and (a2["exit"], a2["stderr"][:200]), "dopo": {"uno": u2, "due": d2}, "disco di due": {k: v[:4] for k, v in d.items() if v}, "copie": {t: [(q[1], q[3]) for q in copie(nome, env, t)] for t in (h, "due")}}
    verifica("1.I", f"{h}: un secondo profilo {modo} resta alla 1.0.0 per il modello quando l'altro passa alla 2.0.0", u1 == d1 == "1.0.0" and u2 == "2.0.0" and d2 == "1.0.0" and not any(d.values()), corto(stato, 1500))


if __name__ == "__main__":
    q = sys.argv[1:]; modi = [m for m in q if m in MODI] or MODI; hs = [h for h in q if h in H4] or H4
    for h in hs:
        for m in modi: isola(m, h)
