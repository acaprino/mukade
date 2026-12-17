"""Sezione 4, dopo una variante finita con le copie in B e la 2.0.0:
  python -I s4_extra.py riuso      la vecchia cartella A torna a esistere: prima con file estranei, poi con una nuova copia portabile
  python -I s4_extra.py ritorno    la 0.1.8 sui dati già migrati, solo su un doppione sacrificabile
  python -I s4_extra.py adozione   plugin già installato su più profili: adozione di un profilo alla volta, poi aggiornamento"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from s4_giro import *
import s4_giro


def conferma(E, env, azione, x):
    r = vago(f"{E} piano", env, azione, str(x), "--dry-run", "--json")
    return r if r["exit"] else vago(E, env, azione, str(x), "--json", "--confirm", r["json"]["id"])


def riuso(nuova="opencode"):
    E = "S4 riuso"; verifica("4.11", "A non è mai stata ricreata", not A.exists())
    for h in H4:
        for f in ("documenti/nota.txt", "home/estraneo.txt", "tesi.txt"): lab.scrivi(copia(h, A) / f, f"file estraneo di {h}\n")
    prima = lab.foto([A]); id_b = {h: marcatore(h, B)["id"] for h in H4}
    elenco("4.13", E, B, {"ok"}, "A ricreata con file estranei: l'elenco resta quello di B")
    for h in H4:
        for a in ("clean", "reset", "repair"):
            r = vago(f"{E} {h}", env, a, str(copia(h, B) / ESEGUIBILE[h]), "--dry-run", "--json")
            verifica("4.13", f"{h}: {a} (a secco) su B con A ricreata", r["exit"] == 0, breve(r["stderr"][:300]))
    c = conferma(f"{E} clean codex", env, "clean", copia("codex", B) / ESEGUIBILE["codex"])
    verifica("4.13", "codex: clean vero su B con A ricreata", c["exit"] == 0, breve(c["stderr"][-300:]))
    s = vago(E, env, "scan", str(A), "--json"); print("   scan di A con soli file estranei:", s["exit"], breve(s["stderr"] or s["stdout"])[:240])
    plugin_a("4.12", E, B, "2.0.0", None)
    verifica("4.12", "i file estranei in A sono intatti", not any(lab.confronta(prima, lab.foto([A])).values()), corto(lab.confronta(prima, lab.foto([A])), 500))
    # La vecchia posizione ospita ora una copia nuova, con un'altra identità.
    h = nuova; togli(copia(h, A)); fatta = crea(h, A, prog="nuovo", env=env)
    if not verifica("4.12", f"{h}: nuova copia portabile creata nella vecchia posizione", fatta and marcatore(h, A)["id"] != id_b[h], corto({"A": marcatore(h, A), "B": id_b[h]})): return
    tutte = installazioni(E); verifica("4.12", f"{h}: la nuova copia e quella di B sono due voci distinte", len(tutte) == 5 and sum(i["harness"] == h for i in tutte) == 2, corto([(i["harness"], i["status"], breve(i["target"])) for i in tutte], 700))
    nuovo_p = copia(h, A) / HOME[h]; foto_n = lab.foto([nuovo_p])
    x, r = inv(E); c, p, _ = piano(E, env, applica=False); reg = leggi(dati_plugin(env) / "registry.json")
    t = next(t for t in reg["targets"] if t["id"] == REG[h])
    verifica("4.12", f"{h}: il profilo salvato segue ancora la copia di B", str(B) in t["root"] and x[REG[h]]["completo"] and not ops(p) and not p.get("blockers"), breve({"root": t["root"], "inventario": x[REG[h]], "operazioni": ops(p), "blocchi": p.get("blockers")}))
    # Plugin solo sulla copia nuova: B non cambia.
    foto_b = lab.foto([copia(k, B) / HOME[k] for k in H4])
    r = muk(E, env, "save_target", {"revision": rev(E, env), "target": {"id": "nuova", "name": "Copia nuova", "harness": REG[h], "root": str(nuovo_p), "executable": str(copia(h, A) / ESEGUIBILE[h]), "enabled": True}})
    sorgente(S4, "beta", "1.0.0"); r2 = muk(E, env, "save_plugin", {"revision": rev(E, env), "plugin": plugin(S4, "beta", ["nuova"])})
    c, p, a = piano(E, env)
    d = lab.confronta(foto_b, lab.foto([copia(k, B) / HOME[k] for k in H4]))
    verifica("4.12", f"{h}: beta installato soltanto nella copia nuova, profili di B intatti", not r["exit"] and not r2["exit"] and a and not a["exit"] and [o[1:3] for o in ops(p)] == [("prova-beta", "nuova")] and not any(d.values()) and any(lab.confronta(foto_n, lab.foto([nuovo_p])).values()), breve({"errori": [r["stderr"][:200], r2["stderr"][:200], (a or c)["stderr"][:200]], "operazioni": ops(p), "cambiati in B": {k: v[:4] for k, v in d.items()}}))
    r = muk(E, env, "save_plugin", {"revision": rev(E, env), "plugin": plugin(S4, "beta", [])}); r2 = muk(E, env, "remove_target", {"revision": rev(E, env), "id": "nuova"})
    foto_b = lab.foto([copia(k, B) / HOME[k] for k in H4])
    u = conferma(f"{E} uninstall nuova", env, "uninstall", copia(h, A) / ESEGUIBILE[h]); tutte = installazioni(E)
    verifica("4.12", f"{h}: disinstallata la copia nuova, le quattro di B restano", u["exit"] == 0 and not copia(h, A).exists() and len(tutte) == 4 and {i["status"] for i in tutte} == {"ok"} and not any(lab.confronta(foto_b, lab.foto([copia(k, B) / HOME[k] for k in H4])).values()), breve({"uninstall": [u["exit"], u["stderr"][-300:]], "resta A": copia(h, A).exists(), "voci": [(i["harness"], i["status"]) for i in tutte], "deseleziona": r["stderr"][:150], "togli profilo": r2["stderr"][:150]}))
    muk(E, env, "sync_now"); piano(E, env, applica=False)  # la riga beta è stata risalvata senza build: il primo controllo la completa e riscrive registry.json
    plugin_a("4.12", E + " fine", B, "2.0.0", None)
    togli(A)


def secchi():
    """4.13: clean, reset e repair a secco di Pi su B, con A ricreata con file estranei e nient'altro che legga le cartelle."""
    E = "S4 secchi"; nuova = not A.exists()
    if nuova:
        for f in ("documenti/nota.txt", "home/estraneo.txt", "tesi.txt"): lab.scrivi(copia("pi", A) / f, "file estraneo di pi\n")
    for n in (1, 2, 3):
        for a in ("clean", "reset", "repair"):
            r = vago(f"{E} pi", env, a, str(copia("pi", B) / ESEGUIBILE["pi"]), "--dry-run", "--json"); verifica("4.13", f"pi: {a} (a secco) su B con A ricreata, giro {n}", r["exit"] == 0, breve(r["stderr"][:300]))
    if nuova: togli(A)


