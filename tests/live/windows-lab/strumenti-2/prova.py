"""Pezzi comuni dei giri 0.1.9 e dev: programmi, modello finto, configurazioni dei quattro harness, flusso di un plugin, registro degli esiti."""
import contextlib, importlib.util, json, os, re, shutil, sqlite3, subprocess, sys, tempfile, time
from pathlib import Path
_s = importlib.util.spec_from_file_location("lab", Path(__file__).with_name("lab.py"))
lab = importlib.util.module_from_spec(_s); _s.loader.exec_module(lab)
sys.stdout.reconfigure(encoding="utf-8")
NODE = r"C:\Program Files\nodejs\node.exe"
MOCK = r"D:\Projects\mukade\tests\live\mock-model.mjs"
NPM = lab.NPM
CODEX_PACK = NPM / "node_modules/@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc"
CLAUDE_EXE = NPM / "node_modules/@anthropic-ai/claude-code/bin/claude.exe"
PS = r"C:\WINDOWS\System32\WindowsPowerShell\v1.0\powershell.exe"
QUIETE = {"DISABLE_TELEMETRY": "1", "DISABLE_ERROR_REPORTING": "1", "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1", "MOCK_API_KEY": "mock-key"}
H4 = ("codex", "claude_code", "pi", "opencode")
REG = {"codex": "codex", "claude_code": "claude-code", "opencode": "opencode", "pi": "pi"}
COMANDO = {"codex": "codex", "claude_code": "claude", "opencode": "opencode", "pi": "pi"}
PACCHETTO = {"codex": "@openai/codex", "claude_code": "@anthropic-ai/claude-code", "opencode": "@opencode/cli", "pi": "@earendil-works/pi-coding-agent"}
MODELLO = lab.PROVE / "modello"
FERMO, LOG = MODELLO / "fermo", MODELLO / "lungo.jsonl"
PROG = {"nuovo": lab.APP, "vecchio": lab.APP018}


def dentro(p):
    return lab.dentro(p)


def togli(p):
    """Cancella una cartella del laboratorio anche quando contiene file di sola lettura (i pack di git)."""
    import stat
    def forza(f, q, e):
        os.chmod(q, stat.S_IWRITE); f(q)
    p = dentro(p)
    if os.path.lexists(p):
        shutil.rmtree(p, onexc=forza) if os.path.isdir(p) else os.unlink(p)


def corri(etichetta, argv, env, stdin=None, cwd=None, limite=170):
    r = lab.esegui(etichetta, argv, env, cwd=cwd, stdin=stdin, limite=limite)
    try:
        r["json"] = json.loads(r["stdout"])
    except ValueError:
        r["json"] = None
    return r


def muk(etichetta, env, azione, carico=None, prog="nuovo", limite=600):
    dentro(env["MUKADE_DATA_DIR"])
    args = [PROG[prog] / "mukade.exe", "plugins", azione] + (["--input", "-"] if carico is not None else [])
    return corri(f"{etichetta}: plugins {azione}" + ("" if prog == "nuovo" else " (0.1.8)"), args, env, stdin=None if carico is None else json.dumps(carico).encode(), limite=limite)


def rev(etichetta, env, prog="nuovo"):
    return muk(etichetta, env, "registry", prog=prog)["json"]["revision"]


def vago(etichetta, env, *args, prog="nuovo", limite=900):
    return corri(f"{etichetta}: vago {args[0]}", [PROG[prog] / "vago.exe", *args], env, limite=limite)


def esito(ide, caso, stato, dettaglio="", evidenza="comandi.jsonl"):
    """PASS | FAIL | BLOCKED | NOTA: una riga nel registro su disco e una a schermo."""
    assert stato in ("PASS", "FAIL", "BLOCKED", "NOTA")
    riga = {"id": ide, "caso": caso, "stato": stato, "dettaglio": str(dettaglio)[:1500], "evidenza": str(evidenza), "quando": lab.datetime.datetime.now().isoformat(timespec="seconds"), "giro": lab.GIRO, "programma": lab.APP.parent.name}
    lab.PROVE.mkdir(parents=True, exist_ok=True)
    with open(lab.PROVE / "registro.jsonl", "a", encoding="utf-8") as f:
        f.write(json.dumps(riga, ensure_ascii=False) + "\n")
    CONTI[stato] = CONTI.get(stato, 0) + 1
    if stato != "PASS" or "BREVE" not in os.environ:
        print(f"  [{stato}] {ide} {caso}" + (f" -> {str(dettaglio)[:420]}" if dettaglio else ""))
    return stato == "PASS"


CONTI = {}
import atexit
atexit.register(lambda: CONTI and print("conti:", CONTI))


def verifica(ide, caso, vero, dettaglio="", evidenza="comandi.jsonl"):
    return esito(ide, caso, "PASS" if vero else "FAIL", dettaglio, evidenza)


def corto(x, n=400):
    return (x if isinstance(x, str) else json.dumps(x, ensure_ascii=False))[:n].replace("\n", " ⏎ ")


