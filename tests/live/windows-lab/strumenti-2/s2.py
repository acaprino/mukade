"""Sezione 2: processi attivi veri e piani a secco di clean, reset e uninstall.
  python -I s2.py npm HARNESS...        copia npm, cinque casi di processo attivo
  python -I s2.py portabile HARNESS...  gli stessi casi, gestendo la copia portabile
  python -I s2.py limiti                percorsi, argomenti, cwd, script omonimi, file bloccati"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from prova import *
import s4
S2 = lab.LAB / "S2"
NATIVO = {"pi": [NODE, NPM / "node_modules/@earendil-works/pi-coding-agent/dist/bundle/cli.js"], "opencode": [NPM / "node_modules/@opencode/cli/bin/opencode.exe"], "codex": [CODEX_PACK / "bin/codex.exe"], "claude_code": [CLAUDE_EXE]}
CMD = {h: [NPM / f"{COMANDO[h]}.cmd"] for h in H4}
RADICE_P = next((r for r in (s4.A, s4.B, s4.C) if r.exists()), s4.A)
ELIMINABILI = {"pi": ["tmp/extensions/prova.txt", "install/staging/prova.txt"], "codex": ["log/prova.txt", "version.json"], "claude_code": ["debug/prova.txt", "logs/prova.txt"], "opencode": []}


def casa(nome):
    return lab.ambiente(S2 / nome, prefix=NPM) | QUIETE


def prepara(h, env):
    home = home_di(h, env); configura(h, home)
    for f in ELIMINABILI[h]:
        lab.scrivi(home / f, "file di prova eliminabile\n")


def avvia(h, argv0, env, cwd, testo="Resta in attesa"):
    """Avvia davvero l'harness e aspetta che la sua richiesta sia arrivata al modello, che la tiene ferma."""
    FERMO.write_text("fermo"); n = quante(); Path(cwd).mkdir(parents=True, exist_ok=True)
    p = subprocess.Popen([str(a) for a in argv0] + argomenti(h, testo), env=env, cwd=str(cwd), stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    fine = time.time() + 60
    while time.time() < fine and quante() == n and p.poll() is None:
        time.sleep(0.2)
    if quante() == n: print("   SENZA richiesta al modello", p.poll() is not None and p.stdout.read()[:300])
    return p


def rilascia(p):
    FERMO.unlink(missing_ok=True)
    try:
        p.communicate(timeout=60)
    except subprocess.TimeoutExpired:
        for q in famiglia(p.pid):
            if "Mukade Test" in (q["ExecutablePath"] or "") + (q["CommandLine"] or ""): subprocess.run(["taskkill", "/F", "/PID", str(q["ProcessId"])], capture_output=True)
        p.kill(); p.communicate()


def piano_secco(ide, caso, atteso, target, env, azioni=("clean", "reset", "uninstall"), pids=(), perche=None):
    for a in azioni:
        r = vago(f"S2 {caso}", env, a, str(target), "--dry-run", "--json", limite=600)
        pl = (r["json"] or {}).get("plan") or {}
        detto = r["stderr"].strip() or f"piano: {len(pl.get('remove', []))} voci, {pl.get('bytes')} byte; passi {pl.get('steps')}"
        m = re.search(r"\(PID (\d+)\)", detto); chi = "" if not m else ("processo della prova" if int(m[1]) in pids else "ALTRO processo")
        bloccato = r["exit"] != 0
        giusto = bloccato == (atteso == "bloccato") and (chi != "ALTRO processo")
        if atteso == "bloccato" and bloccato and not m and "in use or inaccessible" not in detto: giusto = False
        verifica(ide, f"{caso}: {a} {atteso}", giusto, corto({"exit": r["exit"], "detto": detto[:420], "chi": chi, "s": r["secondi"]}, 700))


def da_parte(h):
    """Mette da parte (stesso disco) le build lasciate da Repair: con la 0.1.9 ogni piano di Clean le aprirebbe tutte, minuti su Pi. Tornano per la prova dalla finestra."""
    radice = RADICE_P / s4.NOMI[h]; dove = s4.S4 / "orfane" / h
    tieni = {v["argv"][0] for v in leggi(radice / "vago-portable.json")["program"]["versions"].values()}
    for v in (radice / "versions").iterdir():
        if v.name not in tieni:
            dove.mkdir(parents=True, exist_ok=True); v.rename(dove / v.name); print("   da parte:", h, v.name)


def cinque(dove, h):
    """Cinque processi veri, uno alla volta; si gestisce la copia npm (dove='npm') oppure quella portabile."""
    sel, altro, penv = casa("Casa selezionata È 日本 (1)"), casa("Altro profilo (copia) è 日本"), s4.ambiente()
    portabile = RADICE_P / s4.NOMI[h]
    for e in (sel, altro):
        prepara(h, e)
    target, tenv = (h, sel) if dove == "npm" else (portabile / s4.ESEGUIBILE[h], penv)
    progetto, altrove = S2 / "Progetto di prova (è)", S2 / "Cartella diversa (1)"
    r = sessione(f"S2 {h} sessione iniziale", h, CMD[h], sel, "Ciao", progetto)
    if r["exit"]: print("   sessione iniziale:", corto(r["stderr"], 300))
    piano_secco("2.12", f"{h} {dove}: nessun processo", "libero", target, tenv, azioni=("clean", "reset") if dove == "portabile" else ("clean", "reset", "uninstall"))
    for tipo, env, cwd, nome in (("npm", sel, progetto, "copia npm, profilo selezionato"), ("npm", altro, progetto, "copia npm, altro profilo"), ("nativo", sel, altrove, "programma nativo, profilo selezionato, altra cartella"),
                                 ("nativo", altro, altrove, "programma nativo, altro profilo"), ("portabile", penv, progetto, "copia portabile")):
        if tipo == "portabile" and dove == "npm" and not portabile.exists(): continue
        p = avvia(h, {"npm": CMD[h], "nativo": NATIVO[h], "portabile": [portabile / s4.ESEGUIBILE[h]]}[tipo], env, cwd)
        try:
            fam = famiglia(p.pid); pids = [q["ProcessId"] for q in fam]
            with open(lab.PROVE / "s2-processi.jsonl", "a", encoding="utf-8") as f:
                f.write(json.dumps({"caso": f"{h} {dove} {nome}", "processi": fam}, ensure_ascii=False) + "\n")
            mio = (env is sel) if dove == "npm" else (tipo == "portabile")
            # Disinstallare il programma in esecuzione resta vietato anche quando il profilo è un altro.
            for a in ("clean", "reset", "uninstall") if dove == "npm" else ("clean", "reset"):
                usa = mio or (a == "uninstall" and dove == "npm" and tipo in ("npm", "nativo"))
                piano_secco("2.1" if usa else "2.2", f"{h} {dove}: attivo {nome}", "bloccato" if usa else "libero", target, tenv, azioni=(a,), pids=pids)
        finally:
            rilascia(p)
        piano_secco("2.11", f"{h} {dove}: processo terminato ({nome})", "libero", target, tenv, azioni=("clean",))


def con(argv, fai, cwd=None, env=None):
    """Tiene vivo un processo vero mentre `fai(pid)` lavora, poi ferma solo quello."""
    p = subprocess.Popen([str(a) for a in argv], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, cwd=str(cwd or lab.LAB), env=env)
    try:
        time.sleep(1.0); assert p.poll() is None, "il processo di prova è finito subito"
        fai(p.pid)
    finally:
        p.kill(); p.wait()


def limiti(h="pi"):
    dormi = "import time; time.sleep(300)"; tieni = "import sys, time; f = open(sys.argv[1], 'rb'); time.sleep(300)"; PY = sys.executable
    # Il laboratorio ha uno spazio nel nome: un percorso del tutto privo di spazi non può stare qui dentro.
    prefissi = S2 / "Prefissi simili"
    PROFILI = {"parentesi nel nome": S2 / "Profilo(1)", "Unicode nel nome": S2 / "profilo-È-日本語", "spazi nel nome": S2 / "Profilo con spazi", "spazi, Unicode e parentesi nel nome": S2 / "Profilo È 日本語 (1)"}

    def casa_l(home):
        env = casa("Casa dei casi limite") | {"PI_CODING_AGENT_DIR": str(home)}
        configura("pi", home)
        for f in ("tmp/extensions/prova.txt", "install/staging/prova.txt", "sessions/prova/una.jsonl"): lab.scrivi(Path(home) / f, "file di prova\n")
        return env
    p = lambda ide, caso, atteso, env, azioni=("clean", "reset"): (lambda pid=0: piano_secco(ide, caso, atteso, "pi", env, azioni, (pid,)))
    for nome, home in PROFILI.items():
        env = casa_l(home); f = str(home / "sessions/prova/una.jsonl")
        p("2.12", f"limiti, profilo {nome}: nessun processo", "libero", env)()
        ide = "2.4" if nome == "parentesi nel nome" else "2.3"
        con([PY, "-I", "-c", dormi, f], p(ide, f"file del profilo come argomento, {nome}", "bloccato", env))
        con([PY, "-I", "-c", dormi, f"--file={f}"], p(ide, f"file del profilo come --file=, {nome}", "bloccato", env))
        con([PY, "-I", "-c", dormi, f.replace("\\", "/")], p(ide, f"file del profilo con le barre /, {nome}", "bloccato", env))
        con([PY, "-I", "-c", dormi, "\\\\?\\" + f], p(ide, f"file del profilo col prefisso lungo, {nome}", "bloccato", env))
        con([PY, "-I", "-c", dormi, f.upper()], p(ide, f"file del profilo in maiuscolo, {nome}", "bloccato", env))
    env = casa_l(prefissi / "profilo")
    for ide, altra in (("2.7", prefissi / "profilo-due"), ("2.8", prefissi / "profilo due")):
        f = altra / "sessions/una.jsonl"; lab.scrivi(f, "altro profilo\n")
        con([PY, "-I", "-c", dormi, str(f)], p(ide, f"prefisso simile {altra.name!r}", "libero", env))
    home = PROFILI["spazi, Unicode e parentesi nel nome"]; env = casa_l(home)
    con([PY, "-I", "-c", tieni, str(home / "tmp/extensions/prova.txt")], p("2.10", "file eliminabile aperto", "bloccato", env))
    con([PY, "-I", "-c", tieni.replace("sys.argv[1]", repr(str(home / "tmp/extensions/prova.txt")))], p("2.10", "file eliminabile aperto, percorso solo nel codice", "bloccato", env))
    con([PY, "-I", "-c", dormi], p("2.5", "cartella corrente dentro tmp/extensions", "bloccato", env), cwd=home / "tmp/extensions")
    con([PY, "-I", "-c", dormi], p("2.5", "cartella corrente nel profilo stesso", "bloccato", env), cwd=home)
    con([PY, "-I", "-c", dormi], p("2.5", "cartella corrente in una cartella sorella dal nome simile", "libero", env), cwd=(lambda d: (d.mkdir(exist_ok=True), d)[1])(Path(str(home) + " due")))
    estranei = S2 / "Programmi estranei (è)"; attesa = "setTimeout(() => {}, 300000)\n"
    for n in ("pi.js", "altro.js", "cli.js", "dist/bundle/cli.js"): lab.scrivi(estranei / n, attesa)
    con([NODE, estranei / "pi.js"], p("2.9", "script Node estraneo pi.js", "libero", env))
    con([NODE, estranei / "altro.js"], p("2.9", "script Node estraneo altro.js", "libero", env))
    con([NODE, estranei / "dist/bundle/cli.js"], p("2.9", "script Node estraneo dist/bundle/cli.js", "libero", env))
    con([NODE, estranei / "altro.js", "view", "@earendil-works/pi-coding-agent"], p("2.9", "nome del pacchetto fra gli argomenti", "libero", env))
    con([NODE, estranei / "altro.js", "pi"], p("2.9", "parola pi fra gli argomenti", "libero", env))
    finto = S2 / "Programmi estranei (è)" / "pi.exe"
    if not finto.exists(): shutil.copy2(NODE, finto)
    con([finto, estranei / "altro.js"], p("2.9", "programma estraneo chiamato pi.exe, senza profilo", "libero", env, ("clean", "reset")), env={k: v for k, v in env.items() if k != "PI_CODING_AGENT_DIR"})
    con([finto, estranei / "altro.js"], p("2.9", "programma chiamato pi.exe con questo profilo nell'ambiente", "bloccato", env, ("clean", "reset")), env=env)
    penv = s4.ambiente(); radice = RADICE_P / s4.NOMI["pi"]; nodo = next((radice / "versions").glob("build-*/node.exe"), None)
    if nodo:
        con([nodo, estranei / "altro.js"], lambda pid: piano_secco("2.6", "node.exe della copia portabile con uno script estraneo", "bloccato", radice / "pi.exe", penv, ("clean", "reset", "uninstall"), (pid,)), env=penv)


if __name__ == "__main__":
    avvia_modello(); FERMO.unlink(missing_ok=True)
    if sys.argv[1] == "limiti": limiti()
    else:
        for h in sys.argv[2:] or H4:
            if sys.argv[1] == "portabile": da_parte(h)
            print(f"#### {sys.argv[1]} {h} ({lab.ora()})"); cinque(sys.argv[1], h)
