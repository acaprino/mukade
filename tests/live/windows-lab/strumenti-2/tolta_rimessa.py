"""1.X: la riga viene tolta dalla lista e riaggiunta (con un id nuovo, come fa la finestra) quando la sorgente è alla 2.0.0.
La copia 1.0.0 resta installata: Mukade non deve metterne una seconda accanto senza dirlo.  python -I tolta_rimessa.py [HARNESS...]
4.Q: il profilo viene copiato, non spostato, e la copia scelta in Mukade: l'originale non deve cambiare.  python -I tolta_rimessa.py copiato [HARNESS...]"""
import sys, shutil
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from concorrenza import *
import concorrenza
S = lab.LAB / "S7"; LAV = S / "Progetto di prova (è)"


def vede(E, h, env, root):
    configura(h, root); s = sessione(E, h, EXE[h], env_profilo(h, env, root), SKILL[h], LAV, limite=90); return s, visto(s["marche"])


def copie(nome, env, h):
    return [q for i in inventario(muk(nome, env, "scan")["json"] or {}) if i["target"] == h for q in i["plugin"] if "alfa" in q[0] or "installed" in q[0]]


def prepara(nome, h):
    base = S / nome; concorrenza.S5 = S
    if base.exists(): togli(base)
    LAV.mkdir(parents=True, exist_ok=True); base, env = nuovo(nome, (h,)); sorgente(base, "alfa", "1.0.0")
    return base, env


def salva(nome, env, base, h, ide, adotta=None):
    return muk(nome, env, "save_plugin", {"revision": rev(nome, env), "plugin": plugin(base, "alfa", [h]) | {"id": ide}} | ({"adopt": adotta} if adotta else {}))


def rimessa(h):
    nome = f"rimessa {h}"; base, env = prepara(nome, h); salva(nome, env, base, h, "riga-uno"); piano(nome, env)
    muk(nome, env, "settings", {"revision": rev(nome, env), "auto_sync": True}); home = home_di(h, env); _, prima = vede(f"{nome} prima", h, env, home)
    muk(nome, env, "remove_plugin", {"revision": rev(nome, env), "id": "riga-uno"}); sorgente(base, "alfa", "2.0.0"); r = salva(nome, env, base, h, "riga-due")
    c, p, _ = piano(nome, env, applica=False); a = muk(nome, env, "sync_now", {"automatic": True}); dopo = copie(nome, env, h); _, modello = vede(f"{nome} dopo", h, env, home)
    stato = {"prima": prima, "salvataggio": (r["exit"], r["stderr"][:200]), "operazioni": ops(p), "blocchi": p.get("blockers"), "avvisi": p.get("warnings"), "sync": (a["exit"], (a["json"] or {}).get("applied")), "copie": [(q[0][-60:], q[1], q[3]) for q in dopo], "modello": modello}
    verifica("1.X", f"{h}: la sincronizzazione automatica non aggiunge una seconda copia del plugin riaggiunto", len(dopo) == 1 and not a["exit"], corto(stato, 1500))
    detto = " ".join((p.get("blockers") or []) + (p.get("warnings") or [])); verifica("1.X", f"{h}: il controllo dice che una copia c'è già", bool(detto), corto(detto, 500))
    libere = [q for q in dopo if not q[3]]
    if len(dopo) == 1 and libere:
        r = salva(nome, env, base, h, "riga-due", {"target_id": h, "native_id": libere[0][0]}); c, p, a = piano(nome, env); c2, p2, _ = piano(nome, env, applica=False); fine = copie(nome, env, h); _, modello = vede(f"{nome} adottata", h, env, home)
        verifica("1.X", f"{h}: adottata la copia, resta una sola versione, la 2.0.0, e il modello la riceve", len(fine) == 1 and fine[0][1] == "2.0.0" and modello == "2.0.0" and not ops(p2) and not p2.get("blockers"),
                 corto({"adozione": (r["exit"], r["stderr"][:300]), "operazioni": ops(p), "blocchi": p.get("blockers"), "lasciate fuori": ((a or {}).get("json") or {}).get("left_out"), "copie": [(q[0][-60:], q[1], q[3]) for q in fine], "modello": modello, "resta": ops(p2)}, 1500))


