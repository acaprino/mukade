"""Apre mukade-ui.exe su un desktop di Windows separato, che non si vede: la pagina si guida dalla porta di debug con ui.mjs.
  python -I nascosta.py avvia NOME PORTA CASA...   CASA: s4 (Casa delle copie portabili) | nuova (cartella dati che non esiste ancora)
  python -I nascosta.py ferma NOME"""
import ctypes, json, os, subprocess, sys, time
from ctypes import wintypes as w
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from prova import *
import s4
k, u = ctypes.WinDLL("kernel32", use_last_error=True), ctypes.WinDLL("user32", use_last_error=True)
NASCOSTE = lab.LAB / "finestre nascoste"


class STARTUPINFO(ctypes.Structure):
    _fields_ = [("cb", w.DWORD), ("r1", w.LPWSTR), ("lpDesktop", w.LPWSTR), ("lpTitle", w.LPWSTR)] + [(n, w.DWORD) for n in ("x", "y", "cx", "cy", "cc", "ccy", "fa", "flags")] + [("show", w.WORD), ("r2", w.WORD), ("r3", ctypes.c_void_p), ("i", w.HANDLE), ("o", w.HANDLE), ("e", w.HANDLE)]


class PROCESSINFO(ctypes.Structure):
    _fields_ = [("hp", w.HANDLE), ("ht", w.HANDLE), ("pid", w.DWORD), ("tid", w.DWORD)]


def ambiente(nome, porta, casa):
    if casa == "s4": env = s4.ambiente()
    elif casa == "nuova": env = lab.ambiente(NASCOSTE / nome / "casa", prefix=lab.NPM)
    else: env = lab.ambiente(Path(casa), prefix=lab.NPM) | QUIETE
    if casa == "nuova":
        env["MUKADE_DATA_DIR"] = str(NASCOSTE / nome / "casa" / "dati mai creati")
    if os.environ.get("DATI"): env["MUKADE_DATA_DIR"] = os.environ["DATI"]
    return env | {"WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": f"--remote-debugging-port={porta}"}


def lancia(env, desktop="MukadeProve"):
    u.CreateDesktopW.restype = w.HANDLE; u.CreateDesktopW.argtypes = [w.LPCWSTR, ctypes.c_void_p, ctypes.c_void_p, w.DWORD, w.DWORD, ctypes.c_void_p]
    d = u.CreateDesktopW(desktop, None, None, 0, 0x01FF, None)
    if not d: raise ctypes.WinError(ctypes.get_last_error())
    s = STARTUPINFO(); s.cb = ctypes.sizeof(s); s.lpDesktop = "WinSta0\\" + desktop; p = PROCESSINFO()
    blocco = ctypes.create_unicode_buffer("".join(f"{a}={b}\0" for a, b in sorted(env.items(), key=lambda x: x[0].upper())) + "\0")
    exe = str(lab.APP / "mukade-ui.exe"); k.CreateProcessW.argtypes = [w.LPCWSTR, w.LPWSTR, ctypes.c_void_p, ctypes.c_void_p, w.BOOL, w.DWORD, ctypes.c_void_p, w.LPCWSTR, ctypes.c_void_p, ctypes.c_void_p]
    if not k.CreateProcessW(exe, ctypes.create_unicode_buffer(f'"{exe}"'), None, None, False, 0x400 | 0x200, blocco, env["USERPROFILE"], ctypes.byref(s), ctypes.byref(p)): raise ctypes.WinError(ctypes.get_last_error())
    return p.pid, d, p.hp


if __name__ == "__main__":
    nome = sys.argv[2]; cart = NASCOSTE / nome
    if sys.argv[1] == "avvia":
        porta, casa = int(sys.argv[3]), sys.argv[4]; cart.mkdir(parents=True, exist_ok=True); env = ambiente(nome, porta, casa)
        for v in ("USERPROFILE", "MUKADE_DATA_DIR", "VAGO_DATA_DIR", "VAGO_PORTABLES_FILE"):
            if env.get(v): dentro(env[v])
        Path(env["USERPROFILE"]).mkdir(parents=True, exist_ok=True)
        pid, d, hp = lancia(env); (cart / "pid.txt").write_text(str(pid)); print(lab.ora(), nome, "pid", pid, "porta", porta, flush=True)
        # Il desktop vive finché lo tiene qualcuno: le finestre della pagina ci si agganciano in pochi secondi.
        k.WaitForSingleObject.argtypes = [w.HANDLE, w.DWORD]; r = k.WaitForSingleObject(hp, 8000)
        print(lab.ora(), "vivo" if r == 0x102 else "finito subito")
    else:
        pid = (cart / "pid.txt").read_text(); t = {p["ProcessId"]: p for p in processi()}; p = t.get(int(pid))
        if not p or p["Name"].lower() != "mukade-ui.exe" or "Mukade Test" not in (p["ExecutablePath"] or ""): print(nome, "già chiuso")
        else: print(nome, subprocess.run(["taskkill", "/F", "/T", "/PID", pid], capture_output=True, text=True).returncode == 0 and "fermato")
