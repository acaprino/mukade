"""3.W: una revisione aperta nella finestra mentre da fuori cambia qualcosa: confermarla non deve applicare ciò che non è stato letto.  python -I revisione.py PORTA CASO..."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import caso
from nascosta import *
PREMI = "js=(() => { const b = [...document.querySelectorAll('[role=dialog] button')].find(b => /^Apply/.test(b.textContent)); if (!b) return 'nessun pulsante Apply'; b.click(); return b.textContent + (b.disabled ? ' (spento)' : ''); })()"


def ui(porta, *passi):
    r = subprocess.run([NODE, str(Path(__file__).with_name("ui.mjs")), str(porta), *passi], capture_output=True, timeout=170)
    return r.stdout.decode("utf-8", "replace") + r.stderr.decode("utf-8", "replace")


def stato(c):
    d = caso.dati(c); imp = leggi(caso.TRAY / c / "profili/uno è 日本/settings.json") or {}
    return {"ricevuta": {tuple(json.loads(k)): v["version"] for k, v in (leggi(d / "receipts.json") or {}).items()}, "voci": len(imp.get("packages", []))}


CASI = {
    "W1": ("la stessa modifica già applicata da riga di comando", lambda c: caso.plugins(c, "sync_now")),
    "W2": ("la sorgente è passata alla 3.0.0", lambda c: caso.versione(c, "alfa", "3.0.0-sostituisce")),
    "W3": ("il profilo è stato disabilitato", lambda c: caso.salva(c, "save_target", target={**next(t for t in caso.plugins(c, "registry")["targets"] if t["id"] == "uno"), "enabled": False})),
    "W4": ("il plugin è stato deselezionato", lambda c: caso.salva(c, "save_plugin", plugin=caso.plugin(c, "alfa", []))),
    "W5": ("la copia installata è stata tolta a mano dal profilo", lambda c: (caso.TRAY / c / "profili/uno è 日本/settings.json").write_text("{}", "utf-8")),
}
porta = int(sys.argv[1])
for c in sys.argv[2:]:
    nome, fuori = CASI[c]; caso.PORTE[c] = porta; caso.prepara(c); caso.plugins(c, "sync_now"); caso.versione(c, "alfa", "2.0.0")
    pid, d, hp = lancia(caso.ambiente(c)); cart = NASCOSTE / c; cart.mkdir(parents=True, exist_ok=True); (cart / "pid.txt").write_text(str(pid))
    try:
        print(ui(porta, "vai=Plugins", "pausa=1500", "premi=Check now", "attendi=1 change ready to apply", "premi=Review", "pausa=700", "dialogo")[-500:])
        prima = stato(c); fuori(c); mezzo = stato(c)
        detto = ui(porta, PREMI, "pausa=5000", "dialogo", "testo"); dopo = stato(c)
        (lab.PROVE / f"revisione-{c}.txt").write_text(detto, "utf-8")
        righe = [x for x in detto.splitlines() if re.search(r"(?i)apply|changed|stale|out of date|review|ready|error|again|waiting|paused|In sync|left out|refus", x)]
        print(c, "prima", prima, "| dopo il cambiamento", mezzo, "| dopo Apply", dopo); print("   ", "\n    ".join(righe[:14]))
        v = list(dopo["ricevuta"].values())
        bene = {"W1": v == ["2.0.0"] and dopo["voci"] == 1, "W2": v in (["2.0.0"], ["1.0.0"]) and dopo["voci"] == 1, "W3": dopo == mezzo, "W4": dopo == mezzo, "W5": dopo["voci"] <= 1}[c]
        verifica("3.W", f"revisione aperta, {nome}: confermarla non applica altro da ciò che si è letto", bene, corto({"prima": str(prima), "dopo il cambiamento": str(mezzo), "dopo Apply": str(dopo), "pagina": righe[:8]}, 1200), f"prove/revisione-{c}.txt")
    finally:
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], capture_output=True)
