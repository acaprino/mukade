"""Sezione 1: launcher npm, nativi, portabili e ordine del PATH, con i quattro harness veri.  python -I s1.py PROVA..."""
import sys, winreg
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from prova import *
S1 = lab.LAB / "S1"
LAVORO = S1 / "Progetto di prova (è)"


def casa(nome, prefix=None, path=()):
    return lab.ambiente(S1 / nome, path=path, prefix=prefix) | QUIETE


def con_path(env, *prima, senza_npm=True):
    resto = [p for p in env["PATH"].split(os.pathsep) if not senza_npm or p != env["npm_config_prefix"]]
    return env | {"PATH": os.pathsep.join([str(p) for p in prima] + resto)}


def profili(base, env, harness=H4):
    """Un profilo predefinito e uno estraneo per harness, ciascuno con la sua sentinella."""
    tutti = {}
    for h in harness:
        for nome, p in (("predefinito", home_di(h, env)), ("estraneo", base / "profili estranei" / f"{h} (altro) è 日本" / ("opencode" if h == "opencode" else "."))):
            p = Path(os.path.normpath(p)); p.mkdir(parents=True, exist_ok=True)
            (p / lab.SENTINELLA).write_text(f"Sentinella {h} {nome}\n", "utf-8")
            tutti[(h, nome)] = p
    return tutti


def flusso(ide, nome, h, exe, root, env, altri, avvio=None, sessioni=True):
    """save_target → scan → 1.0.0 → 2.0.0 → seconda sincronizzazione → sessione vera; gli altri profili non devono cambiare."""
    base = S1 / nome / h
    env = env | {"MUKADE_DATA_DIR": str(base / "dati mukade")}
    Path(env["MUKADE_DATA_DIR"]).mkdir(parents=True, exist_ok=True)
    e, root = f"{ide} {nome} {h}", dentro(root)
    sentinella = (root / lab.SENTINELLA).read_text("utf-8") if (root / lab.SENTINELLA).exists() else None
    r = muk(e, env, "save_target", {"revision": rev(e, env), "target": {"id": "t", "name": f"Profilo {h}", "harness": REG[h], "root": str(root), "executable": str(exe), "enabled": True}})
    if r["exit"]:
        return verifica(ide, f"{nome} · {h}: salvataggio di {Path(exe).name}", False, r["stderr"].strip())
    for n, t in (("alfa", ["t"]), ("beta", [])):
        sorgente(base, n, "1.0.0")
        r = muk(e, env, "save_plugin", {"revision": rev(e, env), "plugin": plugin(base, n, t)})
        if r["exit"]:
            return verifica(ide, f"{nome} · {h}: plugin {n}", False, r["stderr"].strip())
    s = muk(e, env, "scan"); inv = inventario(s["json"] or {})
    ok = verifica(ide, f"{nome} · {h}: inventario con {Path(exe).name}", not s["exit"] and inv and inv[0]["completo"], corto(inv or s["stderr"], 300))
    if not ok:
        return False
    prima_altri = lab.foto(altri)
    buono = True
    for versione in ("1.0.0", "2.0.0"):
        sorgente(base, "alfa", versione)
        c, p, a = piano(e, env)
        inv = inventario((a or {}).get("json") or {})
        viste = [x[1] for i in inv for x in i["plugin"] if x[3]]
        buono &= verifica(ide, f"{nome} · {h}: installa {versione}", bool(a) and not a["exit"] and viste == [versione] and ricevute(env).get(("t", "prova-alfa"), {}).get("version") == versione,
                          corto({"operazioni": ops(p), "blocchi": p.get("blockers"), "inventario": viste, "errore": (a or c)["stderr"].strip()[:300]}, 500))
        if sessioni and buono:
            configura(h, root)
            x = sessione(f"{e} sessione {versione}", h, avvio or exe, env_profilo(h, env, root), SKILL[h], LAVORO)
            buono &= verifica(ide, f"{nome} · {h}: il modello riceve solo la {versione}", not x["exit"] and visto(x["marche"]) == versione, corto({"exit": x["exit"], "marche": x["marche"]["prova-alfa"], "detto": (x["stdout"] or x["stderr"])[-200:]}))
    foto_root = lab.foto([root]); st = leggi(dati_plugin(env) / "receipts.json")
    c, p, a = piano(e, env)
    d = lab.confronta(foto_root, lab.foto([root]))
    buono &= verifica(ide, f"{nome} · {h}: seconda sincronizzazione senza modifiche", not p.get("operations") and not p.get("blockers") and not any(d.values()) and st == leggi(dati_plugin(env) / "receipts.json"), corto({"operazioni": ops(p), "blocchi": p.get("blockers"), "disco": {k: v[:4] for k, v in d.items() if v}}))
    d = lab.confronta(prima_altri, lab.foto(altri))
    uguale = sentinella is None or (root / lab.SENTINELLA).read_text("utf-8") == sentinella
    buono &= verifica("1.11", f"{nome} · {h}: {len(altri)} profili non scelti e sentinelle intatti", not any(d.values()) and uguale, corto({k: v[:6] for k, v in d.items() if v}))
    return buono