def avvia_modello():
    """Il modello finto del progetto, solo su 127.0.0.1, una volta per giro; resta acceso e tiene ferme le richieste finché esiste `fermo`."""
    MODELLO.mkdir(parents=True, exist_ok=True)
    f = MODELLO / "porta.txt"
    if f.exists():
        import urllib.request
        try:
            urllib.request.urlopen(f"http://127.0.0.1:{f.read_text().split()[0]}/v1/models", timeout=3)
            return url()
        except OSError:
            pass
    FERMO.unlink(missing_ok=True)
    p = subprocess.Popen([NODE, MOCK, str(LOG), "--hold", str(FERMO)], stdout=subprocess.PIPE, stdin=subprocess.DEVNULL, creationflags=subprocess.CREATE_NEW_PROCESS_GROUP | subprocess.DETACHED_PROCESS)
    f.write_text(f"{int(p.stdout.readline())} {p.pid}")
    return url()


def url():
    return "http://127.0.0.1:" + (MODELLO / "porta.txt").read_text().split()[0]


def richieste(da=0):
    if not LOG.exists():
        return []
    with open(LOG, encoding="utf-8") as f:
        return [json.loads(r) for n, r in enumerate(f) if n >= da and r.endswith("\n")]


def quante():
    """Quante richieste ha visto il modello finto, senza leggerle."""
    return sum(1 for _ in open(LOG, "rb")) if LOG.exists() else 0


def marche(nuove, nomi=("prova-alfa", "prova-beta")):
    """Per ogni skill di prova: versioni elencate al modello e versioni di cui è arrivato il contenuto."""
    testo = "\n".join(json.dumps(r["body"], ensure_ascii=False) for r in nuove)
    return {n: {"elencata": sorted(set(re.findall(rf"Skill di prova di {n}, versione (\d+\.\d+\.\d+)", testo)) | set(re.findall(rf"/{n}/(\d+\.\d+\.\d+)/skills/{n}/SKILL", testo))),
                "contenuto": sorted(set(re.findall(rf"MARCA-{n}-(\d+\.\d+\.\d+)", testo)))} for n in nomi}


def configura(h, home):
    """Il provider finto nella configurazione del profilo `home`, senza toccare ciò che c'è già."""
    home = Path(home); home.mkdir(parents=True, exist_ok=True); u = url()
    if h == "codex":
        f = home / "config.toml"
        vecchio = f.read_text("utf-8") if f.exists() else ""
        vecchio = re.sub(r'(?s)^model = "mock-model".*?# fine modello finto\n', "", vecchio)
        f.write_text(f'model = "mock-model"\nmodel_provider = "mock"\nmodel_providers.mock = {{ name = "mock", base_url = "{u}/v1", wire_api = "responses", env_key = "MOCK_API_KEY" }}\n# fine modello finto\n' + vecchio, "utf-8")
        return
    nome = {"claude_code": "settings.json", "opencode": "opencode.json", "pi": "settings.json"}[h]
    f = home / nome; d = json.loads(f.read_text("utf-8")) if f.exists() else {}
    if h == "claude_code":
        d["env"] = {"ANTHROPIC_BASE_URL": u, "ANTHROPIC_API_KEY": "mock-key"} | {k: v for k, v in QUIETE.items() if k != "MOCK_API_KEY"}
    elif h == "opencode":
        d |= {"model": "mock/mock-model", "autoupdate": False, "provider": {"mock": {"npm": "@ai-sdk/openai-compatible", "name": "mock", "options": {"baseURL": f"{u}/v1", "apiKey": "mock-key"}, "models": {"mock-model": {"name": "mock-model"}}}}}
    else:
        (home / "models.json").write_text(json.dumps({"providers": {"mock": {"baseUrl": u, "api": "anthropic-messages", "apiKey": "mock-key", "models": [{"id": "mock-model", "input": ["text", "image"]}]}}}), "utf-8")
        d |= {"defaultProvider": "mock", "defaultModel": "mock-model"}
    f.write_text(json.dumps(d, indent=2, ensure_ascii=False), "utf-8")


def home_di(h, env):
    """La cartella di configurazione del profilo nell'ambiente `env`."""
    return Path({"codex": env["CODEX_HOME"], "claude_code": env["CLAUDE_CONFIG_DIR"], "pi": env["PI_CODING_AGENT_DIR"]}.get(h) or Path(env["XDG_CONFIG_HOME"]) / "opencode")


def env_profilo(h, env, root):
    """Le variabili che puntano l'harness al profilo `root`."""
    if h == "opencode":
        return env | {"XDG_CONFIG_HOME": str(Path(root).parent)}
    return env | {{"codex": "CODEX_HOME", "claude_code": "CLAUDE_CONFIG_DIR", "pi": "PI_CODING_AGENT_DIR"}[h]: str(root)}


def argomenti(h, testo, riprendi=None):
    if riprendi:
        return {"codex": ["exec", "--skip-git-repo-check", "resume", riprendi, testo], "claude_code": ["-p", "--resume", riprendi, testo],
                "opencode": ["run", "--standalone", "--session", riprendi, testo], "pi": ["-p", "--session", riprendi, testo]}[h]
    return {"codex": ["exec", "--skip-git-repo-check", testo], "claude_code": ["-p", testo], "opencode": ["run", testo], "pi": ["-p", testo]}[h]


