"""Sezione 4 con la 0.1.9 (o con la dev): ogni variante riparte dallo stato0 fatto con la 0.1.8.
  python -I s4_giro.py a   aggiornata sul posto
  python -I s4_giro.py b   spostata, il vecchio launcher non è mai partito: Scan folder e Repair con la nuova
  python -I s4_giro.py c   spostata e già avviata col launcher 0.1.8: Scan folder e Repair con la nuova
  python -I s4_giro.py d   Repair sul posto con la nuova, poi spostata e avviata
  SOLO="pi codex" limita gli harness (le altre copie restano in A)."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from s4_stato0 import *
env = ambiente()
QUALI = tuple(os.environ.get("SOLO", " ".join(H4)).split())
DB_OC = "home/share/opencode/opencode.db"
VARIANTE = "?"
import prova


def verifica(ide, caso, *a): return prova.verifica(ide, f"[{VARIANTE}] {caso}", *a)
def esito(ide, caso, *a): return prova.esito(ide, f"[{VARIANTE}] {caso}", *a)


def breve(t):
    t = t if isinstance(t, str) else json.dumps(t, ensure_ascii=False)
    for r, n in ((A, "<A>"), (B, "<B>"), (C, "<C>"), (CASA, "<Casa>"), (S4, "<S4>")):
        s = str(r)
        for f in (s.replace("\\", "\\\\"), s, s.replace("\\", "/"), r.as_uri()):
            t = t.replace(f, n)
    return t.replace("\\\\?\\", "").replace("\\\\", "\\")


def copia(h, radice):
    return radice / NOMI[h]


def marcatore(h, radice):
    m = leggi(copia(h, radice) / "vago-portable.json")
    r = copia(h, radice) / ".vago"
    return {"last_location": breve(m.get("last_location") or ""), "id": (r / "id").read_text("utf-8").strip()[:8], "relocated": breve((r / "relocated").read_text("utf-8")) if (r / "relocated").exists() else None}


def installazioni(E, radice=None):
    j = vago(E, env, "list", "--json")["json"]
    return [i for i in (j or {}).get("installations", []) if i.get("kind") == "portable" and (radice is None or str(radice) in json.dumps(i, ensure_ascii=False).replace("\\\\", "\\"))]


def sessioni(h, radice):
    """{interna|esterna: (id, cwd registrata, file)} dal profilo della copia, senza aprirlo in scrittura."""
    c, viste = copia(h, radice), {}
    if h == "codex":
        righe = [(p["id"], p["cwd"], f) for f in sorted((c / "home/.codex/sessions").rglob("*.jsonl")) for p in [json.loads(f.read_text("utf-8").splitlines()[0])["payload"]]]
    elif h == "claude_code":
        righe = [(f.stem, next((json.loads(x).get("cwd") for x in f.read_text("utf-8").splitlines() if '"cwd"' in x), ""), f) for f in sorted((c / "home/projects").rglob("*.jsonl"))]
    elif h == "pi":
        righe = [(p["id"], p["cwd"], f) for f in sorted((c / "home/.pi/agent/sessions").rglob("*.jsonl")) for p in [json.loads(f.read_text("utf-8").splitlines()[0])]]
    else:
        righe = [(i, d, None) for i, d in interroga(c / DB_OC, "select id, directory from session_v2 order by time_created")]
    for i, cwd, f in righe:
        tipo = "interna" if cwd and "progetto interno" in cwd else "esterna"
        if f and f"Sessione {tipo} di {h}" not in f.read_text("utf-8"): continue  # non è quella fatta con la 0.1.8 per questa prova
        viste.setdefault(tipo, (i, cwd, f))
    return viste


def riapri(ide, E, h, radice, attese=("esterna", "interna")):
    """Riprende le sessioni fatte con la 0.1.8 e controlla che la loro storia arrivi al modello."""
    for tipo, (i, cwd, f) in sessioni(h, radice).items():
        if tipo not in attese: continue
        dove = ESTERNO if tipo == "esterna" else interno(h, radice)
        r = sessione(f"{E} riprendi {h} {tipo}", h, copia(h, radice) / ESEGUIBILE[h], env, "Continua", dove, str(f) if h == "pi" else i, limite=90)
        storia = any(f"Sessione {tipo} di {h}" in json.dumps(x["body"], ensure_ascii=False) for x in r["nuove"])
        ok = not r["exit"] and storia
        det = {"exit": r["exit"], "storia": storia, "cwd registrata": breve(cwd), "detto": corto(r["stdout"] or r["stderr"], 160)}
        if h == "pi" and tipo == "interna" and radice != A:
            esito(ide, f"{h}: sessione {tipo} dopo lo spostamento (trascrizione non riscritta per scelta)", "NOTA", corto(det, 500))
        else:
            verifica(ide, f"{h}: sessione {tipo} riaperta con la sua storia", ok, corto(det, 500))


def percorsi_db(h, radice):
    """I percorsi registrati nei database di Codex e OpenCode."""
    c = copia(h, radice); fuori = {}
    if h == "codex":
        for f in sorted((c / "home/.codex").rglob("state_*.sqlite")):
            fuori[f.name] = [(breve(a), breve(b)) for a, b in interroga(f, "select rollout_path, cwd from threads")]
    elif h == "opencode":
        f = c / DB_OC
        for tab, col in (("session", "directory"), ("session_v2", "directory"), ("project", "worktree")):
            try:
                fuori[f"{tab}.{col}"] = [breve(x) for (x,) in interroga(f, f"select {col} from {tab}")]
            except sqlite3.Error as e:
                fuori[f"{tab}.{col}"] = str(e)
    return fuori


def voci(h, radice):
    """Tutte le voci di prova-alfa scritte nella configurazione dell'harness: deve essercene una sola."""
    p = copia(h, radice) / HOME[h]
    if h == "pi":
        return [x if isinstance(x, str) else x.get("source") for x in (leggi(p / "settings.json") or {}).get("packages", [])]
    if h == "opencode":
        return (leggi(p / "opencode.json") or {}).get("plugins", [])
    if h == "claude_code":
        return [(k, y.get("version"), y.get("installPath")) for k, v in (leggi(p / "plugins/installed_plugins.json") or {}).get("plugins", {}).items() for y in v]
    return re.findall(r'(?m)^\[plugins\."([^"]+)"\]', (p / "config.toml").read_text("utf-8")) + [d.name for d in (p / "plugins/cache").glob("*/*/*") if d.is_dir()]


