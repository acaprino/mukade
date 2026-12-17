"""python -I stati.py stato|chiudi|riduci CASO...   applica finestra.py alla finestra di ogni caso"""
import subprocess, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import caso
sys.stdout.reconfigure(encoding="utf-8")
for c in sys.argv[2:]:
    r = subprocess.run([sys.executable, "-I", str(Path(__file__).with_name("finestra.py")), sys.argv[1], str(caso.pid(c))], capture_output=True)
    print(f"{caso.lab.ora()} {c} pid {caso.pid(c)}:", r.stdout.decode("utf-8", "replace").strip().replace("\n", " "), r.stderr.decode("utf-8", "replace").strip()[-160:])