def scoperti(ide, nome, env, harness=H4):
    r = muk(f"{ide} {nome}", env, "discover")
    return {h: [t for t in r["json"] if t["harness"] == REG[h]] for h in harness}


def npm():
    """1.1, 1.2, 1.4: i launcher npm come li propone Mukade."""
    env = casa("Casa npm", prefix=NPM); p = profili(S1 / "npm", env)
    u8 = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; "
    for h in H4:
        c = COMANDO[h]; uscite = {}
        for come, argv in {".cmd": [NPM / f"{c}.cmd"], ".ps1": [PS, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", NPM / f"{c}.ps1"], "where": [PS, "-NoProfile", "-Command", u8 + f"(Get-Command {c} -All).Source"]}.items():
            r = corri(f"1.1 {c} {come}", argv + ([] if come == "where" else ["--version"]), env)
            uscite[come] = (r["exit"], r["stdout"].strip().replace("\r\n", " | ")[:200])
        verifica("1.1", f"{h}: avvio dei launcher npm", all(v[0] == 0 for v in uscite.values()), corto(uscite))
    r = vago("1.2", env, "list", "--json"); righe = [c for c in r["json"]["installations"] if c["status"] != "not_found"]
    verifica("1.2", "vago list: quattro copie npm, attive, versione e profilo giusti", len(righe) == 4 and all(c["method"] == "npm" and c["active"] and c["version"] for c in righe) and all(Path(next(c for c in righe if c["harness"] == h)["config"]["path"]) == home_di(h, env) for h in H4),
             corto([(c["harness"], c["method"], c["status"], c["version"], c["config"]["path"]) for c in righe], 900))
    for c in righe:
        d = vago("1.2", env, "describe", c["target"], "--json")
        if d["exit"] or d["json"]["installation"]["executable"] != c["executable"]:
            esito("1.2", f"describe {c['target']}", "FAIL", d["stderr"])
    t = scoperti("1.4", "npm", env)
    for h in os.environ.get("SOLO", " ".join(H4)).split():
        altri = [x for k, x in p.items() if k != (h, "predefinito")]
        if len(t[h]) != 1:
            verifica("1.4", f"npm · {h}: una riga proposta", False, corto(t[h])); continue
        flusso("1.4", "npm", h, t[h][0]["executable"], t[h][0]["config_root"], env, altri)


def invalidi():
    """1.4b: launcher che Mukade non può avviare: rifiutati al salvataggio, senza scrivere nel profilo."""
    env = casa("Casa npm", prefix=NPM); base = S1 / "launcher invalidi"; base.mkdir(parents=True, exist_ok=True)
    env = env | {"MUKADE_DATA_DIR": str(base / "dati mukade")}; Path(env["MUKADE_DATA_DIR"]).mkdir(exist_ok=True)
    finto = base / "finti"; finto.mkdir(exist_ok=True)
    for n, testo in {"codex.cmd": "@echo off\r\nnode altro.js %*\r\n", "claude.cmd": "@echo off\r\n", "codex.bat": "@echo off\r\n", "claude.ps1": "exit 0\n", "vuoto.exe": ""}.items():
        (finto / n).write_text(testo, "utf-8")
    prove = [(h, NPM / f"{COMANDO[h]}.ps1", "ps1 di npm") for h in ("codex", "claude_code")] + [(h, NPM / COMANDO[h], "senza estensione") for h in ("codex", "claude_code")]
    prove += [("codex", finto / "codex.cmd", "cmd che non è di npm"), ("claude_code", finto / "claude.cmd", "cmd senza pacchetto"), ("codex", finto / "codex.bat", ".bat"), ("claude_code", finto / "claude.ps1", ".ps1 qualunque"),
              ("codex", finto / "assente.exe", "file assente"), ("claude_code", NPM / "codex.cmd", "launcher di un altro harness"), ("codex", NPM / "claude.cmd", "launcher di un altro harness"), ("codex", finto, "una cartella"), ("claude_code", finto / "vuoto.exe", "exe vuoto")]
    for h, exe, come in prove:
        root = base / "profilo"; root.mkdir(exist_ok=True); prima = lab.foto([root])
        r = muk("1.4b", env, "save_target", {"revision": rev("1.4b", env), "target": {"id": "t", "name": "T", "harness": REG[h], "root": str(root), "executable": str(exe), "enabled": True}})
        if r["exit"]:
            buono, detto = True, r["stderr"].strip()
        else:  # salvato: almeno l'inventario deve spiegare il perché, senza scrivere
            s = muk("1.4b", env, "scan"); i = inventario(s["json"] or {})
            buono, detto = False, f"salvato; inventario: {corto(i, 240)}"
            muk("1.4b", env, "remove_target", {"revision": rev("1.4b", env), "id": "t"})
        verifica("1.4b", f"{h}: {come} rifiutato al salvataggio", buono and not any(lab.confronta(prima, lab.foto([root])).values()), detto)


def nativi(nome="Casa nativa è 日本"):
    """Le distribuzioni native nelle cartelle dei produttori, con una copia vera degli eseguibili (niente collegamenti fisici: i controlli dei file aperti li vedrebbero)."""
    env = casa(nome, prefix=S1 / nome / "npm vuoto"); home, local = Path(env["USERPROFILE"]), Path(env["LOCALAPPDATA"])
    claude = home / ".local/bin/claude.exe"
    if not claude.exists():
        claude.parent.mkdir(parents=True); os.link(CLAUDE_EXE, claude)
        v = home / ".local/share/claude/versions"; v.mkdir(parents=True); os.link(CLAUDE_EXE, v / "2.1.351")
        rel = Path(env["CODEX_HOME"]) / "packages/standalone/releases/0.178.0-x86_64-pc-windows-msvc"
        shutil.copytree(CODEX_PACK, rel, copy_function=os.link)
        bin_ = local / "Programs/OpenAI/Codex"; bin_.mkdir(parents=True)
        import _winapi; _winapi.CreateJunction(str(rel / "bin"), str(bin_ / "bin"))
    return env, claude, local / "Programs/OpenAI/Codex/bin/codex.exe"


def nativo():
    """1.5, 1.6, 1.7: nativi da soli e insieme a npm nei due ordini del PATH."""
    env0, claude, codex = nativi()
    for ide, nome, env in (("1.5", "solo nativi", con_path(env0, claude.parent, codex.parent)), ("1.6", "nativo prima di npm", con_path(env0 | {"npm_config_prefix": str(NPM)}, claude.parent, codex.parent, NPM)),
                           ("1.7", "npm prima del nativo", con_path(env0 | {"npm_config_prefix": str(NPM)}, NPM, claude.parent, codex.parent))):
        p = profili(S1 / nome, env, ("codex", "claude_code"))
        r = vago(ide, env, "list", "--json"); righe = [c for c in r["json"]["installations"] if c["harness"] in ("codex", "claude_code") and c["status"] != "not_found"]
        print("\n##", nome, *[f"\n   vago: {c['harness']} {c['method']} {c['status']} {'attiva ' if c['active'] else ''}{(c['executable'] or {}).get('path')}" for c in righe])
        t = scoperti(ide, nome, env, ("codex", "claude_code"))
        for h in ("codex", "claude_code"):
            print("   mukade propone", h, [x["executable"] for x in t[h]])
            attesi = 1 if ide == "1.5" else 2
            verifica(ide, f"{nome} · {h}: proposte tutte le copie ({attesi}), la prima è quella attiva", len(t[h]) == attesi and (t[h][0]["executable"].lower().endswith(".cmd") == (ide == "1.7")), corto([x["executable"] for x in t[h]], 600))
            for n in range(attesi):
                # Un profilo nuovo per ogni copia: due Mukade con dati diversi non si passano le ricevute.
                nuovo = S1 / nome / f"profilo {h} {n + 1} è 日本"; nuovo.mkdir(parents=True, exist_ok=True)
                (nuovo / lab.SENTINELLA).write_text(f"Sentinella {nome} {h} {n + 1}\n", "utf-8")
                ev = env_profilo(h, env, nuovo); x = scoperti(ide, f"{nome} {n + 1}", ev, (h,))[h][n]
                verifica(ide, f"{nome} {n + 1} · {h}: il profilo proposto è quello dell'ambiente", Path(x["config_root"]) == nuovo, x["config_root"])
                flusso(ide, f"{nome} {n + 1}", h, x["executable"], x["config_root"], ev, list(p.values()))


def portabili():
    """1.8, 1.9, 1.10: copie portabili nel PATH, registrate e no, e scelte con il proprio profilo."""
    import s4
    radice = next(r for r in (s4.A, s4.B, s4.C) if (r / s4.NOMI["pi"] / "versions").exists())
    copie = {h: radice / s4.NOMI[h] for h in H4}
    for nome, registrate in (("registrate", True), ("non registrate", False)):
        env = casa(f"Casa portabili {nome}", prefix=S1 / f"Casa portabili {nome}" / "npm vuoto")
        if registrate:
            env["VAGO_PORTABLES_FILE"] = str(s4.CASA / "dati vago/portables.json")
        env = con_path(env, *copie.values())
        p = profili(S1 / f"portabili {nome}", env)
        r = vago("1.8", env, "list", "--json"); righe = [c for c in r["json"]["installations"] if c["status"] != "not_found"]
        for h in H4:
            mie = [c for c in righe if c["harness"] == h]
            giuste = [c for c in mie if c["kind"] == "portable" and c["method"] == "portable" and Path(c["home"]["path"]).is_relative_to(copie[h])]
            # Una copia che il registro non conosce si aggiunge con Scan folder (docs/usage/managing-harnesses.md): fino ad allora non deve passare per copia di sistema.
            verifica("1.8", f"{nome} · {h}: il launcher nel PATH " + ("è riconosciuto come copia portabile, una volta sola" if registrate else "non passa per copia di sistema"), (len(mie) == 1 and len(giuste) == 1) if registrate else not mie, corto([(c["kind"], c["method"], c["status"], c["version"], c["home"]["path"], (c["executable"] or {}).get("path")) for c in mie], 700))
        t = scoperti("1.9", nome, env)
        for h in H4:
            proprio = copie[h] / s4.HOME[h]
            print("   mukade propone", h, [(x["executable"], x["config_root"]) for x in t[h]])
            verifica("1.9", f"{nome} · {h}: " + ("proposto solo il profilo della copia" if registrate else "nessun profilo sbagliato proposto"), (len(t[h]) == 1 and Path(t[h][0]["config_root"]) == proprio) if registrate else not t[h], corto([x["config_root"] for x in t[h]]))
            e = f"1.9 {nome} {h}"; ev = env | {"MUKADE_DATA_DIR": str(S1 / f"portabili {nome}" / f"dati {h}")}; Path(ev["MUKADE_DATA_DIR"]).mkdir(parents=True, exist_ok=True)
            prima = lab.foto([proprio, *p.values()], salta=("plugins",))
            r = muk(e, ev, "save_target", {"revision": rev(e, ev), "target": {"id": "t", "name": "T", "harness": REG[h], "root": str(p[(h, "predefinito")]), "executable": str(copie[h] / s4.ESEGUIBILE[h]), "enabled": True}})
            verifica("1.9", f"{nome} · {h}: launcher portabile con il profilo di sistema rifiutato, nessuna scrittura", r["exit"] != 0 and not any(lab.confronta(prima, lab.foto([proprio, *p.values()], salta=("plugins",))).values()), r["stderr"].strip())


if __name__ == "__main__":
    for x in sys.argv[1:]:
        print(f"\n######## {x}  ({lab.ora()}, liberi {libero_gb()} GB)"); globals()[x]()