def doppia():
    """4.12: la sincronizzazione ripetuta non cambia nulla, né nei profili né nei dati di Mukade."""
    E = "S4 doppia"; piano(E, env); dove = [copia(h, B) / HOME[h] for h in H4] + [dati_plugin(env) / "registry.json", dati_plugin(env) / "receipts.json"]
    foto = lab.foto(dove); c, p, a = piano(E, env); r = muk(E, env, "sync_now", {"automatic": True}); d = lab.confronta(foto, lab.foto(dove))
    verifica("4.12", "due sincronizzazioni di fila: la seconda non cambia profili, registro e ricevute", not ops(p) and not p.get("blockers") and not r["exit"] and not any(d.values()), breve({"operazioni": ops(p), "blocchi": p.get("blockers"), "cambiati": {k: [str(x) for x in v[:4]] for k, v in d.items() if v}}))


def duplica(da, a):
    """Doppione: profili e dati copiati davvero; i programmi con collegamenti fisici, che non occupano spazio."""
    def uno(x, y): (os.link if "versions" in Path(x).relative_to(da).parts[1:2] else shutil.copy2)(x, y)
    shutil.copytree(da, dentro(a), symlinks=True, copy_function=uno, ignore=shutil.ignore_patterns("INetCache", "INetCookies", "History"))


