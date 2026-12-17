"""Laboratorio della seconda verifica di Mukade (0.1.9 e build dev), Windows 11.

Come strumenti/lab.py, ma il giro di prove e il programma sotto esame si scelgono da fuori:
  GIRO       nome della cartella di lavoro dentro D:\\Mukade Test (predefinito R019)
  PROGRAMMA  cartella con mukade.exe, mukade-ui.exe e vago.exe (predefinito programma 0.1.9\\Mukade)
Il prefix npm con Codex, Claude Code, OpenCode e Pi resta quello del primo giro, usato senza scriverci.
"""
import datetime, hashlib, json, os, shutil, subprocess, sys, time
from pathlib import Path

RADICE = Path(__file__).resolve().parent.parent
if any((p / ".git").exists() for p in (RADICE, *RADICE.parents)):
    raise SystemExit("Il kit non si avvia dal repository: copialo prima in una cartella di prova (README.md)")
GIRO = os.environ.get("GIRO", "R019")
LAB = RADICE / GIRO
APP = Path(os.environ.get("PROGRAMMA") or RADICE / "programma 0.1.9" / "Mukade")
APP018 = RADICE / "programma" / "Mukade"
PROVE = LAB / "prove"
PLUGIN = RADICE / "Plugin di prova"
NPM = RADICE / "Profilo È 日本語" / "npm globale"
SENTINELLA = "SENTINELLA.txt"
SISTEMA = {"systemroot", "systemdrive", "windir", "comspec", "pathext", "os", "processor_architecture",
           "processor_identifier", "number_of_processors", "programfiles", "programfiles(x86)", "programw6432",
           "programdata", "commonprogramfiles", "commonprogramfiles(x86)", "allusersprofile", "public",
           "computername", "username", "userdomain"}
ISOLATE = {
    "HOME": ".", "USERPROFILE": ".", "APPDATA": "AppData/Roaming", "LOCALAPPDATA": "AppData/Local",
    "TEMP": "tmp", "TMP": "tmp", "CODEX_HOME": ".codex", "CLAUDE_CONFIG_DIR": ".claude",
    "PI_CODING_AGENT_DIR": ".pi/agent", "XDG_DATA_HOME": ".local/share", "XDG_CONFIG_HOME": ".config",
    "XDG_STATE_HOME": ".local/state", "XDG_CACHE_HOME": ".cache", "MUKADE_DATA_DIR": "dati mukade",
    "WEBVIEW2_USER_DATA_FOLDER": "webview", "HERMES_HOME": ".hermes", "DSH_HOME": ".dsh",
    "VAGO_DATA_DIR": "dati vago",
}


def ambiente(casa, path=(), prefix=None):
    """Le sole variabili di sistema, più quelle isolate sotto la casa di prova. Niente del profilo vero."""
    casa = Path(casa)
    env = {k: v for k, v in os.environ.items() if k.lower() in SISTEMA}
    for nome, sotto in ISOLATE.items():
        cartella = (casa / sotto).resolve()
        cartella.mkdir(parents=True, exist_ok=True)
        env[nome] = str(cartella)
    env["VAGO_PORTABLES_FILE"] = str(casa / "dati vago" / "portables.json")
    prefix = Path(prefix) if prefix else casa / "npm globale"
    if not prefix.exists():
        prefix.mkdir(parents=True)
    env["npm_config_prefix"] = str(prefix)
    env["npm_config_cache"] = str(RADICE / "npm-cache")
    env["npm_config_userconfig"] = str(casa / ".npmrc")
    env["npm_config_update_notifier"] = "false"
    env |= {"DISABLE_AUTOUPDATER": "1", "OPENCODE_DISABLE_AUTOUPDATE": "1"}
    windir = Path(os.environ["SystemRoot"])
    env["PATH"] = os.pathsep.join(map(str, [*path, env["npm_config_prefix"], r"C:\Program Files\nodejs", windir / "System32",
                                            windir, windir / "System32/Wbem", windir / "System32/WindowsPowerShell/v1.0"]))
    controlla(env)
    return env


def controlla(env):
    vero = os.environ["USERPROFILE"].lower()
    for nome in (*ISOLATE, "VAGO_PORTABLES_FILE", "npm_config_prefix", "npm_config_cache"):
        if not Path(env[nome]).resolve().is_relative_to(RADICE):
            raise SystemExit(f"{nome} esce dal laboratorio: {env[nome]}")
    fuori = [k for k, v in env.items() if vero in v.lower()]
    if fuori:
        raise SystemExit(f"variabili che nominano il profilo vero: {fuori}")


def dentro(p):
    p = Path(str(p).removeprefix("\\\\?\\"))
    if not p.resolve().is_relative_to(RADICE):
        raise SystemExit(f"fuori dal laboratorio: {p}")
    return p


def foto(cartelle, salta=()):
    """{percorso: [byte, sha256]}; un file che non si legge resta registrato con l'errore."""
    fatta = {}
    for radice in map(Path, cartelle):
        if not radice.exists():
            fatta[str(radice)] = "assente"
            continue
        for qui, dirs, files in os.walk(radice):
            dirs[:] = sorted(d for d in dirs if d not in salta)
            for nome in files:
                p = Path(qui) / nome
                try:
                    dati = p.read_bytes()
                    fatta[str(p)] = [len(dati), hashlib.sha256(dati).hexdigest()]
                except OSError as e:
                    fatta[str(p)] = f"illeggibile: {e.strerror}"
    return fatta


def confronta(prima, dopo):
    return {"aggiunti": sorted(dopo.keys() - prima.keys()), "tolti": sorted(prima.keys() - dopo.keys()),
            "cambiati": sorted(k for k in prima.keys() & dopo.keys() if prima[k] != dopo[k])}


def esegui(etichetta, argv, env, cwd=None, limite=300, stdin=None):
    """Esegue e registra comando, exit code e uscite; il tempo scaduto è un esito, non un successo."""
    PROVE.mkdir(parents=True, exist_ok=True)
    inizio = time.time()
    try:
        r = subprocess.run([str(a) for a in argv], env=env, cwd=cwd or env["USERPROFILE"], input=b"" if stdin is None else stdin,
                           capture_output=True, timeout=limite)
        codice, out, err = r.returncode, r.stdout, r.stderr
    except subprocess.TimeoutExpired as e:
        codice, out, err = "TEMPO SCADUTO", e.stdout or b"", e.stderr or b""
    riga = {"etichetta": etichetta, "quando": datetime.datetime.fromtimestamp(inizio).isoformat(timespec="seconds"),
            "argv": [str(a) for a in argv], "cwd": str(cwd or env["USERPROFILE"]), "exit": codice,
            "secondi": round(time.time() - inizio, 2), "stdin": None if stdin is None else stdin.decode("utf-8", "replace"),
            "stdout": out.decode("utf-8", "replace"), "stderr": err.decode("utf-8", "replace")}
    with open(PROVE / "comandi.jsonl", "a", encoding="utf-8") as f:
        f.write(json.dumps(riga, ensure_ascii=False) + "\n")
    return riga


def scrivi(p, testo):
    p = dentro(p)
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(testo, encoding="utf-8", newline="\n")


def ora():
    return datetime.datetime.now().strftime("%H:%M:%S.%f")[:-3]
