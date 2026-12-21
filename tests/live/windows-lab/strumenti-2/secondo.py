"""3.6: avvia di nuovo mukade-ui.exe con la cartella dati di un caso, scritta in modi diversi.  python -I secondo.py CASO FORMA...
Forme: uguale, barra (barra finale), maiuscole, barre (/), punto (\\.\\), verbatim (\\\\?\\)"""
import os, subprocess, sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import caso
sys.stdout.reconfigure(encoding="utf-8")
c = caso.lab
d = str(caso.TRAY / sys.argv[1] / "casa" / "dati mukade")
FORME = {"uguale": d, "barra": d + "\\", "maiuscole": d.upper(), "barre": d.replace("\\", "/"), "punto": d.replace("\\casa\\", "\\casa\\.\\"), "verbatim": "\\\\?\\" + d}
prima = caso.pid(sys.argv[1])


def stato(pid):
    r = subprocess.run([sys.executable, "-I", str(Path(__file__).with_name("finestra.py")), "stato", str(pid)], capture_output=True)
    return " ".join(x for x in r.stdout.decode("utf-8", "replace").split("\n") if "Tauri" in x or "tray" in x)


def processi():
    r = subprocess.run(["tasklist", "/FI", "IMAGENAME eq mukade-ui.exe", "/FO", "CSV", "/NH"], capture_output=True, text=True)
    return {int(x.split('","')[1]) for x in r.stdout.splitlines() if x.startswith('"')}


for f in sys.argv[2:]:
    subprocess.run([sys.executable, "-I", str(Path(__file__).with_name("finestra.py")), "chiudi", str(prima)], capture_output=True)
    time.sleep(1.5)
    print(f"{c.ora()} [{f}] prima: {stato(prima)}")
    tutti = processi()
    env = caso.ambiente(sys.argv[1]) | {"MUKADE_DATA_DIR": FORME[f]}
    t = time.time()
    p = subprocess.Popen([str(c.APP / "mukade-ui.exe")], env=env, cwd=env["USERPROFILE"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, creationflags=0x200)
    try:
        esito = f"finito con {p.wait(12)} in {time.time() - t:.1f} s"
    except subprocess.TimeoutExpired:
        esito = f"ANCORA APERTO, pid {p.pid}: {stato(p.pid)}"
    time.sleep(1)
    print(f"{c.ora()} [{f}] secondo avvio: {esito} | nuovi processi mukade-ui: {sorted(processi() - tutti)} | prima istanza: {stato(prima)}")
    if p.poll() is None:
        p.terminate(); print("   fermato il secondo, avviato da me:", p.pid)