def ritorno():
    E = "S4 ritorno 0.1.8"; OB, OC = S4 / "originale B", S4 / "originale Casa"
    B.rename(OB); CASA.rename(OC)
    try:
        duplica(OB, B); duplica(OC, CASA)
        firma = lab.foto([OB / NOMI[h] / HOME[h] for h in H4] + [OC / "dati mukade", OC / "dati vago"])
        prima = {h: voci(h, B) for h in H4}
        r = muk(E, env, "registry", prog="vecchio"); verifica("4.R", "la 0.1.8 legge il registro scritto dalla 0.1.9", r["exit"] == 0 and len((r["json"] or {}).get("targets", [])) == 4, corto(r["stderr"][:300] or [list(t) for t in r["json"]["targets"]], 600))
        v = vago(E, env, "list", "--json", prog="vecchio"); esito("4.R", "elenco di Vago 0.1.8 sulle copie riparate", "NOTA", corto([(i["harness"], i["status"], i.get("moved"), breve(i["target"])) for i in (v["json"] or {}).get("installations", []) if i.get("kind") == "portable"], 700))
        i, r = inv(E, "vecchio"); esito("4.R", "inventario della 0.1.8", "NOTA", breve({k: (x["completo"], x["errore"], [(q[0][-60:], q[1], q[3]) for q in x["plugin"]]) for k, x in i.items()}))
        c, p, a = piano(E, env, prog="vecchio")
        esito("4.R", "la 0.1.8 propone e applica", "NOTA", breve({"operazioni": ops(p), "blocchi": p.get("blockers"), "apply": a and (a["exit"], a["stderr"][:300])}))
        poi = {h: voci(h, B) for h in H4}
        esito("4.R", "voci del plugin dopo la 0.1.8", "NOTA", breve({h: {"prima": len(prima[h]), "dopo": len(poi[h]), "voci": poi[h]} for h in H4}))
        for h in H4:
            s = sessione(f"{E} skill {h}", h, copia(h, B) / ESEGUIBILE[h], env, SKILL[h], ESTERNO, limite=90)
            esito("4.R", f"{h}: che cosa riceve il modello dopo la 0.1.8", "NOTA", corto({"exit": s["exit"], "marche": s["marche"]["prova-alfa"], "detto": corto(s["stdout"] or s["stderr"], 160)}))
        # Di nuovo avanti, alla versione in prova.
        x, r = inv(E); c, p, a = piano(E, env); c2, p2, _ = piano(E, env, applica=False)
        fin = {h: voci(h, B) for h in H4}; x2, _ = inv(E)
        verifica("4.R", "tornando alla nuova: una sola versione per copia, nessuna operazione rimasta", all([q[1] for q in x2[REG[h]]["plugin"] if "alfa" in q[0] or "installed" in q[0]] == ["2.0.0"] for h in H4) and not ops(p2) and not p2.get("blockers"),
                 breve({"prima operazione": ops(p), "blocchi": p.get("blockers"), "apply": a and (a["exit"], a["stderr"][:200]), "resta": ops(p2), "blocchi dopo": p2.get("blockers"), "inventario": {k: [(q[0][-50:], q[1], q[3]) for q in v["plugin"]] for k, v in x2.items()}, "voci": fin}))
        verifica("4.R", "gli originali non sono stati toccati", not any(lab.confronta(firma, lab.foto([OB / NOMI[h] / HOME[h] for h in H4] + [OC / "dati mukade", OC / "dati vago"])).values()))
    finally:
        togli(B); togli(CASA); OB.rename(B); OC.rename(CASA)