def inv(E, prog="nuovo"):
    r = muk(E, env, "scan", prog=prog)
    return {i["target"]: i for i in inventario(r["json"] or {})}, r


def plugin_a(ide, E, radice, versione, operazioni):
    """Porta la sorgente a `versione`, applica, e controlla ricevute, voci, modello e seconda sincronizzazione."""
    if operazioni is not None:
        sorgente(S4, "alfa", versione)
        c, p, a = piano(E, env)
        fatte = ops(p)
        verifica(ide, f"piano: {operazioni} alla {versione} su {len(QUALI)} copie, nessun blocco", c["exit"] == 0 and len(fatte) == len(QUALI) and {o[0] for o in fatte} == {operazioni} and not p.get("blockers") and a and not a["exit"],
                 breve({"operazioni": fatte, "blocchi": p.get("blockers"), "avvisi": p.get("warnings"), "apply": (a or c)["exit"], "errore": (a or c)["stderr"][:400]}))
    ora_, _ = inv(E)
    for h in QUALI:
        x = ora_.get(REG[h], {}); alfa = [q for q in x.get("plugin", []) if "alfa" in q[0] or q[3] or "installed" in q[0]]
        verifica(ide, f"{h}: inventario completo con la sola {versione}", x.get("completo") and [q[1] for q in alfa] == [versione], breve({"inventario": x, "voci": voci(h, radice)}))
        r = sessione(f"{E} skill {h} {versione}", h, copia(h, radice) / ESEGUIBILE[h], env, SKILL[h], ESTERNO, limite=90)
        verifica(ide, f"{h}: il modello riceve solo la {versione}", not r["exit"] and visto(r["marche"]) == versione, corto({"exit": r["exit"], "marche": r["marche"]["prova-alfa"], "detto": corto(r["stdout"] or r["stderr"], 200)}))
    prima = lab.foto([copia(h, radice) / HOME[h] for h in QUALI] + [dati_plugin(env)])
    r = muk(E, env, "sync_now"); c, p, _ = piano(E, env, applica=False)
    d = lab.confronta(prima, lab.foto([copia(h, radice) / HOME[h] for h in QUALI] + [dati_plugin(env)]))
    d = {k: [x for x in v if not re.search(r"activity|display-snapshot\.json|sync-status\.json|[\\/]plans[\\/]|\.lock", str(x))] for k, v in d.items()} if isinstance(d, dict) else d
    verifica(ide, f"sincronizzazione successiva idempotente alla {versione}", r["exit"] == 0 and not ops(p) and not p.get("blockers") and not any(d.values()), breve({"exit": r["exit"], "err": r["stderr"][:200], "operazioni": ops(p), "blocchi": p.get("blockers"), "disco": {k: v[:6] for k, v in d.items()}}))


