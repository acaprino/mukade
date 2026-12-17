"""Rimette il programma nella copia portabile di Claude Code (tolto da un Repair finito senza memoria): Repair con la versione in prova (la 0.1.8 si ferma su un claude.exe estraneo), sul posto, dallo stato0."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from s4_stato0 import *
h = "claude_code"; env = ambiente(); dove = A / NOMI[h]
qui = next(r / NOMI[h] for r in (A, B, C) if (r / NOMI[h]).is_dir())
if qui != dove: A.mkdir(exist_ok=True); qui.rename(dove)
for p in list(dove.iterdir()):
    if p.name not in ("versions", "cache"): togli(p)
for p in (STATO0 / NOMI[h]).iterdir():
    shutil.copytree(p, dove / p.name, symlinks=True) if p.is_dir() else shutil.copy2(p, dove / p.name)
togli(CASA); shutil.copytree(STATO0 / "Casa", CASA, symlinks=True)
x = str(dove / ESEGUIBILE[h])
r = vago("S4 ricrea claude piano", env, "repair", x, "--dry-run", "--json")
assert not r["exit"], r["stderr"]
c = vago("S4 ricrea claude", env, "repair", x, "--json", "--confirm", r["json"]["id"])
print(lab.ora(), "exit", c["exit"], c["secondi"], "s", c["stderr"][-400:])
shutil.rmtree(dove / "cache/npm/_cacache", ignore_errors=True); comprimi(dove / "versions")
print([v.name for v in (dove / "versions").iterdir()], "liberi", libero_gb())
v = corri("S4 claude versione", [x, "--version"], env, limite=60); print(v["exit"], v["stdout"] or v["stderr"])