def ritorno_auto():
    """4.R: la 0.1.8 sincronizza da sola su un duplicato dei dati già migrati; poi torna la versione in prova."""
    E = "S4 ritorno automatico"; OB, OC = S4 / "originale B", S4 / "originale Casa"
    B.rename(OB); CASA.rename(OC)
    try:
        duplica(OB, B); duplica(OC, CASA)
        muk(E, env, "scan", prog="vecchio"); r = muk(E, env, "sync_now", {"automatic": True}, prog="vecchio")
        esito("4.R", "la 0.1.8 sincronizza da sola sui dati migrati", "NOTA", breve({"exit": r["exit"], "errore": r["stderr"][:300], "applicate": (r["json"] or {}).get("applied"), "voci": {h: len(voci(h, B)) for h in H4}}))
        muk(E, env, "scan"); r = muk(E, env, "sync_now", {"automatic": True}); c, p, _ = piano(E, env, applica=False); x, _ = inv(E)
        esito("4.R", "poi sincronizza la nuova", "NOTA", breve({"applicate": (r["json"] or {}).get("applied"), "operazioni": ops(p), "blocchi": p.get("blockers"), "avvisi": [str(w)[:300] for w in p.get("warnings") or []], "inventario": {k: [(q[0][-40:], q[1], q[3]) for q in v["plugin"]] for k, v in x.items()}, "voci": {h: voci(h, B) for h in H4}}))
        for h in H4:
            s = sessione(f"{E} skill {h}", h, copia(h, B) / ESEGUIBILE[h], env, SKILL[h], ESTERNO, limite=90)
            verifica("4.R", f"{h}: dopo l'andata e il ritorno automatici il modello riceve la 2.0.0", not s["exit"] and s["marche"]["prova-alfa"]["contenuto"] == ["2.0.0"], corto({"exit": s["exit"], "marche": s["marche"]["prova-alfa"]}))
    finally:
        togli(B); togli(CASA); OB.rename(B); OC.rename(CASA)


def ritorno_due():
    """4.R, caso peggiore: con i soli Pi e OpenCode attivi nessun blocco ferma la 0.1.8, che sincronizza da sola sui dati migrati."""
    E = "S4 ritorno due"; OB, OC = S4 / "originale B", S4 / "originale Casa"
    B.rename(OB); CASA.rename(OC)
    try:
        duplica(OB, B); duplica(OC, CASA)
        for t in leggi(dati_plugin(env) / "registry.json")["targets"]:
            if t["harness"] in ("codex", "claude-code"): muk(E, env, "save_target", {"revision": rev(E, env), "target": t | {"enabled": False}})
        prima = {h: voci(h, B) for h in ("pi", "opencode")}
        muk(E, env, "scan", prog="vecchio"); r = muk(E, env, "sync_now", {"automatic": True}, prog="vecchio"); poi = {h: voci(h, B) for h in ("pi", "opencode")}
        esito("4.R", "soli Pi e OpenCode: la 0.1.8 sincronizza da sola sui dati migrati", "NOTA", breve({"exit": r["exit"], "errore": r["stderr"][:300], "applicate": (r["json"] or {}).get("applied"), "stato sync": {k: v for k, v in ((r["json"] or {}).get("sync") or {}).items() if k in ("pending", "blockers", "errors", "warnings", "status")}, "piano sync": ops(((r["json"] or {}).get("sync") or {}).get("plan") or {}), "prima": {h: len(v) for h, v in prima.items()}, "dopo": {h: len(v) for h, v in poi.items()}, "voci": poi}))
        c, p, a = piano(E, env, prog="vecchio"); poi = {h: voci(h, B) for h in ("pi", "opencode")}
        esito("4.R", "soli Pi e OpenCode: Sync premuto nella 0.1.8", "NOTA", breve({"operazioni": ops(p), "apply": a and (a["exit"], a["stderr"][:300]), "voci": poi}))
        muk(E, env, "scan"); r = muk(E, env, "sync_now", {"automatic": True}); c, p, _ = piano(E, env, applica=False); x, _ = inv(E); fin = {h: voci(h, B) for h in ("pi", "opencode")}
        esito("4.R", "soli Pi e OpenCode: poi sincronizza la nuova", "NOTA", breve({"applicate": (r["json"] or {}).get("applied"), "operazioni": ops(p), "blocchi": p.get("blockers"), "avvisi": [str(w)[:300] for w in p.get("warnings") or []], "inventario": {k: [(q[0][-60:], q[1], q[3]) for q in v["plugin"]] for k, v in x.items() if k in ("pi", "opencode")}, "voci": {h: len(v) for h, v in fin.items()}}))
        for h in ("pi", "opencode"):
            s = sessione(f"{E} skill {h}", h, copia(h, B) / ESEGUIBILE[h], env, SKILL[h], ESTERNO, limite=90)
            esito("4.R", f"{h}: che cosa riceve il modello alla fine", "NOTA", corto({"exit": s["exit"], "marche": s["marche"]["prova-alfa"]}))
            verifica("4.R", f"{h}: dopo l'andata e il ritorno una sola copia, o un avviso", len(fin[h]) == 1 or bool(p.get("warnings")) or bool(p.get("blockers")), breve({"voci": fin[h], "avvisi": p.get("warnings"), "blocchi": p.get("blockers")}))
    finally:
        togli(B); togli(CASA); OB.rename(B); OC.rename(CASA)


