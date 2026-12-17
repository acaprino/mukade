"""Cartelle per le prove con la finestra vera sul desktop invisibile.  python -I finestra_dev.py prepara rimessa|spenta|timer ; pubblica timer ; stato NOME"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from prova import *
import concorrenza
F = lab.LAB / "S8"; concorrenza.S5 = F
EXE = concorrenza.EXE
CASI = {"rimessa": ("claude_code", "opencode", "pi"), "spenta": ("claude_code", "codex"), "timer": ("claude_code", "pi")}


def salva(nome, env, base, hs, ide, adotta=None):
    r = muk(nome, env, "save_plugin", {"revision": rev(nome, env), "plugin": plugin(base, "alfa", list(hs)) | {"id": ide}} | ({"adopt": adotta} if adotta else {}))
    if r["exit"]: print("save_plugin", ide, r["stderr"][:300])


def copie(nome, env): return {i["target"]: [(q[0], q[1], q[2], q[3]) for q in i["plugin"] if "alfa" in q[0] or "installed" in q[0]] for i in inventario(muk(nome, env, "scan")["json"] or {})}


def ambiente_di(nome):
    base = F / nome; env = lab.ambiente(base / "casa (è)", prefix=NPM) | QUIETE; env["MUKADE_DATA_DIR"] = str(base / "dati mukade"); return base, env


def prepara(nome):
    hs = CASI[nome]
    if (F / nome).exists(): togli(F / nome)
    base, env = concorrenza.nuovo(nome, hs); sorgente(base, "alfa", "1.0.0"); salva(nome, env, base, hs, "riga-uno"); piano(nome, env)
    if nome == "timer":
        muk(nome, env, "settings", {"revision": rev(nome, env), "auto_sync": True})
    else:
        muk(nome, env, "remove_plugin", {"revision": rev(nome, env), "id": "riga-uno"})
        if nome == "spenta":
            for h in hs:
                e = env | {"CLAUDE_CONFIG_DIR": str(home_di(h, env)), "CODEX_HOME": str(home_di(h, env))}
                if h == "claude_code": corri("spegni", [EXE[h], "plugin", "disable", "prova-alfa@mukade-riga-uno", "--scope", "user"], e)
                else:
                    f = home_di(h, env) / "config.toml"; t = f.read_text("utf-8"); i = t.index('[plugins."prova-alfa@mukade-riga-uno"]'); j = t.index("enabled = true", i); f.write_text(t[:j] + "enabled = false" + t[j + 14:], "utf-8")
            for h in hs: salva(nome, env, base, hs, "riga-uno", {"target_id": h, "native_id": "prova-alfa@mukade-riga-uno"})
        sorgente(base, "alfa", "2.0.0")
        if nome == "rimessa": salva(nome, env, base, hs, "riga-due")
    print(nome, copie(nome, env)); print("casa:", base / "casa (è)"); print("dati:", base / "dati mukade")


def stato(nome):
    base, env = ambiente_di(nome); s = leggi(dati_plugin(env) / "sync-status.json") or {}; a = leggi(dati_plugin(env) / "activity.json") or []
    a = a if isinstance(a, list) else a.get("events") or []
    c, p, _ = piano(nome, env, applica=False)
    print(lab.ora(), nome, "last_check", s.get("last_check"), "last_sync", s.get("last_sync"), "| attività", len(a), [(x.get("time"), x.get("action"), x.get("status"), (x.get("message") or "")[:160]) for x in a[-2:]]); print("   copie", copie(nome, env)); print("   piano", ops(p), "blocchi", p.get("blockers"), "avvisi", p.get("warnings"))


if __name__ == "__main__":
    if sys.argv[1] == "pubblica": base, env = ambiente_di(sys.argv[2]); sorgente(base, "alfa", "2.0.0"); print(lab.ora(), "pubblicata la 2.0.0")
    else: globals()[sys.argv[1]](sys.argv[2])
