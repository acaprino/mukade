"""4.P: il profilo di una copia npm viene spostato a mano e il suo percorso corretto in Mukade; poi il plugin passa alla 2.0.0.
Deve restare una sola copia, la 2.0.0, ed è quella che riceve il modello.  python -I profilo_spostato.py [HARNESS...]"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from concorrenza import *
S = lab.LAB / "S6"; LAV = S / "Progetto di prova (è)"


def nuova_radice(h, home):
    r = home.parent / "spostato È (due)"; return r / "opencode" if h == "opencode" else r


def vede(E, h, env, root, versione):
    configura(h, root); s = sessione(E, h, EXE[h], env_profilo(h, env, root), SKILL[h], LAV, limite=90)
    return s, visto(s["marche"])


for h in sys.argv[1:] or H4:
    nome = f"spostato {h}"; base = S / nome
    if base.exists(): togli(base)
    LAV.mkdir(parents=True, exist_ok=True); base = S / nome; import concorrenza; concorrenza.S5 = S
    base, env = nuovo(nome, (h,)); scegli(nome, base, env, (h,), "1.0.0"); muk(nome, env, "settings", {"revision": rev(nome, env), "auto_sync": True}); piano(nome, env)
    home = home_di(h, env); s, v = vede(f"{nome} prima", h, env, home, "1.0.0")
    nuova = nuova_radice(h, home); nuova.parent.mkdir(parents=True, exist_ok=True); home.rename(nuova)
    r = muk(nome, env, "save_target", {"revision": rev(nome, env), "target": {"id": h, "name": h, "harness": REG[h], "root": str(nuova), "executable": str(EXE[h]), "enabled": True}})
    sorgente(base, "alfa", "2.0.0"); c, p, _ = piano(nome, env, applica=False)
    stato = {"prima": v, "salvataggio": (r["exit"], r["stderr"][:200]), "operazioni": ops(p), "blocchi": p.get("blockers"), "avvisi": p.get("warnings"), "ricevute": [k[0] for k in ricevute(env)]}
    a = muk(nome, env, "sync_now", {"automatic": True}); x = versioni(nome, env)
    stato["sync automatica"] = {"exit": a["exit"], "applicate": (a["json"] or {}).get("applied"), "inventario": x}
    doppioni = len([1 for i in inventario(muk(nome, env, "scan")["json"] or {}) for q in i["plugin"] if "alfa" in q[0] or "installed" in q[0]])
    verifica("4.P", f"{h}: la sincronizzazione automatica dopo lo spostamento non aggiunge una seconda copia", doppioni == 1, corto(stato, 1400))
    for q in [q for i in inventario(muk(nome, env, "scan")["json"] or {}) for q in i["plugin"] if ("alfa" in q[0] or "installed" in q[0]) and not q[3]][:1]:
        riga = next(g for g in leggi(dati_plugin(env) / "registry.json")["plugins"] if g["id"] == "prova-alfa")
        if not ricevute(env):
            r = muk(nome, env, "save_plugin", {"revision": rev(nome, env), "plugin": riga, "adopt": {"target_id": h, "native_id": q[0]}}); stato = {"adozione": (r["exit"], r["stderr"][:300])}
    c, p, a = piano(nome, env); c2, p2, _ = piano(nome, env, applica=False); s, v = vede(f"{nome} dopo", h, env, nuova, "2.0.0")
    tutte = [(q[0][-50:], q[1], q[3]) for i in inventario(muk(nome, env, "scan")["json"] or {}) for q in i["plugin"] if "alfa" in q[0] or "installed" in q[0]]
    verifica("4.P", f"{h}: alla fine una sola copia 2.0.0, quella che riceve il modello, e niente da rifare", len(tutte) == 1 and tutte[0][1] == "2.0.0" and v == "2.0.0" and not ops(p2) and not p2.get("blockers"),
             corto(stato | {"copie": tutte, "modello": v, "marche": s["marche"]["prova-alfa"], "operazioni fatte": ops(p), "lasciate fuori": ((a or {}).get("json") or {}).get("left_out"), "blocchi": p.get("blockers"), "resta": ops(p2), "blocchi dopo": p2.get("blockers")}, 1500))