def ripara(ide, E, h, radice):
    """Repair come dalla finestra: prima il piano, poi la conferma."""
    x = str(copia(h, radice) / ESEGUIBILE[h])
    r = vago(f"{E} {h} piano", env, "repair", x, "--dry-run", "--json")
    if r["exit"]:
        return verifica(ide, f"{h}: Repair", False, breve(r["stderr"][:500]))
    c = vago(f"{E} {h}", env, "repair", x, "--json", "--confirm", r["json"]["id"])
    shutil.rmtree(copia(h, radice) / "cache/npm/_cacache", ignore_errors=True)
    m = leggi(copia(h, radice) / "vago-portable.json")
    tieni = {v["argv"][0] for v in m["program"]["versions"].values()}
    for v in (copia(h, radice) / "versions").iterdir():
        if v.name not in tieni: print("   build non nel marcatore:", v.name)
    comprimi(copia(h, radice) / "versions")
    return verifica(ide, f"{h}: Repair", c["exit"] == 0, breve({"exit": c["exit"], "s": c["secondi"], "errore": c["stderr"][-300:] if c["exit"] else "", "marcatore": marcatore(h, radice), "liberi GB": libero_gb()}))


def elenco(ide, E, radice, stati, caso):
    tutte = installazioni(E); qui = [i for i in tutte if str(radice) in json.dumps(i, ensure_ascii=False).replace("\\\\", "\\")]
    righe = [(i["harness"], i["status"], i.get("moved"), breve(i.get("target") or ""), [breve(w) for w in i.get("warnings") or []]) for i in tutte]
    return verifica(ide, caso, len(qui) == 4 and len(tutte) == 4 and {i["status"] for i in qui} <= set(stati), corto(righe, 1200))


def registro_vago():
    return breve((CASA / "dati vago/portables.json").read_text("utf-8"))


def sposta(a, b, quali=H4):
    for r in (a, b): dentro(r)
    if set(quali) == set(H4):
        a.rename(b)
    else:
        b.mkdir(exist_ok=True)
        for h in quali: copia(h, a).rename(copia(h, b))


def variante_a():
    E = "S4a"; rifai()
    elenco("4.2", E, A, {"ok"}, "0.1.9 sul posto: quattro copie ok, senza avvisi di spostamento")
    for h in H4: riapri("4.6", E, h, A)
    plugin_a("4.8", E + " 1", A, "1.0.0", None)
    plugin_a("4.8", E + " 2", A, "2.0.0", "update")