def fermi(p):
    """Le copie già presenti che il piano ferma: un blocco, o l'avviso di una copia doppia."""
    return len(p.get("blockers") or []) + sum(o.get("kind") == "duplicate_plugin" for o in p.get("overlaps") or [])


def adozione():
    E = "S4 adozione"; env2 = env | {"MUKADE_DATA_DIR": str(CASA / "dati mukade due")}; togli(CASA / "dati mukade due"); (CASA / "dati mukade due").mkdir()
    v2 = lab.PLUGIN / "versioni-2"
    if not (v2 / "alfa-2.1.0").exists():
        shutil.copytree(v2 / "alfa-2.0.0", v2 / "alfa-2.1.0")
        for f in (v2 / "alfa-2.1.0").rglob("*"):
            if f.is_file(): f.write_text(f.read_text("utf-8").replace("2.0.0", "2.1.0"), "utf-8")
    for x in muk(E, env2, "discover")["json"]:
        if str(B) in x["executable"].replace("\\\\?\\", ""): muk(E, env2, "save_target", {"revision": rev(E, env2), "target": {"id": x["harness"], "name": x["name"], "harness": x["harness"], "root": x["config_root"], "executable": x["executable"], "enabled": True}})
    tutti = [REG[h] for h in H4]; riga = plugin(S4, "alfa", tutti)
    r = muk(E, env2, "save_plugin", {"revision": rev(E, env2), "plugin": riga}); c, p, _ = piano(E, env2, applica=False)
    verifica("4.A", "copie già presenti e non gestite: un blocco o un avviso per profilo", not r["exit"] and fermi(p) == 4, breve({"operazioni": ops(p), "blocchi": p.get("blockers"), "avvisi": p.get("warnings"), "errore": r["stderr"][:200]}))
    foto = lab.foto([copia(h, B) / HOME[h] for h in H4]); r = muk(E, env2, "sync_now", {"automatic": True}); d = lab.confronta(foto, lab.foto([copia(h, B) / HOME[h] for h in H4]))
    verifica("4.A", "la sincronizzazione automatica non tocca i profili con copie di un'altra cartella dati", not r["exit"] and not any(d.values()), breve({"exit": r["exit"], "errore": r["stderr"][:200], "applicate": (r["json"] or {}).get("applied"), "cambiati": {k: [str(q) for q in v[:4]] for k, v in d.items() if v}}))
    foto = lab.foto([copia(h, B) / HOME[h] for h in H4])
    for n, h in enumerate(H4, 1):
        i, _ = piano(E, env2, applica=False)[0], None; x, _ = inv_di(E, env2)
        nativo = next(q[0] for q in x[REG[h]]["plugin"] if "alfa" in q[0] or "installed" in q[0])
        r = muk(E, env2, "save_plugin", {"revision": rev(E, env2), "plugin": riga, "adopt": {"target_id": REG[h], "native_id": nativo}})
        c, p, _ = piano(E, env2, applica=False); reg = leggi(dati_plugin(env2) / "registry.json")
        verifica("4.A", f"adozione {n} di 4 ({h}): una sola riga con tutti i profili, una copia ferma in meno", r["exit"] == 0 and len(ricevute(env2)) == n and len(reg["plugins"]) == 1 and set(reg["plugins"][0]["targets"]) == set(tutti) and fermi(p) == 4 - n,
                 breve({"errore": r["stderr"][:300], "ricevute": [k[0] for k in ricevute(env2)], "righe": len(reg["plugins"]), "blocchi": p.get("blockers")}))
    verifica("4.A", "l'adozione non ha scritto nei profili", not any(v for k, v in lab.confronta(foto, lab.foto([copia(h, B) / HOME[h] for h in H4])).items()), corto(lab.confronta(foto, lab.foto([copia(h, B) / HOME[h] for h in H4])), 400))
    sorgente(S4, "alfa", "2.1.0"); c, p, a = piano(E, env2); x, _ = inv_di(E, env2)
    verifica("4.A", "aggiornamento alla 2.1.0 dopo l'adozione: quattro aggiornamenti, una versione per profilo", a and a["exit"] == 0 and {o[0] for o in ops(p)} == {"update"} and len(ops(p)) == 4 and all([q[1] for q in x[REG[h]]["plugin"] if "alfa" in q[0] or "installed" in q[0]] == ["2.1.0"] for h in H4), breve({"operazioni": ops(p), "blocchi": p.get("blockers"), "apply": (a or c)["stderr"][:300], "inventario": {k: v["plugin"] for k, v in x.items()}}))
    for h in H4:
        s = sessione(f"{E} {h}", h, copia(h, B) / ESEGUIBILE[h], env, SKILL[h], ESTERNO, limite=90)
        verifica("4.A", f"{h}: il modello riceve solo la 2.1.0", not s["exit"] and visto(s["marche"]) == "2.1.0", corto({"exit": s["exit"], "marche": s["marche"]["prova-alfa"]}))
    c, p, _ = piano(E, env2, applica=False); verifica("4.A", "controllo successivo senza operazioni", not ops(p) and not p.get("blockers"), breve(p))
    sorgente(S4, "alfa", "2.0.0")


