"""1.Y: una copia spenta dalla persona nell'harness, poi adottata da una riga e aggiornata: non deve riaccendersi da sola.  python -I spenta.py [HARNESS...]"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from tolta_rimessa import *
NOMECOPIA = "prova-alfa@mukade-riga-uno"


def spegni(h, env, home, ide):
    e = env_profilo(h, env, home)
    if h == "claude_code": return corri("spegni", [EXE[h], "plugin", "disable", ide, "--scope", "user"], e)
    f = home / "config.toml"; t = f.read_text("utf-8"); i = t.index(f'[plugins."{ide}"]'); j = t.index("enabled = true", i); f.write_text(t[:j] + "enabled = false" + t[j + 14:], "utf-8"); return {"exit": 0, "stderr": ""}


def prova_una(h, stesso):
    nome = f"spenta {h}{' stesso id' if stesso else ''}"; base, env = prepara(nome, h); salva(nome, env, base, h, "riga-uno"); piano(nome, env); home = home_di(h, env)
    muk(nome, env, "remove_plugin", {"revision": rev(nome, env), "id": "riga-uno"}); r = spegni(h, env, home, NOMECOPIA); prima = copie(nome, env, h)
    riga = "riga-uno" if stesso else "riga-due"; sorgente(base, "alfa", "2.0.0"); r1 = salva(nome, env, base, h, riga)
    r2 = salva(nome, env, base, h, riga, {"target_id": h, "native_id": NOMECOPIA}); c, p, a = piano(nome, env); dopo = copie(nome, env, h); c2, p2, _ = piano(nome, env, applica=False); _, modello = vede(f"{nome} dopo", h, env, home)
    verifica("1.Y", f"{h}: una copia spenta e adottata resta spenta dopo l'aggiornamento ({'stesso id' if stesso else 'altro id'})", len(dopo) == 1 and dopo[0][2] is False and not modello,
             corto({"spegnimento": (r["exit"], r["stderr"][:150]), "prima": [q[:4] for q in prima], "adozione": (r1["exit"], r2["exit"], r2["stderr"][:200]), "operazioni": ops(p), "blocchi": p.get("blockers"), "lasciate fuori": ((a or {}).get("json") or {}).get("left_out"), "dopo": [q[:4] for q in dopo], "resta": ops(p2), "modello": modello}, 1500))


if __name__ == "__main__":
    for h in sys.argv[1:] or ("claude_code", "codex"):
        for s in (False, True): prova_una(h, s)
