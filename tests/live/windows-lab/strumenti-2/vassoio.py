"""Sceglie una voce del menu vero della tray per un'istanza: python -I vassoio.py PID "Voce"
UI Automation preme l'icona (clic sinistro della shell), Win32 legge e sceglie la voce nel menu di quel processo."""
import ctypes, subprocess, sys, time
from ctypes import wintypes as w
from pathlib import Path
sys.stdout.reconfigure(encoding="utf-8")
u = ctypes.WinDLL("user32")
u.PostMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
u.FindWindowW.restype = w.HWND
QUI = Path(__file__).parent
PS = r"""
$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.Encoding]::UTF8
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A=[System.Windows.Automation.AutomationElement]; $S=[System.Windows.Automation.TreeScope]; $V=[System.Windows.Automation.Condition]::TrueCondition
function PerClasse($c){ $A::RootElement.FindAll($S::Children,(New-Object System.Windows.Automation.PropertyCondition($A::ClassNameProperty,$c))) }
function Icone { foreach($c in 'Shell_TrayWnd','TopLevelWindowForOverflowXamlIsland'){ foreach($f in PerClasse $c){ foreach($e in $f.FindAll($S::Descendants,$V)){ if($e.Current.Name -like 'Mukade*Automatic plugin sync*'){ $e } } } } }
$i=@(Icone)
for($giro=0; $giro -lt 4 -and $i.Count -le INDICE; $giro++){ foreach($b in PerClasse 'Shell_TrayWnd'){ foreach($e in $b.FindAll($S::Descendants,$V)){ if($e.Current.Name -match 'icone nascoste|hidden icons' -and $e.Current.ClassName -match 'SystemTray'){ $p=$null; if($e.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern,[ref]$p)){$p.Toggle()} elseif($e.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern,[ref]$p)){$p.Invoke()}; break } } }; Start-Sleep -Milliseconds 800; $i=@(Icone) }
"icone $($i.Count)"
if(INDICE -lt $i.Count){ $p=$null; [void]$i[INDICE].TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern,[ref]$p); $p.Invoke(); "premuta INDICE" }
"""


def menu_aperto():
    for _ in range(25):
        h = u.FindWindowW("#32768", None)
        if h and u.IsWindowVisible(h):
            p = w.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(p))
            return h, p.value
        time.sleep(0.1)
    return None, None


if __name__ == "__main__":
    atteso, voce = int(sys.argv[1]), sys.argv[2]
    indice, n = 0, 1
    while indice < n:
        r = subprocess.run(["powershell.exe", "-NoProfile", "-Command", PS.replace("INDICE", str(indice))], capture_output=True, timeout=60)
        detto = r.stdout.decode("utf-8", "replace").split("\n")
        n = int(next(x for x in detto if x.startswith("icone ")).split()[1])
        h, pid = menu_aperto()
        print(f"icona {indice + 1} di {n}: menu del processo {pid}")
        if pid == atteso:
            sys.exit(subprocess.run([sys.executable, "-I", str(QUI / "finestra.py"), "voce", str(pid), voce]).returncode)
        if h:
            u.PostMessageW(h, 0x0100, 0x1B, 0)  # Esc a quel menu soltanto
            time.sleep(0.4)
        indice += 1
    sys.exit("icona del processo non trovata")
