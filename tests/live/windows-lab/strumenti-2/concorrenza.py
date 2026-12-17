"""Concorrenza e integrità.  python -I concorrenza.py [insieme] [due_cartelle] [revisione] [interrotto]
  insieme       più sync_now nello stesso istante sulla stessa cartella dati
  due_cartelle  due cartelle dati di Mukade sullo stesso profilo, nello stesso istante
  revisione     due salvataggi con la stessa revisione: ne deve passare uno
  interrotto    il processo che applica viene ucciso a metà: il controllo successivo deve rimettere tutto a posto"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from prova import *
S5 = lab.LAB / "S5"
EXE = {"pi": NPM / "pi.cmd", "claude_code": NPM / "claude.cmd", "codex": NPM / "codex.cmd", "opencode": NPM / "opencode.cmd"}


def nuovo(nome, hs, dati="dati mukade"):
    base = S5 / nome; env = lab.ambiente(base / "casa (è)", prefix=NPM) | QUIETE; env["MUKADE_DATA_DIR"] = str(base / dati); Path(env["MUKADE_DATA_DIR"]).mkdir(parents=True, exist_ok=True)
    for h in hs:
        home = home_di(h, env); home.mkdir(parents=True, exist_ok=True)
        r = muk(nome, env, "save_target", {"revision": rev(nome, env), "target": {"id": h, "name": h, "harness": REG[h], "root": str(home), "executable": str(EXE[h]), "enabled": True}})
        if r["exit"]: print("save_target", h, r["stderr"])
    return base, env


def scegli(nome, base, env, hs, versione):
    sorgente(base, "alfa", versione)
    r = muk(nome, env, "save_plugin", {"revision": rev(nome, env), "plugin": plugin(base, "alfa", list(hs))})
    if r["exit"]: print("save_plugin", r["stderr"])


def parti(env, azione, carico=None):
    p = subprocess.Popen([str(lab.APP / "mukade.exe"), "plugins", azione, "--input", "-"], env=env, cwd=env["USERPROFILE"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    p.stdin.write(json.dumps(carico or {}).encode()); p.stdin.close(); p.stdin = None
    return p


def versioni(nome, env):
    r = muk(nome, env, "scan"); return {i["target"]: (i["completo"], [q[1] for q in i["plugin"] if "alfa" in q[0] or "installed" in q[0]], i["errore"]) for i in inventario(r["json"] or {})}


def voci_attivita(env): return [a for a in (leggi(dati_plugin(env) / "activity.json") or []) if isinstance(a, dict) and a.get("action") == "sync"] if isinstance(leggi(dati_plugin(env) / "activity.json"), list) else []


def insieme():
    hs = ("pi", "claude_code"); base, env = nuovo("insieme", hs); scegli("insieme", base, env, hs, "1.0.0")
    muk("insieme", env, "settings", {"revision": rev("insieme", env), "auto_sync": True})
    for giro, v in (("installazione", "1.0.0"), ("aggiornamento", "2.0.0")):
        sorgente(base, "alfa", v); ps = [parti(env, "sync_now", {"automatic": True}) for _ in range(5)]
        u = [(p.communicate(timeout=170), p.returncode) for p in ps]
        ver = versioni("insieme", env); applicate = [json.loads(o).get("applied") for (o, e), c in u if c == 0 and o.strip()]
        verifica("5.1", f"cinque sync_now insieme, {giro}: ogni modifica fatta una volta sola", all(x[0] and x[1] == [v] for x in ver.values()) and sum(a or 0 for a in applicate) == 2,
                 corto({"uscite": [c for _, c in u], "applicate": applicate, "errori": [e.decode("utf-8", "replace")[:160] for (o, e), c in u if c], "versioni": ver}, 900))


def due_cartelle():
    hs = ("pi",); base, env = nuovo("due cartelle", hs); env2 = env | {"MUKADE_DATA_DIR": str(base / "dati due")}; Path(env2["MUKADE_DATA_DIR"]).mkdir(exist_ok=True)
    muk("due", env2, "save_target", {"revision": rev("due", env2), "target": {"id": "pi", "name": "pi", "harness": "pi", "root": str(home_di("pi", env)), "executable": str(EXE["pi"]), "enabled": True}})
    for e in (env, env2): scegli("due", base, e, hs, "1.0.0"); muk("due", e, "settings", {"revision": rev("due", e), "auto_sync": True})
    ps = [parti(e, "sync_now", {"automatic": True}) for e in (env, env2)]; u = [(p.communicate(timeout=170), p.returncode) for p in ps]
    pac = (leggi(home_di("pi", env) / "settings.json") or {}).get("packages", [])
    verifica("5.2", "due cartelle dati insieme sullo stesso profilo: una sola copia installata, l'altra lo dice", len(pac) == 1, corto({"voci": pac, "uscite": [(c, e.decode("utf-8", "replace")[:200]) for (o, e), c in u], "blocchi": [[b for b in ((json.loads(o).get("plan") or {}).get("blockers") or [])] if o.strip() else None for (o, e), c in u]}, 1200))


def revisione():
    base, env = nuovo("revisione", ("pi",)); sorgente(base, "alfa", "1.0.0"); sorgente(base, "beta", "1.0.0"); r0 = rev("revisione", env)
    ps = [parti(env, "save_plugin", {"revision": r0, "plugin": plugin(base, n, ["pi"])}) for n in ("alfa", "beta")]
    u = [(p.communicate(timeout=60), p.returncode) for p in ps]; reg = leggi(dati_plugin(env) / "registry.json")
    verifica("5.3", "due salvataggi insieme con la stessa revisione: ne passa uno, l'altro è rifiutato e nulla si perde", sorted(c for _, c in u) == [0, 1] and len(reg["plugins"]) == 1 and reg["revision"] == r0 + 1, corto({"uscite": [(c, e.decode("utf-8", "replace")[:160]) for (o, e), c in u], "righe": [p["id"] for p in reg["plugins"]]}))


def interrotto():
    for h in ("claude_code", "codex", "opencode", "pi"):
        nome = f"interrotto {h}"; base, env = nuovo(nome, (h,)); scegli(nome, base, env, (h,), "1.0.0"); piano(nome, env)
        sorgente(base, "alfa", "2.0.0"); c, p, _ = piano(nome, env, applica=False); t = time.time(); a = parti(env, "apply", {"plan_id": p["id"]}); a.communicate(timeout=170); intero = time.time() - t
        for n, quota in enumerate((0.15, 0.35, 0.55, 0.75, 0.9)):
            v = ("1.0.0", "2.0.0")[n % 2]; sorgente(base, "alfa", v); c, p, _ = piano(nome, env, applica=False)
            if not ops(p): print("   niente da applicare", h, v, p.get("blockers")); continue
            a = parti(env, "apply", {"plan_id": p["id"]}); time.sleep(max(0.02, intero * quota))
            vivo = a.poll() is None
            if vivo:
                for q in famiglia(a.pid):
                    if q["ProcessId"] != a.pid and "Mukade Test" in (q["ExecutablePath"] or "") + (q["CommandLine"] or ""): subprocess.run(["taskkill", "/F", "/PID", str(q["ProcessId"])], capture_output=True)
                a.kill()
            a.communicate()
            s1 = versioni(nome, env); c, p, b = piano(nome, env); s2 = versioni(nome, env); c2, p2, _ = piano(nome, env, applica=False)
            verifica("5.4", f"{h}: apply ucciso al {int(quota * 100)}% verso la {v}: il giro dopo finisce il lavoro con una sola versione", s2.get(REG[h], s2.get(h, (0, 0, 0)))[:2] == (True, [v]) and not ops(p2) and not p2.get("blockers"),
                     corto({"ucciso mentre lavorava": vivo, "subito dopo": s1, "operazioni del giro dopo": ops(p), "apply": b and (b["exit"], b["stderr"][:300]), "alla fine": s2, "resta": ops(p2), "blocchi": p2.get("blockers")}, 1400))


def adottato():
    """5.5: ucciso a metà l'aggiornamento di una copia Claude adottata, con dentro un file della persona: niente si perde e il giro dopo finisce."""
    h, nome, intero = "claude_code", "adottato", None
    for quota in (None, 0.08, 0.2, 0.3, 0.4, 0.5, 0.6, 0.75, 0.9):
        if (S5 / nome).exists(): togli(S5 / nome)
        base, env = nuovo(nome, (h,)); scegli(nome, base, env, (h,), "1.0.0"); piano(nome, env); muk(nome, env, "remove_plugin", {"revision": rev(nome, env), "id": "prova-alfa"})
        voce = lambda: next((p for i in (muk(nome, env, "scan")["json"] or {}).get("inventory", []) for p in i["plugins"] if "alfa" in p["id"]), None)
        x = voce(); (Path(x["path"]) / "appunti miei.md").write_text("scritto dalla persona", "utf-8")
        r = muk(nome, env, "save_plugin", {"revision": rev(nome, env), "plugin": plugin(base, "alfa", [h]), "adopt": {"target_id": h, "native_id": x["id"]}}); sorgente(base, "alfa", "2.0.0"); c, p, _ = piano(nome, env, applica=False)
        if r["exit"] or len(ops(p)) != 1: verifica("5.5", "copia adottata pronta da aggiornare", False, corto({"errore": r["stderr"][:300], "ops": ops(p), "blocchi": p.get("blockers")})); return
        t = time.time(); a = parti(env, "apply", {"plan_id": p["id"]})
        if quota is None:
            o, e = a.communicate(timeout=170); intero = time.time() - t; x = voce()
            verifica("5.5", "copia Claude adottata con un file in più: l'aggiornamento riesce", a.returncode == 0 and x["version"] == "2.0.0", corto({"exit": a.returncode, "errore": e.decode("utf-8", "replace")[:300], "versione": x["version"], "secondi": round(intero, 1)})); continue
        time.sleep(max(0.02, intero * quota)); vivo = a.poll() is None
        if vivo:
            for q in famiglia(a.pid):
                if q["ProcessId"] != a.pid and "Mukade Test" in (q["ExecutablePath"] or "") + (q["CommandLine"] or ""): subprocess.run(["taskkill", "/F", "/PID", str(q["ProcessId"])], capture_output=True)
            a.kill()
        a.communicate(); sospeso = [f.name for f in (dati_plugin(env) / "recovery").glob("*.json")] if (dati_plugin(env) / "recovery").exists() else []
        x0 = voce(); r = muk(nome, env, "recover_sync"); x1 = voce(); miei = bool(x1 and (Path(x1["path"]) / "appunti miei.md").is_file())
        integra = bool(x1) and x1.get("present") is not False and (x1["version"], miei) in (("1.0.0", True), ("2.0.0", False))
        verifica("5.5", f"aggiornamento della copia adottata ucciso al {int(quota * 100)}%: dopo il ripristino c'è la 1.0.0 con i file della persona, o la 2.0.0 intera", integra,
                 corto({"ucciso mentre lavorava": vivo, "ripristino in sospeso": sospeso, "subito dopo": x0 and (x0["version"], x0.get("present")), "ripristino": (r["exit"], r["stderr"][:300], r["json"]), "versione": x1 and x1["version"], "file della persona": miei}, 1200))
        c, p, b = piano(nome, env); c2, p2, _ = piano(nome, env, applica=False); x2 = voce()
        verifica("5.5", f"ucciso al {int(quota * 100)}%: il giro dopo lascia la sola 2.0.0 e niente da rifare", x2 and x2["version"] == "2.0.0" and not ops(p2) and not p2.get("blockers"), corto({"operazioni": ops(p), "apply": b and (b["exit"], b["stderr"][:300]), "versione": x2 and x2["version"], "resta": ops(p2), "blocchi": p2.get("blockers")}, 900))


if __name__ == "__main__":
    for x in sys.argv[1:] or ("insieme", "due_cartelle", "revisione", "interrotto", "adottato"):
        if (S5 / {"insieme": "insieme", "due_cartelle": "due cartelle", "revisione": "revisione", "adottato": "adottato"}.get(x, "interrotto pi")).exists(): togli(S5) if len(sys.argv) < 2 else None
        print(f"#### {x} ({lab.ora()})", flush=True); globals()[x]()
