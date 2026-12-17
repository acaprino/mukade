"""Finestre e menu di un solo processo del laboratorio, via Win32.
  python -I finestra.py chiudi PID          SC_CLOSE alla finestra: è ciò che mandano Alt+F4 e «Chiudi finestra» della barra
  python -I finestra.py voce PID "Testo"    sceglie una voce del menu già aperto da quel processo
  python -I finestra.py riduci PID          SC_MINIMIZE, come il pulsante di riduzione
  python -I finestra.py stato PID"""
import ctypes, sys, time
from ctypes import wintypes as w
u = ctypes.WinDLL("user32", use_last_error=True)
u.SendMessageTimeoutW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM, w.UINT, w.UINT, ctypes.POINTER(ctypes.c_size_t)]
u.GetMenuStringW.argtypes = [w.HMENU, w.UINT, w.LPWSTR, ctypes.c_int, w.UINT]
u.GetMenuItemCount.argtypes = [w.HMENU]
u.PostMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
PROC = ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
sys.stdout.reconfigure(encoding="utf-8")


def finestre(pid):
    out = []

    def una(h, _):
        p = w.DWORD()
        u.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value == pid:
            c = ctypes.create_unicode_buffer(100); u.GetClassNameW(h, c, 100)
            t = ctypes.create_unicode_buffer(200); u.GetWindowTextW(h, t, 200)
            out.append((h, c.value, t.value, bool(u.IsWindowVisible(h))))
        return True
    u.EnumWindows(PROC(una), 0)
    return out


azione, pid = sys.argv[1], int(sys.argv[2])
if azione == "stato":
    print(*[f for f in finestre(pid) if f[1] in ("Tauri Window", "#32768", "tray_icon_app")], sep="\n")
elif azione == "chiudi":
    h = next(h for h, c, t, v in finestre(pid) if c == "Tauri Window" and v)
    print("SC_CLOSE a", h, "->", bool(u.PostMessageW(h, 0x0112, 0xF060, 0)))
elif azione == "riduci":
    h = next(h for h, c, t, v in finestre(pid) if c == "Tauri Window" and v)
    print("SC_MINIMIZE a", h, "->", bool(u.PostMessageW(h, 0x0112, 0xF020, 0)))
elif azione == "voce":
    for _ in range(30):
        menu = [h for h, c, t, v in finestre(pid) if c == "#32768" and v]
        if menu:
            break
        time.sleep(0.1)
    else:
        raise SystemExit("nessun menu aperto da questo processo")
    r = ctypes.c_size_t()
    u.SendMessageTimeoutW(menu[0], 0x01E1, 0, 0, 2, 2000, ctypes.byref(r))  # MN_GETHMENU
    voci = []
    for i in range(u.GetMenuItemCount(r.value)):
        b = ctypes.create_unicode_buffer(100); u.GetMenuStringW(r.value, i, b, 100, 0x400); voci.append(b.value)
    print("voci del menu:", voci)
    i = voci.index(sys.argv[3])
    # Evidenzia proprio quella voce (le frecce dipendono da quale è già evidenziata) e controlla prima di premere Invio.
    u.SendMessageTimeoutW(menu[0], 0x01E5, i, 0, 2, 2000, ctypes.byref(r2 := ctypes.c_size_t()))  # MN_SELECTITEM
    time.sleep(0.15)
    u.GetMenuState.argtypes = [w.HMENU, w.UINT, w.UINT]
    accese = [n for n in range(len(voci)) if u.GetMenuState(r.value, n, 0x400) & 0x80]
    print("evidenziata:", [voci[n] for n in accese])
    if accese != [i]: raise SystemExit("la voce voluta non è evidenziata: non premo Invio")
    u.PostMessageW(menu[0], 0x0100, 0x0D, 0)  # Invio
    print(time.strftime("%H:%M:%S"), "scelta:", voci[i])
