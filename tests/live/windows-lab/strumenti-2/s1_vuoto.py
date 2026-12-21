"""1.3 e 2.U: in un prefix npm vuoto Vago propone e fa l'installazione, Mukade la usa; poi Update, Repair e Uninstall con il programma in esecuzione su un ALTRO profilo.
  python -I s1_vuoto.py HARNESS...   (npm; un harness alla volta: alla fine il prefix torna vuoto)"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from s1 import *
import s2, s4
PREF = S1 / "npm sacrificabile È (1)"


def op(e, env, azione, h, *altro, limite=900):
    """Piano e conferma, come fa la finestra."""
    r = vago(f"{e} piano", env, azione, h, *altro, "--dry-run", "--json", limite=limite)
    if r["exit"]: return r, None
    return r, vago(e, env, azione, h, *altro, "--json", "--confirm", r["json"]["id"], limite=limite)


def copie(e, env, h):
    return [(i["status"], i["method"], i["version"], i.get("active"), i["executable"] and i["executable"]["path"] if isinstance(i["executable"], dict) else i["executable"]) for i in vago(e, env, "list", "--json")["json"]["installations"] if i["harness"] == h and i["status"] != "not_found"]


for h in sys.argv[1:] or H4:
    E = f"1.3 {h}"; env = casa(f"Casa vuota {h} (è)", prefix=PREF); altro = casa(f"Casa vuota {h} altro profilo", prefix=PREF)
    print(f"#### {h} ({lab.ora()}, liberi {libero_gb()} GB)", flush=True)
    esito("1.3", f"{h}: nessuna copia prima", "PASS" if not copie(E, env, h) else "FAIL", copie(E, env, h))
    senza = vago(f"{E} predefinito", env, "install", h, "--dry-run", "--json")
    pl = (senza["json"] or {}).get("plan") or {}
    esito("1.3", f"{h}: proposta predefinita di Vago (solo a secco)", "NOTA", corto({"exit": senza["exit"], "metodo": pl.get("method"), "passi": pl.get("steps"), "avvisi": pl.get("warnings"), "err": senza["stderr"][:300]}, 1200))
    r, c = op(f"{E} install", env, "install", h, "--method", "npm")
    qui = copie(E, env, h)
    if not verifica("1.3", f"{h}: installazione npm proposta e fatta da Vago in un prefix vuoto", c and not c["exit"] and len(qui) == 1 and qui[0][0] == "ok" and str(PREF) in qui[0][4], corto({"exit": (c or r)["exit"], "s": (c or r)["secondi"], "copie": qui, "errore": (c or r)["stderr"][-400:]}, 900)): continue
    s4.comprimi(PREF / "node_modules")
    p = profili(S1 / f"vuoto {h}", env, (h,)); t = scoperti("1.3", h, env, (h,))[h]
    if verifica("1.3", f"{h}: Mukade propone la copia appena installata", len(t) == 1 and str(PREF) in t[0]["executable"], corto(t, 500)):
        flusso("1.3", "vuoto", h, t[0]["executable"], t[0]["config_root"], env, [p[(h, "estraneo")]])
    # Il programma gira con un altro profilo: toglierlo o sostituirlo romperebbe quella sessione.
    configura(h, home_di(h, altro))
    for azione in ("update", "repair", "uninstall"):
        sessione(f"{E} altro profilo, prima", h, [PREF / f"{COMANDO[h]}.cmd"], altro, "Ciao", LAVORO)
        proc = s2.avvia(h, [PREF / f"{COMANDO[h]}.cmd"], altro, LAVORO, "Resta in attesa")
        try:
            r, c = op(f"2.U {h} {azione} in uso", env, azione, h)
            fam = [(q["Name"], corto(q["CommandLine"] or "", 160)) for q in famiglia(proc.pid)]
        finally:
            s2.FERMO.unlink(missing_ok=True)
            try: detto = proc.communicate(timeout=60)[0].decode("utf-8", "replace")
            except subprocess.TimeoutExpired: proc.kill(); detto = "non finito"
        dopo = copie(f"2.U {h} {azione}", env, h); cmd = PREF / f"{COMANDO[h]}.cmd"; v = corri(f"2.U {h} --version dopo {azione}", [cmd, "--version"], env, limite=60) if cmd.exists() else {"exit": "programma assente", "stdout": "", "stderr": ""}
        verifica("2.U", f"{h}: {azione} della copia npm in uso con un altro profilo è rifiutato prima di toccare i file", r["exit"] != 0 and "Close " in r["stderr"],
                 corto({"piano": (r["exit"], r["stderr"][:200]), "conferma": c and (c["exit"], c["stderr"][-500:]), "sessione in corso": (proc.returncode, corto(detto, 260)), "copie dopo": dopo, "--version dopo": (v["exit"], corto(v["stdout"] or v["stderr"], 160))}, 1500))
        resti = [x.name for d in (PREF / "node_modules", (PREF / "node_modules" / PACCHETTO[h]).parent) if d.exists() for x in d.iterdir() if x.name.startswith(".") and x.name != ".bin" and x.name != ".package-lock.json"]
        if resti: print("   cartelle temporanee di npm rimaste:", h, azione, resti)
        if not (PREF / f"{COMANDO[h]}.cmd").exists() and azione != "uninstall": op(f"{E} rimetti", env, "install", h, "--method", "npm")
    if copie(E, env, h):
        r, c = op(f"{E} uninstall", env, "uninstall", h)
        verifica("1.3", f"{h}: Uninstall con il programma chiuso, profilo conservato", c and not c["exit"] and not copie(E, env, h) and (home_di(h, env) / lab.SENTINELLA).exists() and not (PREF / "node_modules" / PACCHETTO[h]).exists(), corto({"exit": (c or r)["exit"], "errore": (c or r)["stderr"][-400:], "copie": copie(E, env, h)}))
    # Il programma non c'è più: il profilo salvato in Mukade si deve poter spegnere e rinominare lo stesso.
    ev = env | {"MUKADE_DATA_DIR": str(S1 / "vuoto" / h / "dati mukade")}
    salvati = (leggi(dati_plugin(ev) / "registry.json") or {}).get("targets") or []
    for x in salvati:
        r = muk(f"{E} spegni", ev, "save_target", {"revision": rev(E, ev), "target": x | {"enabled": False, "name": "Spento"}})
        verifica("1.3", f"{h}: dopo Uninstall il profilo di Mukade si può spegnere", r["exit"] == 0, corto({"exit": r["exit"], "errore": r["stderr"][:400], "programma": x["executable"], "esiste": Path(x["executable"]).exists()}, 700))
    if not salvati: print("   nessun profilo salvato trovato per", h, ev["MUKADE_DATA_DIR"])
    resti = [x.name for x in (PREF / "node_modules").rglob(".*") if x.is_dir() and x.name != ".bin"][:6] if (PREF / "node_modules").exists() else []
    print("   resti nel prefix:", [x.name for x in PREF.iterdir()], resti, "| liberi", libero_gb(), flush=True)
    for d in (PREF, S1 / f"Casa vuota {h} (è)", S1 / f"Casa vuota {h} altro profilo"): togli(d)
