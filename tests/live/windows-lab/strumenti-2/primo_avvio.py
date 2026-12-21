"""3.6/T: due avvii quasi insieme quando la cartella dei dati non esiste ancora: deve restare una finestra sola.  python -I primo_avvio.py NOME [RITARDO_MS]"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import nascosta
from nascosta import *
nome = sys.argv[1]; ritardo = int(sys.argv[2]) / 1000 if len(sys.argv) > 2 else 0
cart = NASCOSTE / nome; assert not cart.exists(), "caso già usato"
cart.mkdir(parents=True); env = nascosta.ambiente(nome, 9531, "nuova"); dati = Path(env["MUKADE_DATA_DIR"]); assert not dati.exists()
a, d1, _ = lancia(env); time.sleep(ritardo); b, d2, _ = lancia(env | {"WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": "--remote-debugging-port=9532"})
for s in (1, 4):
    time.sleep(s if s == 1 else s - 1); vivi = [p["ProcessId"] for p in processi() if p["Name"].lower() == "mukade-ui.exe" and p["ProcessId"] in (a, b)]
    print(lab.ora(), f"avviati {a} e {b}; vivi {vivi}; cartella dati creata: {dati.exists()}", flush=True)
verifica("3.6", f"due avvii a {int(ritardo * 1000)} ms con la cartella dati ancora inesistente: resta una finestra sola", len(vivi) == 1, f"avviati {a} e {b}, vivi {vivi}; cartella dati {dati.name!r} creata: {dati.exists()}")
for p in vivi: subprocess.run(["taskkill", "/F", "/T", "/PID", str(p)], capture_output=True)
