"""Riapre la finestra di un caso come farebbe una persona: secondo avvio di Mukade con la stessa cartella dati.  python -I riapri.py CASO..."""
import subprocess, sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import caso
sys.stdout.reconfigure(encoding="utf-8")
for c in sys.argv[1:]:
    env = caso.ambiente(c); t = time.time()
    p = subprocess.Popen([str(caso.lab.APP / "mukade-ui.exe")], env=env, cwd=env["USERPROFILE"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, creationflags=0x200)
    try: e = f"exit {p.wait(15)} in {time.time() - t:.1f} s"
    except subprocess.TimeoutExpired: p.terminate(); e = "ANCORA APERTO, fermato (era mio)"
    print(caso.lab.ora(), c, "secondo avvio:", e)
