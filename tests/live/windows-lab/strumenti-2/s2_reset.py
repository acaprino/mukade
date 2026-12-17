"""2.R: Reset e Clean veri su profili sacrificabili di copie npm, sempre dopo l'anteprima.  python -I s2_reset.py [HARNESS...]"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from s1 import *
S1R = lab.LAB / "S2r"


def op(e, env, azione, h):
    r = vago(f"{e} piano", env, azione, h, "--dry-run", "--json")
    return (r, None) if r["exit"] else (r, vago(e, env, azione, h, "--json", "--confirm", r["json"]["id"]))


def voci(r):
    pl = (r["json"] or {}).get("plan") or r["json"] or {}
    return pl.get("items") or pl.get("entries") or [], pl


for h in sys.argv[1:] or H4:
    base = S1R / h
    if base.exists(): togli(base)
    env = lab.ambiente(base / "Casa È 日本 (reset)", prefix=NPM) | QUIETE; altro = lab.ambiente(base / "Casa altra", prefix=NPM) | QUIETE
    home, home2 = home_di(h, env), home_di(h, altro); E = f"2.R {h}"; print(f"#### {h} ({lab.ora()})", flush=True)
    for p in (home, home2): p.mkdir(parents=True, exist_ok=True); configura(h, p); (p / lab.SENTINELLA).write_text("sentinella\n", "utf-8")
    exe = NPM / f"{COMANDO[h]}.cmd"; ev = env | {"MUKADE_DATA_DIR": str(base / "dati mukade")}; Path(ev["MUKADE_DATA_DIR"]).mkdir(parents=True, exist_ok=True)
    muk(E, ev, "save_target", {"revision": rev(E, ev), "target": {"id": "t", "name": "Reset", "harness": REG[h], "root": str(home), "executable": str(exe), "enabled": True}})
    sorgente(base, "alfa", "1.0.0"); muk(E, ev, "save_plugin", {"revision": rev(E, ev), "plugin": plugin(base, "alfa", ["t"])}); piano(E, ev)
    for e in (env, altro): sessione(f"{E} sessione", h, exe, e, "Ciao", LAVORO)
    casa_prima = lab.foto([Path(env["USERPROFILE"])]); altra = lab.foto([Path(altro["USERPROFILE"])]); npm_prima = sorted(x.name for x in NPM.iterdir())
    r = vago(f"{E} clean piano", env, "clean", h, "--dry-run", "--json"); r2 = vago(f"{E} reset piano", env, "reset", h, "--dry-run", "--json")
    d = {k: [x for x in v if "PowerShell" not in str(x)] for k, v in lab.confronta(casa_prima, lab.foto([Path(env["USERPROFILE"])])).items()}; vuoto = "No verified disposable entries" in r["stderr"]
    verifica("2.R", f"{h}: le anteprime di Clean e Reset non cambiano nulla", (r["exit"] == 0 or vuoto) and r2["exit"] == 0 and not any(d.values()), corto({"clean": (r["exit"], r["stderr"][:200]), "reset": (r2["exit"], r2["stderr"][:200]), "disco": {k: v[:4] for k, v in d.items() if v}}, 700))
    r, c = op(f"{E} clean", env, "clean", h); v = sessione(f"{E} dopo clean", h, exe, env, "Ciao", LAVORO)
    verifica("2.R", f"{h}: Clean vero, sentinella e plugin restano e il programma funziona", (vuoto or c and not c["exit"]) and (home / lab.SENTINELLA).exists() and not v["exit"] and [x[1] for i in inventario(muk(E, ev, "scan")["json"] or {}) for x in i["plugin"] if x[3]] == ["1.0.0"],
             corto({"exit": (c or r)["exit"], "errore": (c or r)["stderr"][-300:], "sessione": v["exit"]}, 600))
    r, c = op(f"{E} reset", env, "reset", h)
    if r["exit"]: esito("2.R", f"{h}: Reset", "NOTA", corto({"rifiutato": r["stderr"][:400]})); continue
    resta = sorted(str(x.relative_to(home)) for x in home.rglob("*") if x.is_file())[:8] if home.exists() else "cartella tolta"
    verifica("2.R", f"{h}: Reset vero, il profilo è vuoto e il programma resta", c and not c["exit"] and not (home / lab.SENTINELLA).exists() and exe.exists() and sorted(x.name for x in NPM.iterdir()) == npm_prima, corto({"exit": c and c["exit"], "errore": c and c["stderr"][-300:], "resta": resta, "passi": voci(r)[1].get("steps")}, 900))
    d = lab.confronta(altra, lab.foto([Path(altro["USERPROFILE"])])); verifica("2.R", f"{h}: l'altro profilo è intatto dopo Clean e Reset", not any(d.values()), corto({k: x[:4] for k, x in d.items() if x}))
    # Reset toglie anche i plugin: Mukade lo dice e li rimette solo nel profilo scelto.
    s = muk(E, ev, "scan"); i = inventario(s["json"] or {}); c, p, a = piano(E, ev); i2 = inventario((a or {}).get("json") or {}); c2, p2, _ = piano(E, ev, applica=False)
    if home.exists(): configura(h, home)
    v = sessione(f"{E} dopo reset", h, exe, env, SKILL[h], LAVORO) if home.exists() else {"exit": "profilo assente", "marche": {}, "stdout": "", "stderr": ""}
    verifica("2.R", f"{h}: dopo Reset la sincronizzazione rimette il plugin una volta sola e il modello lo riceve", a and not a["exit"] and [x[1] for k in i2 for x in k["plugin"] if x[3]] == ["1.0.0"] and not ops(p2) and not p2.get("blockers") and not v["exit"] and visto(v["marche"]) == "1.0.0",
             corto({"inventario subito dopo": i, "operazioni": ops(p), "blocchi": p.get("blockers"), "apply": a and (a["exit"], a["stderr"][:300]), "resta": ops(p2), "blocchi dopo": p2.get("blockers"), "sessione": v["exit"]}, 1400))
