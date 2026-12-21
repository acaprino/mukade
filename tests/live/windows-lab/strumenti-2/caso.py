"""Scenario 3: un caso della tray, con profili, dati e sorgenti propri.  python -I caso.py prepara CASO... | avvia CASO... | stato CASO..."""
import importlib.util, json, shutil, sys, time
from pathlib import Path
spec = importlib.util.spec_from_file_location("lab", Path(__file__).with_name("lab.py"))
lab = importlib.util.module_from_spec(spec); spec.loader.exec_module(lab)

TRAY = lab.LAB / "Tray"
PORTE = {"A": 9512, "A2": 9513, "B": 9514, "C": 9515, "D": 9516, "Dc": 9517, "E": 9518, "E2": 9519, "F": 9520, "G": 9521, "M": 9522, "S": 9523, "T": 9524, "W": 9525, "X": 9526}
CLAUDE = lab.NPM / "node_modules/@anthropic-ai/claude-code/bin/claude.exe"
PI = lab.NPM / "pi.cmd"


def ambiente(caso):
    env = lab.ambiente(TRAY / caso / "casa", prefix=lab.NPM)
    env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = f"--remote-debugging-port={PORTE[caso]}"
    return env


def dati(caso):
    return TRAY / caso / "casa" / "dati mukade" / "plugins"


def plugins(caso, azione, carico=None, atteso=0):
    """mukade plugins <azione> con un oggetto JSON su stdin, sui dati del caso."""
    args = [lab.APP / "mukade.exe", "plugins", azione] + (["--input", "-"] if carico is not None else [])
    r = lab.esegui(f"tray {caso}: plugins {azione}", args, ambiente(caso), stdin=json.dumps(carico).encode() if carico is not None else None)
    if atteso is not None and r["exit"] != atteso:
        raise SystemExit(f"{caso} {azione}: exit {r['exit']} {r['stderr']}")
    return json.loads(r["stdout"]) if not r["exit"] else r


def salva(caso, azione, **carico):
    rev = plugins(caso, "registry")["revision"]
    return plugins(caso, azione, {"revision": rev, **carico})


def plugin(caso, nome, profili):
    return {"id": f"prova-{nome}", "name": f"prova-{nome}", "source": str(TRAY / caso / "sorgenti" / nome), "policy": "head",
            "pinned_version": "", "targets": profili, "distributions": []}


def versione(caso, nome, quale):
    """Sostituisce la sorgente locale con un'altra versione, come farebbe l'autore del plugin."""
    qui = lab.dentro(TRAY / caso / "sorgenti" / nome)
    shutil.rmtree(qui, ignore_errors=True)
    shutil.copytree(lab.PLUGIN / "versioni" / f"{nome}-{quale}", qui)


def prepara(caso):
    base = TRAY / caso
    if (base / "casa").exists():
        raise SystemExit(f"{base} esiste già")
    claude = caso == "Dc"
    for nome in ("alfa", "beta"):
        versione(caso, nome, "1.0.0")
    for p in ("uno è 日本", "due (copia)"):
        (base / "profili" / p).mkdir(parents=True)
        lab.scrivi(base / "profili" / p / lab.SENTINELLA, f"Sentinella {caso} {p}\n")
    for p, nome in (("uno è 日本", "uno"), ("due (copia)", "due")):
        salva(caso, "save_target", target={"id": nome, "name": f"Profilo {nome}", "harness": "claude-code" if claude else "pi",
              "root": str(base / "profili" / p), "executable": str(CLAUDE if claude else PI), "enabled": True})
    salva(caso, "save_plugin", plugin=plugin(caso, "alfa", ["uno"]))
    salva(caso, "save_plugin", plugin=plugin(caso, "beta", []))
    reg = plugins(caso, "registry")
    for t in reg["targets"]:
        for campo in ("root", "executable"):
            lab.dentro(t[campo])
    print(caso, "pronto: revisione", reg["revision"], [(t["id"], t["harness"], t["enabled"]) for t in reg["targets"]],
          [(p["id"], p["targets"]) for p in reg["plugins"]])


def avvia(caso):
    (TRAY / "richieste").mkdir(parents=True, exist_ok=True)
    (TRAY / "richieste" / f"{caso}.avvia").write_text(json.dumps(ambiente(caso)), encoding="utf-8")
    print("avvio richiesto:", caso)


def pid(caso):
    return int((TRAY / caso / "pid.txt").read_text())


def stato(caso):
    d = dati(caso)
    leggi = lambda n: json.loads((d / n).read_text("utf-8")) if (d / n).exists() else None
    s, r, a, g = leggi("sync-status.json") or {}, leggi("receipts.json") or {}, leggi("activity.json") or [], leggi("registry.json")
    import datetime
    ore = lambda t: datetime.datetime.fromtimestamp(int(t)).strftime("%H:%M:%S") if t else None
    print(f"{caso}: revisione {g['revision']} opzioni {g['settings']} | last_check {ore(s.get('last_check'))} last_sync {ore(s.get('last_sync'))} in attesa {s.get('pending')} | ricevute",
          {tuple(json.loads(k)): v["version"] for k, v in r.items()}, "| ultime attività", [(ore(x["time"]), x["action"], x["status"]) for x in a[-3:]])


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    for c in sys.argv[2:]:
        {"prepara": prepara, "avvia": avvia, "stato": stato}[sys.argv[1]](c)