def dopo(E, radice):
    """Ciò che deve valere dopo lo spostamento e il Repair, qualunque sia la strada."""
    elenco("4.3", E, radice, {"ok"}, "dopo Repair: quattro copie ok nella nuova cartella, nessuna voce della vecchia")
    for h in H4:
        x = percorsi_db(h, radice)
        if x: verifica("4.6", f"{h}: nessun percorso vecchio nel database", "<A>" not in json.dumps(x), corto(x, 900))
    plugin_a("4.8", E + " 1", radice, "1.0.0", None)
    for h in H4: riapri("4.6" if h == "codex" else "4.7", E, h, radice)
    plugin_a("4.9", E + " 2", radice, "2.0.0", "update")


def variante_b():
    E = "S4b"; rifai(); sposta(A, B)
    prima, r = inv(E); esito("4.10", "Mukade subito dopo lo spostamento, prima di Scan folder", "NOTA", breve({"exit": r["exit"], "errori": {k: v["errore"] for k, v in prima.items()}}))
    s = vago(E, env, "scan", str(B), "--json"); print("   scan exit", s["exit"], breve(s["stderr"])[:300]); print("   registro:", registro_vago()[:700])
    elenco("4.3", E, B, {"ok", "moved"}, "dopo Scan folder: quattro copie in B, le voci di A ritirate")
    for h in H4: print("   ", h, marcatore(h, B))
    ora_, r = inv(E); print("   inventario prima di Repair:", breve({k: (v["completo"], v["errore"]) for k, v in ora_.items()})[:900])
    for h in H4: ripara("4.3", E, h, B)
    dopo(E, B)


def variante_c():
    E = "S4c"; rifai(); sposta(A, B)
    for h in H4:
        r = corri(f"{E} vecchio launcher {h}", [copia(h, B) / ESEGUIBILE[h], "--version"], env, limite=60)
        s = sessione(f"{E} vecchio launcher {h} sessione", h, copia(h, B) / ESEGUIBILE[h], env, "Sessione col vecchio launcher", ESTERNO, limite=90)
        print("   ", h, "vecchio launcher in B: exit", r["exit"], corto(r["stdout"] or r["stderr"], 80), "| sessione", s["exit"], "|", marcatore(h, B))
    s = vago(E, env, "scan", str(B), "--json"); print("   scan exit", s["exit"], breve(s["stderr"])[:300])
    elenco("4.3", E, B, {"ok", "moved"}, "dopo Scan folder: quattro copie in B, le voci di A ritirate")
    i4 = installazioni(E, B); verifica("4.3", "avviso di cartella spostata ancora presente dopo l'avvio del vecchio launcher", all(i.get("moved") or any("epair" in w or "ove" in w for w in i.get("warnings") or []) for i in i4), corto([(i["harness"], i["status"], i.get("moved"), i.get("warnings")) for i in i4], 900))
    ora_, r = inv(E); print("   inventario prima di Repair:", breve({k: (v["completo"], v["errore"]) for k, v in ora_.items()})[:900])
    for h in H4: ripara("4.3", E, h, B)
    dopo(E, B)


def variante_d():
    E = "S4d"; rifai()
    for h in H4: ripara("4.2", E, h, A)
    sposta(A, B)
    for h in H4:
        r = corri(f"{E} nuovo launcher {h}", [copia(h, B) / ESEGUIBILE[h], "--version"], env, limite=60)
        verifica("4.2", f"{h}: avvio diretto da B col launcher aggiornato", r["exit"] == 0, breve({"detto": corto(r["stdout"] or r["stderr"], 200), "marcatore": marcatore(h, B)}))
    s = vago(E, env, "scan", str(B), "--json"); print("   scan exit", s["exit"], breve(s["stderr"])[:300])
    dopo(E, B)


if __name__ == "__main__":
    avvia_modello()
    for v in sys.argv[1:]:
        VARIANTE = v
        print(f"######## variante {v} ({lab.ora()}, liberi {libero_gb()} GB)"); globals()[f"variante_{v}"]()
        print(f"######## fine {v} ({lab.ora()}, liberi {libero_gb()} GB)")
