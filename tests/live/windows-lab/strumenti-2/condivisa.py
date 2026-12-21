"""Claude Code: il passaggio dalla cartella condivisa della 0.1.9 a quella di ogni profilo, e che cosa perde un plugin quando viene aggiornato.
  PROGRAMMA=<cartella del programma sotto esame> python -I condivisa.py [comandi] [mukade]     senza argomenti li fa tutti e due, in quest'ordine
comandi  solo i comandi di Claude Code su un profilo e un marketplace usa e getta. CL.8: `marketplace remove` lascia stare la cartella. Controllo di CL.9: `uninstall`
         cancella i dati e le opzioni messi qui (se restano, i percorsi usati dalla prova sono sbagliati e CL.9 non dice niente). `plugin update` invece li conserva?
mukade   1.J: due profili con il plugin messo dalla 0.1.9. CL.9: dati e opzioni dopo il primo aggiornamento, che toglie il marketplace, e dopo il secondo, che non lo toglie."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from isolamento import *
H, NOME, ID = "claude_code", "condivisa", "prova-alfa@mukade-riga-uno"


def mercato(root): return Path(leggi(root / "plugins" / "known_marketplaces.json")["mukade-riga-uno"]["installLocation"])
def memoria(root, ide=ID): return root / "plugins" / "data" / ide.replace("@", "-") / "memo.txt"
def versione(root, ide): return [v["version"] for v in (leggi(root / "plugins" / "installed_plugins.json") or {"plugins": {}})["plugins"].get(ide, [])]
def tocchi(prima, dopo): return {k: v[:3] for k, v in lab.confronta(prima, dopo).items() if v and k != "aggiunti"}


def pianta(root, ide=ID):
    memoria(root, ide).parent.mkdir(parents=True, exist_ok=True); memoria(root, ide).write_text("da tenere", "utf-8")
    f = root / "settings.json"; f.write_text(json.dumps((leggi(f) or {}) | {"pluginConfigs": {ide: {"options": {"prova": "valore"}}}}), "utf-8")


def resta(root, ide=ID):
    o = (((leggi(root / "settings.json") or {}).get("pluginConfigs") or {}).get(ide) or {}).get("options")
    return {"dati": memoria(root, ide).exists(), "opzioni": o == {"prova": "valore"}}


def riga(env, profili):
    reg = leggi(dati_plugin(env) / "registry.json")
    return muk(NOME, env, "save_plugin", {"revision": rev(NOME, env), "plugin": next(g for g in reg["plugins"] if g["id"] == "riga-uno") | {"targets": profili}})


def comandi():
    base, env = prepara("condivisa comandi", H); root = home_di(H, env); m = base / "mercato di controllo"; ide = "prova-alfa@controllo"; detto = {}
    def offri(v):
        shutil.copytree(lab.PLUGIN / "versioni-2" / f"alfa-{v}", m / v, dirs_exist_ok=True)
        lab.scrivi(m / ".claude-plugin" / "marketplace.json", json.dumps({"name": "controllo", "owner": {"name": "Prova"}, "plugins": [{"name": "prova-alfa", "source": f"./{v}", "version": v}]}))
    def cl(*a):
        r = corri(f"condivisa comandi {a[0]} {a[1]}", [EXE[H], "plugin", *a], env_profilo(H, env, root)); detto[" ".join(a)[:60]] = (r["exit"], (r["stdout"] + r["stderr"])[-160:]); return r
    offri("1.0.0"); cl("marketplace", "add", str(m)); cl("install", ide); pianta(root, ide); v1 = versione(root, ide); cl("uninstall", ide, "--scope", "user"); tolto = resta(root, ide)
    valido = v1 == ["1.0.0"] and not versione(root, ide) and not any(tolto.values())
    esito("CL.9", "controllo: `uninstall` da solo cancella i dati e le opzioni messi dalla prova", "PASS" if valido else "NOTA", corto({"installata": v1, "dopo uninstall": tolto, "comandi": detto}, 1200))
    cl("install", ide); pianta(root, ide); offri("2.0.0"); cl("marketplace", "update", "controllo"); cl("update", ide, "--scope", "user"); tenuto = resta(root, ide)
    esito("CL.9", "`plugin update` porta alla 2.0.0 e conserva dati e opzioni", "PASS" if versione(root, ide) == ["2.0.0"] and all(tenuto.values()) else "NOTA", corto({"versione": versione(root, ide), "resta": tenuto, "comandi": detto}, 1200))
    foto = lab.foto([m]); r = cl("marketplace", "remove", "controllo"); d = lab.confronta(foto, lab.foto([m])); dopo = resta(root, ide)
    salva = verifica("CL.8", "`marketplace remove` disinstalla i plugin del marketplace e lascia intatta la sua cartella", r["exit"] == 0 and not any(d.values()) and not versione(root, ide), corto({"cartella": {k: v[:3] for k, v in d.items() if v}, "versione": versione(root, ide), "resta": dopo, "comando": detto["marketplace remove controllo"]}, 1200))
    return valido, salva


def con_mukade(valido):
    PROG["nuovo"] = lab.RADICE / "programma 0.1.9" / "Mukade"; base, env, home, due = due_profili(NOME, H); piano(NOME, env)
    _, u0 = vede(f"{NOME} uno con la 0.1.9", H, env, home); _, d0 = vede(f"{NOME} due con la 0.1.9", H, env, due); comune = mercato(home); insieme = mercato(due) == comune; pianta(home)
    PROG["nuovo"] = lab.APP; sorgente(base, "alfa", "2.0.0"); riga(env, [H]); foto, foto_due = lab.foto([comune]), lab.foto([due]); _, p, a = piano(NOME, env)
    vecchia, disco_due = tocchi(foto, lab.foto([comune])), {k: v[:3] for k, v in lab.confronta(foto_due, lab.foto([due])).items() if v}; primo = resta(home)
    _, u1 = vede(f"{NOME} uno aggiornato", H, env, home); _, d1 = vede(f"{NOME} due lasciato fuori", H, env, due); una = copie(NOME, env, H)
    stato = {"con la 0.1.9": (u0, d0, "stessa cartella" if insieme else "cartelle diverse"), "operazioni": ops(p), "apply": a and (a["exit"], a["stderr"][:300]), "modello dopo": (u1, d1), "uno": str(mercato(home))[-50:], "due": str(mercato(due))[-50:],
             "tolti o cambiati nella vecchia": vecchia, "disco di due": disco_due, "copie": [(q[1], q[3]) for q in una]}
    verifica("1.J", "claude_code: il profilo aggiornato passa alla sua cartella, l'altro resta alla 1.0.0 sulla vecchia, intatta", insieme and u0 == d0 == d1 == "1.0.0" and u1 == "2.0.0" and mercato(home) != comune and mercato(due) == comune and len(una) == 1 and not vecchia and not disco_due, corto(stato, 1500))
    pianta(home); qui = sorgente(base, "alfa", "2.0.0")
    for f in qui.rglob("*"):
        if f.is_file() and b"2.0.0" in f.read_bytes(): f.write_bytes(f.read_bytes().replace(b"2.0.0", b"3.0.0"))
    piano(NOME, env); secondo = resta(home); _, u2 = vede(f"{NOME} uno alla 3.0.0", H, env, home)
    for quale, r in (("il primo aggiornamento, che toglie il marketplace", primo), ("il secondo, che disinstalla e installa", secondo)):
        esito("CL.9", f"dati e opzioni del plugin restano dopo {quale}", ("PASS" if all(r.values()) else "FAIL") if valido else "BLOCKED", corto({"resta": r, "modello": u2, "controllo valido": valido}))
    riga(env, [H, "due"]); piano(NOME, env); _, p2, _ = piano(NOME, env, applica=False); _, u3 = vede(f"{NOME} uno alla fine", H, env, home); _, d3 = vede(f"{NOME} due alla fine", H, env, due)
    verifica("1.J", "claude_code: aggiornato anche l'altro, ognuno ha la sua cartella e non resta niente da fare", u3 == d3 == "3.0.0" and len({mercato(home), mercato(due), comune}) == 3 and not ops(p2), corto({"modello": (u3, d3), "resta": ops(p2), "cartelle": [str(mercato(r))[-40:] for r in (home, due)]}, 900))


if __name__ == "__main__":
    quali = sys.argv[1:] or ["comandi", "mukade"]; print("modello finto:", avvia_modello())
    valido, salva = comandi() if "comandi" in quali else (True, True)
    if not salva: print("marketplace remove tocca la cartella: la parte con Mukade non parte")
    elif "mukade" in quali: con_mukade(valido)