def gemelli():
    """Due avvii nello stesso istante subito dopo lo spostamento: il launcher migra i percorsi una volta sola e nessuno dei due deve fallire."""
    E = "S4 gemelli"; sposta(B, C)
    for h in H4:
        ps = [subprocess.Popen([str(copia(h, C) / ESEGUIBILE[h]), "--version"], env=env, cwd=env["USERPROFILE"], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE) for _ in range(3)]
        u = [(p.communicate(timeout=90), p.returncode) for p in ps]
        dopo_ = sessione(f"{E} {h} dopo", h, copia(h, C) / ESEGUIBILE[h], env, "Ciao", ESTERNO, limite=90); x = percorsi_db(h, C)
        verifica("4.2", f"{h}: tre avvii insieme dopo lo spostamento riescono tutti", all(c == 0 for _, c in u), corto({"uscite": [(c, (o or e).decode("utf-8", "replace").strip()[:200]) for (o, e), c in u], "avvio successivo": dopo_["exit"], "marcatore": marcatore(h, C)}, 900))
        verifica("4.6", f"{h}: dopo tre avvii insieme nessun percorso vecchio nei database e la sessione funziona", not dopo_["exit"] and "<B>" not in json.dumps(x), corto({"db": x, "detto": corto(dopo_["stdout"] or dopo_["stderr"], 160)}, 900))
    sposta(C, B); s = vago(E, env, "scan", str(B), "--json")
    for h in H4: corri(f"{E} {h} ritorno", [copia(h, B) / ESEGUIBILE[h], "--version"], env, limite=60)
    s = vago(E, env, "scan", str(B), "--json"); elenco("4.4", E, B, {"ok"}, "tornate in B: quattro copie ok, nessuna voce di C")


def inv_di(E, e):
    r = muk(E, e, "scan"); return {i["target"]: i for i in inventario(r["json"] or {})}, r


if __name__ == "__main__":
    avvia_modello()
    for v in sys.argv[1:]:
        s4_giro.VARIANTE = v; print(f"######## {v} ({lab.ora()}, liberi {libero_gb()} GB)"); globals()[v](); print(f"######## fine {v} ({lab.ora()}, liberi {libero_gb()} GB)")
