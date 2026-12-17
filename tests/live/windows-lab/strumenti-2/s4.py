"""Sezione 4: copie portabili create con la 0.1.8, aggiornate alla 0.1.9 sul posto o spostate.  Funzioni comuni e creazione.
  python -I s4.py crea [harness...]   crea con Vago 0.1.8 e alleggerisce (cache npm tolta, eseguibili compressi)"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from prova import *
S4 = lab.LAB / "S4"
CASA = S4 / "Casa"
A, B, C = S4 / "A È 日本 (uno)", S4 / "B È 日本 (due)", S4 / "C È 日本 (tre)"
NOMI = {"codex": "Codex portabile", "claude_code": "Claude portabile", "opencode": "OpenCode portabile", "pi": "Pi portabile"}
ESEGUIBILE = {"codex": "codex.exe", "claude_code": "claude.exe", "opencode": "opencode.exe", "pi": "pi.exe"}
HOME = {"codex": "home/.codex", "claude_code": "home", "opencode": "home/config/opencode", "pi": "home/.pi/agent"}
ESTERNO = S4 / "Progetto esterno (è)"


def ambiente(casa=None):
    return lab.ambiente(casa or CASA) | QUIETE


def comprimi(cartella):
    subprocess.run(["compact.exe", "/c", f"/s:{cartella}", "/a", "/i", "/q", "/exe:lzx", "*.exe", "*.dll", "*.node", "*.pack", "*.wasm"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def crea(h, dove=A, prog="vecchio", env=None):
    env = env or ambiente(); dove.mkdir(parents=True, exist_ok=True); cartella = dentro(dove / NOMI[h])
    if cartella.exists():
        print(h, "c'è già"); return True
    base = ["install", h, "--portable", str(cartella), "--json"]
    r = vago(f"4.1 piano {h}", env, *base, "--dry-run", prog=prog)
    if r["exit"]:
        print(h, "piano", r["stderr"]); return False
    c = vago(f"4.1 crea {h}", env, *base, "--confirm", r["json"]["id"], prog=prog)
    peso = sum(f.stat().st_size for f in cartella.rglob("*") if f.is_file()) // 2**20
    shutil.rmtree(cartella / "cache/npm/_cacache", ignore_errors=True)
    comprimi(cartella / "versions")
    print(h, "creata: exit", c["exit"], c["secondi"], "s", peso, "MB, liberi", libero_gb(), "GB", corto(c["stderr"], 200))
    return not c["exit"]


if __name__ == "__main__":
    if sys.argv[1] == "crea":
        for h in sys.argv[2:] or H4:
            crea(h)
