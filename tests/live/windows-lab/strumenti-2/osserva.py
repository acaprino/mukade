"""Scenario 3: avvia le finestre richieste e registra ogni cambiamento su disco. Non scrive mai nei casi e non chiama Mukade.
Legge con condivisione completa (FILE_SHARE_DELETE), per non ostacolare le sostituzioni atomiche del programma."""
import ctypes, datetime, hashlib, json, os, subprocess, sys, time
from ctypes import wintypes as w
from pathlib import Path

RADICE = Path(__file__).resolve().parent.parent
if any((p / ".git").exists() for p in (RADICE, *RADICE.parents)):
    raise SystemExit("Il kit non si avvia dal repository: copialo prima in una cartella di prova (README.md)")
LAB = RADICE / os.environ.get("GIRO", "R019")
APP = Path(os.environ.get("PROGRAMMA") or RADICE / "programma 0.1.9" / "Mukade")
TRAY, LOG = LAB / "Tray", LAB / "prove" / "tray.jsonl"
k, u = ctypes.WinDLL("kernel32", use_last_error=True), ctypes.WinDLL("user32")
k.CreateFileW.restype = w.HANDLE
k.CreateFileW.argtypes = [w.LPCWSTR, w.DWORD, w.DWORD, w.LPVOID, w.DWORD, w.DWORD, w.HANDLE]
k.ReadFile.argtypes = [w.HANDLE, w.LPVOID, w.DWORD, w.LPDWORD, w.LPVOID]
k.CloseHandle.argtypes = [w.HANDLE]
PROC = ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)


def leggi(p):
    f = k.CreateFileW(str(p), 0x80000000, 7, None, 3, 0x80, None)
    if f == w.HANDLE(-1).value:
        return None
    try:
        pezzi, n, buf = [], w.DWORD(), ctypes.create_string_buffer(1 << 20)
        while k.ReadFile(f, buf, 1 << 20, ctypes.byref(n), None) and n.value:
            pezzi.append(buf.raw[:n.value])
        return b"".join(pezzi)
    finally:
        k.CloseHandle(f)


def scrivi(**riga):
    riga = {"t": datetime.datetime.now().isoformat(timespec="milliseconds"), **riga}
    with open(LOG, "a", encoding="utf-8") as f:
        f.write(json.dumps(riga, ensure_ascii=False) + "\n")


def vista(caso):
    """{percorso relativo: (byte, data)} dei dati di Mukade (senza WebView2 e cache), dei profili e delle sorgenti."""
    out = {}
    base = TRAY / caso
    for radice in (base / "casa/dati mukade/plugins", base / "profili"):
        for qui, dirs, files in os.walk(radice):
            for n in files:
                p = os.path.join(qui, n)
                try:
                    s = os.stat(p)
                except OSError:
                    continue
                out[os.path.relpath(p, base)] = (s.st_size, s.st_mtime_ns)
    return out


def dettaglio(rel, dati):
    try:
        d = json.loads(dati)
    except (ValueError, TypeError):
        return None
    n = Path(rel).name
    if n == "sync-status.json":
        return {c: d.get(c) for c in ("last_check", "last_sync", "revision", "pending", "blockers", "errors")}
    if n == "registry.json":
        return {"revision": d.get("revision"), "settings": d.get("settings"),
                "plugin": [(p["id"], p.get("targets"), [x.get("version") for x in p.get("distributions", []) if x.get("harness") in ("pi", "claude-code")]) for p in d.get("plugins", [])],
                "profili": [(t["id"], t["enabled"]) for t in d.get("targets", [])]}
    if n == "activity.json" and isinstance(d, list):
        return [(a.get("time"), a.get("action"), a.get("status"), a.get("message")) for a in d[-4:]]
    if n == "receipts.json":
        return {r: (v.get("version"), v.get("target_id"), v.get("plugin_id")) for r, v in d.items()} if isinstance(d, dict) else None
    if n == "settings.json":
        return d
    if os.sep + "plans" + os.sep in rel:
        return {"id": d.get("id"), "revision": d.get("revision"), "ops": [(o.get("kind"), o.get("plugin_id"), o.get("target_id"), o.get("from"), o.get("to")) for o in d.get("operations", [])],
                "blockers": d.get("blockers"), "warnings": d.get("warnings")}
    return None


def finestre(pid):
    trovate = []

    def una(h, _):
        p = w.DWORD()
        u.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value == pid:
            t = ctypes.create_unicode_buffer(200)
            u.GetWindowTextW(h, t, 200)
            c = ctypes.create_unicode_buffer(200)
            u.GetClassNameW(h, c, 200)
            if c.value == "Tauri Window" or t.value == "Mukade" or "tray" in c.value.lower():
                trovate.append((c.value, t.value, bool(u.IsWindowVisible(h)), bool(u.IsIconic(h))))
        return True
    u.EnumWindows(PROC(una), 0)
    return sorted(trovate)


def main():
    # Il computer non va in sospensione mentre si aspetta: una richiesta del processo, che finisce con lui.
    k.SetThreadExecutionState(0x80000000 | 0x00000001)
    LOG.parent.mkdir(exist_ok=True)
    richieste = TRAY / "richieste"
    richieste.mkdir(parents=True, exist_ok=True)
    attivi, viste, finestra, giro = {}, {}, {}, 0
    scrivi(evento="osservatore avviato", pid=os.getpid())
    while not (richieste / "fine").exists():
        for r in richieste.glob("*.avvia"):
            caso, env = r.stem, json.loads(r.read_text("utf-8"))
            r.unlink()
            err = open(TRAY / caso / "app-stderr.log", "ab")
            p = subprocess.Popen([str(APP / "mukade-ui.exe")], env=env, cwd=env["USERPROFILE"], stdin=subprocess.DEVNULL,
                                 stdout=subprocess.DEVNULL, stderr=err, creationflags=0x00000200)
            attivi[caso] = p
            (TRAY / caso / "pid.txt").write_text(str(p.pid))
            scrivi(evento="finestra avviata", caso=caso, pid=p.pid)
        for d in TRAY.iterdir():
            if d.name == "richieste" or not (d / "profili").is_dir():
                continue
            ora = vista(d.name)
            prima = viste.get(d.name)
            if prima is not None and ora != prima:
                for rel in sorted(ora.keys() | prima.keys()):
                    if ora.get(rel) == prima.get(rel):
                        continue
                    if rel not in ora:
                        scrivi(caso=d.name, file=rel, evento="tolto")
                        continue
                    dati = leggi(d / rel)
                    scrivi(caso=d.name, file=rel, evento="cambiato" if rel in prima else "nuovo", byte=ora[rel][0],
                           sha=hashlib.sha256(dati).hexdigest()[:16] if dati is not None else "illeggibile", contiene=dettaglio(rel, dati))
            viste[d.name] = ora
        for caso, p in list(attivi.items()):
            if p.poll() is not None:
                scrivi(evento="finestra terminata", caso=caso, pid=p.pid, exit=p.returncode)
                del attivi[caso]
            elif giro % 3 == 0:
                f = finestre(p.pid)
                if f != finestra.get(caso):
                    scrivi(evento="finestre", caso=caso, pid=p.pid, stato=f)
                    finestra[caso] = f
        giro += 1
        time.sleep(1)
    scrivi(evento="osservatore fermato")


main()
