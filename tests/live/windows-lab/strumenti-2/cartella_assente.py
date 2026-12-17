"""1.V: un profilo salvato resta modificabile quando la sua cartella o il suo programma non ci sono più, e la proprietà dei plugin non si perde."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from concorrenza import *
S = lab.LAB / "S5"
for h in sys.argv[1:] or ("pi", "codex"):
    nome = f"cartella assente {h}"; base = S / nome
    if base.exists(): togli(base)
    base, env = nuovo(nome, (h,)); scegli(nome, base, env, (h,), "1.0.0"); piano(nome, env)
    home = home_di(h, env); via = home.with_name(home.name + " via"); ric = leggi(dati_plugin(env) / "receipts.json")
    home.rename(via)
    voce = next(x for x in leggi(dati_plugin(env) / "registry.json")["targets"] if x["id"] == h)
    def salva(**k): return muk(nome, env, "save_target", {"revision": rev(nome, env), "target": voce | k})
    r = salva(enabled=False, name="Spento")
    verifica("1.V", f"{h}: cartella del profilo assente, si può spegnere e rinominare", r["exit"] == 0, corto({"exit": r["exit"], "errore": r["stderr"][:300]}))
    r2 = salva(executable=str(base / "altro programma.exe")); verifica("1.V", f"{h}: cartella assente, cambiare programma resta rifiutato", r2["exit"] != 0, corto(r2["stderr"], 200))
    via.rename(home); r3 = salva(enabled=True, name=h); c, p, _ = piano(nome, env, applica=False)
    verifica("1.V", f"{h}: cartella tornata, profilo riacceso: ricevute intatte e niente da rifare", r3["exit"] == 0 and leggi(dati_plugin(env) / "receipts.json") == ric and not ops(p) and not p.get("blockers"), corto({"ops": ops(p), "blocchi": p.get("blockers"), "versioni": versioni(nome, env)}, 600))
