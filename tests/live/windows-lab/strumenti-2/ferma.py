"""Ferma le finestre di prova di questi casi, con i loro processi figli: solo PID avviati dall'osservatore e solo se sono ancora il programma del laboratorio.  python -I ferma.py CASO..."""
import subprocess, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import caso
from prova import processi
t = {p["ProcessId"]: p for p in processi()}
for c in sys.argv[1:]:
    pid = int(caso.pid(c)); p = t.get(pid)
    if not p or p["Name"].lower() != "mukade-ui.exe" or "Mukade Test" not in (p["ExecutablePath"] or ""):
        print(c, pid, "già chiuso"); continue
    r = subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], capture_output=True, text=True); print(caso.lab.ora(), c, pid, "fermato" if not r.returncode else r.stderr.strip())