def copiato(h):
    nome = f"copiato {h}"; base, env = prepara(nome, h); salva(nome, env, base, h, "riga-uno"); piano(nome, env); home = home_di(h, env); _, prima = vede(f"{nome} prima", h, env, home)
    due = home.parent / "copia È (due)"; due = due / "opencode" if h == "opencode" else due; shutil.copytree(home, due, symlinks=True)
    r = muk(nome, env, "save_target", {"revision": rev(nome, env), "target": {"id": "due", "name": "due", "harness": REG[h], "root": str(due), "executable": str(EXE[h]), "enabled": True}})
    r2 = muk(nome, env, "save_plugin", {"revision": rev(nome, env), "plugin": next(g for g in leggi(dati_plugin(env) / "registry.json")["plugins"] if g["id"] == "riga-uno") | {"targets": [h, "due"]}})
    foto = lab.foto([home]); cartella = leggi(home / "settings.json") if h == "pi" else None
    c, p, a = piano(nome, env); d = lab.confronta(foto, lab.foto([home])); stato = {"salvataggi": (r["exit"], r2["exit"], (r["stderr"] + r2["stderr"])[:200]), "operazioni": ops(p), "blocchi": p.get("blockers"), "avvisi": p.get("warnings"), "apply": a and (a["exit"], a["stderr"][:200])}
    libere = [q for q in copie(nome, env, "due") if not q[3]]
    if p.get("blockers") and libere:
        riga = next(g for g in leggi(dati_plugin(env) / "registry.json")["plugins"] if g["id"] == "riga-uno")
        r = muk(nome, env, "save_plugin", {"revision": rev(nome, env), "plugin": riga, "adopt": {"target_id": "due", "native_id": libere[0][0]}}); stato["adozione"] = (r["exit"], r["stderr"][:300])
    sorgente(base, "alfa", "2.0.0"); riga = next(g for g in leggi(dati_plugin(env) / "registry.json")["plugins"] if g["id"] == "riga-uno")
    muk(nome, env, "save_plugin", {"revision": rev(nome, env), "plugin": riga | {"targets": ["due"]}}); foto = lab.foto([home]); c, p, a = piano(nome, env); d = lab.confronta(foto, lab.foto([home]))
    una, due_ = copie(nome, env, h), copie(nome, env, "due"); _, m1 = vede(f"{nome} originale", h, env, home); _, m2 = vede(f"{nome} copia", h, env, due)
    stato |= {"aggiornamento della copia": ops(p), "blocchi ora": p.get("blockers"), "lasciate fuori": ((a or {}).get("json") or {}).get("left_out"), "originale": [(q[1], q[3]) for q in una], "copia": [(q[0][-40:], q[1], q[3]) for q in due_], "modello": {"originale": m1, "copia": m2}, "disco dell'originale": {k: v[:4] for k, v in d.items() if v}}
    verifica("4.Q", f"{h}: aggiornando la copia del profilo, l'originale resta alla 1.0.0 e funziona", m1 == "1.0.0" and not any(d.values()), corto(stato, 1800))
    verifica("4.Q", f"{h}: la copia del profilo ha una sola versione, la 2.0.0, quella che riceve il modello", len(due_) == 1 and due_[0][1] == "2.0.0" and m2 == "2.0.0", corto({k: stato[k] for k in ("copia", "modello", "blocchi ora", "lasciate fuori")} | {"adozione": stato.get("adozione")}, 900))


if __name__ == "__main__":
    q = sys.argv[1:]; f = copiato if q[:1] == ["copiato"] else rimessa; q = q[1:] if f is copiato else q
    for h in q or H4: f(h)