SKILL = {"codex": "$prova-alfa:prova-alfa saluta", "claude_code": "/prova-alfa:prova-alfa", "opencode": "usa la skill prova-alfa", "pi": "/skill:prova-alfa"}


def sessione(etichetta, h, exe, env, testo, cwd, riprendi=None, limite=150):
    """Una sessione vera contro il modello finto: esito, testo e richieste arrivate al modello."""
    Path(cwd).mkdir(parents=True, exist_ok=True)
    n = quante()
    r = corri(etichetta, [*(exe if isinstance(exe, (list, tuple)) else [exe]), *argomenti(h, testo, riprendi)], env, cwd=str(cwd), limite=limite)
    r["nuove"] = [x for x in richieste(n) if x["method"] == "POST"]
    r["marche"] = marche(r["nuove"])
    return r


def visto(m, nome="prova-alfa"):
    """La sola versione che il modello ha ricevuto, oppure l'elenco quando non è una sola."""
    tutte = sorted(set(m[nome]["elencata"]) | set(m[nome]["contenuto"]))
    return tutte[0] if len(tutte) == 1 else tutte


def inventario(doc):
    snap = doc.get("snapshot", doc) if isinstance(doc, dict) else {}
    inv = snap.get("inventories") or snap.get("inventory") or []
    return [{"target": i["target_id"], "completo": i["complete"], "errore": i.get("error"),
             "plugin": [(p["id"], p.get("version"), p.get("enabled"), p.get("managed")) for p in i["plugins"]]} for i in inv]


def sorgente(base, nome, versione):
    qui = dentro(base / "sorgenti" / nome)
    shutil.rmtree(qui, ignore_errors=True)
    shutil.copytree(lab.PLUGIN / "versioni-2" / f"{nome}-{versione}", qui)
    return qui


def plugin(base, nome, profili):
    return {"id": f"prova-{nome}", "name": f"prova-{nome}", "source": str(base / "sorgenti" / nome), "policy": "head", "pinned_version": "", "targets": profili, "distributions": []}


def dati_plugin(env):
    return Path(env["MUKADE_DATA_DIR"]) / "plugins"


def leggi(p, altrimenti=None):
    p = Path(p)
    return json.loads(p.read_text("utf-8")) if p.exists() else altrimenti


def ricevute(env):
    return {tuple(json.loads(k)): v for k, v in (leggi(dati_plugin(env) / "receipts.json") or {}).items()}


def piano(etichetta, env, applica=True, prog="nuovo", carico=None, conferma=None):
    """check e, se ci sono operazioni, apply: torna (check, piano, apply)."""
    c = muk(etichetta, env, "check", {"revision": rev(etichetta, env, prog)} | (carico or {}), prog=prog)
    p = (c["json"] or {}).get("plan") or {}
    a = None
    if applica and p.get("operations"):
        a = muk(etichetta, env, "apply", {"plan_id": p["id"]} | (conferma or {}), prog=prog)
    return c, p, a


def ops(p):
    return [(o.get("kind"), o.get("plugin_id"), o.get("target_id"), o.get("from_version"), o.get("to_version")) for o in p.get("operations", [])]


def processi():
    r = subprocess.run([PS, "-NoProfile", "-Command", "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name,ExecutablePath,CommandLine,@{n='Inizio';e={$_.CreationDate.ToString('HH:mm:ss')}} | ConvertTo-Json -Compress"], capture_output=True, timeout=60)
    return json.loads(r.stdout.decode("utf-8"))


def famiglia(pid, righe=None):
    righe = righe or processi(); dentro_, n = {pid}, 0
    while n != len(dentro_):
        n = len(dentro_); dentro_ |= {p["ProcessId"] for p in righe if p["ParentProcessId"] in dentro_}
    return [p for p in righe if p["ProcessId"] in dentro_]


def sqlite_copia(f):
    """Copia coerente di un database con i suoi WAL, aperta in sola lettura: il file vero non si tocca."""
    dove = Path(tempfile.mkdtemp(dir=lab.PROVE))
    for est in ("", "-wal", "-shm"):
        if Path(str(f) + est).exists():
            shutil.copy2(str(f) + est, dove / ("copia.db" + est))
    return sqlite3.connect(f"file:{(dove / 'copia.db').as_posix()}", uri=True), dove


def interroga(f, sql, *argomenti_):
    c, dove = sqlite_copia(f)
    try:
        return c.execute(sql, argomenti_).fetchall()
    finally:
        c.close(); shutil.rmtree(dove, ignore_errors=True)


def libero_gb():
    return round(shutil.disk_usage(lab.RADICE).free / 2**30, 2)


if __name__ == "__main__":
    if sys.argv[1] == "modello":
        print(avvia_modello())
    elif sys.argv[1] == "ferma-modello":
        porta, pid = (MODELLO / "porta.txt").read_text().split()
        os.kill(int(pid), 9); print("modello fermato", pid)
