"""Lo stato di partenza della sezione 4, tutto con la 0.1.8: sessioni, plugin 1.0.0, e una copia per ripartire ogni volta da qui."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
from s4 import *
STATO0 = S4 / "stato0"
ENV = ambiente()
E = "S4 stato0"


def interno(h, radice):
    return radice / NOMI[h] / "home" / "progetto interno (è)"


def prepara():
    avvia_modello()
    for h in H4:
        configura(h, A / NOMI[h] / HOME[h])
        for nome, cwd in (("esterna", ESTERNO), ("interna", interno(h, A))):
            r = sessione(f"{E} {h} sessione {nome}", h, A / NOMI[h] / ESEGUIBILE[h], ENV, f"Sessione {nome} di {h}", cwd)
            verifica("4.1", f"{h}: sessione {nome} con la 0.1.8 in A", not r["exit"] and r["nuove"], corto(r["stdout"] or r["stderr"], 160))
    t = {x["harness"]: x for x in muk(E, ENV, "discover", prog="vecchio")["json"]}
    sorgente(S4, "alfa", "1.0.0"); sorgente(S4, "beta", "1.0.0")
    for h in H4:
        x = t[REG[h]]; dentro(x["executable"]); dentro(x["config_root"])
        r = muk(E, ENV, "save_target", {"revision": rev(E, ENV, "vecchio"), "target": {"id": REG[h], "name": x["name"], "harness": REG[h], "root": x["config_root"], "executable": x["executable"], "enabled": True}}, prog="vecchio")
        if r["exit"]: print("salvataggio", h, r["stderr"])
    r = muk(E, ENV, "save_plugin", {"revision": rev(E, ENV, "vecchio"), "plugin": plugin(S4, "alfa", [REG[h] for h in H4])}, prog="vecchio")
    if r["exit"]: print("plugin", r["stderr"])
    c, p, a = piano(E, ENV, prog="vecchio")
    ric = ricevute(ENV)
    verifica("4.1", "0.1.8 installa la 1.0.0 nelle quattro copie in A", a and not a["exit"] and len(ric) == 4 and all(v["version"] == "1.0.0" for v in ric.values()), corto({"operazioni": ops(p), "blocchi": p.get("blockers"), "errore": (a or c)["stderr"][:300], "ricevute": {k[0]: v["version"] for k, v in ric.items()}}))
    for h in H4:
        r = sessione(f"{E} {h} skill", h, A / NOMI[h] / ESEGUIBILE[h], ENV, SKILL[h], ESTERNO)
        verifica("4.1", f"{h}: il modello riceve la 1.0.0 dalla copia in A", not r["exit"] and visto(r["marche"]) == "1.0.0", corto({"exit": r["exit"], "marche": r["marche"]["prova-alfa"], "err": r["stderr"][-200:]}))


PEZZI = ("home", ".vago", "tmp", "vago-portable.json")


def salva():
    """Copia profilo, marcatore, identità e launcher di ogni copia, più i dati di Mukade e di Vago. I programmi (versions) restano dove sono."""
    STATO0.mkdir()
    for h in H4:
        for p in (*PEZZI, ESEGUIBILE[h]):
            o = A / NOMI[h] / p; d = STATO0 / NOMI[h] / p; d.parent.mkdir(parents=True, exist_ok=True)
            shutil.copytree(o, d, symlinks=True) if o.is_dir() else shutil.copy2(o, d)
    shutil.copytree(CASA, STATO0 / "Casa", symlinks=True)
    shutil.copytree(S4 / "sorgenti", STATO0 / "sorgenti")
    print("stato0 salvato,", sum(f.stat().st_size for f in STATO0.rglob("*") if f.is_file()) // 2**20, "MB")


def rifai(quali=H4):
    """Riporta le copie in A com'erano alla fine della preparazione, qualunque cosa sia successa dopo."""
    for h in quali:
        qui = next((r / NOMI[h] for r in (A, B, C) if (r / NOMI[h] / "versions").is_dir()), None)
        assert qui, f"copia persa: {h}"
        dove = A / NOMI[h]
        if qui != dove:
            if dove.exists(): togli(dove)
            A.mkdir(exist_ok=True); qui.rename(dove)
        for p in list(dove.iterdir()):
            if p.name not in ("versions", "cache"):
                togli(p)
        for p in (STATO0 / NOMI[h]).iterdir():
            shutil.copytree(p, dove / p.name, symlinks=True) if p.is_dir() else shutil.copy2(p, dove / p.name)
        tieni = {v["argv"][0] for v in leggi(dove / "vago-portable.json")["program"]["versions"].values()}
        # Clean toglie la build originale: quella rimasta è la stessa versione dello stesso pacchetto e ne riprende il nome.
        (voluta,) = tieni; rimaste = sorted((dove / "versions").iterdir(), key=lambda v: v.stat().st_mtime)
        assert rimaste, f"nessun programma in {dove}: va ricreato"
        if voluta not in [v.name for v in rimaste]: rimaste[-1].rename(dove / "versions" / voluta)
        for v in (dove / "versions").iterdir():
            if v.name not in tieni: togli(v)
        shutil.rmtree(dove / "cache/npm/_cacache", ignore_errors=True)
    for r in (B, C):
        if r.exists():
            for h in quali: togli(r / NOMI[h])
            if not any(r.iterdir()): r.rmdir()
    if set(quali) == set(H4):
        togli(CASA); shutil.copytree(STATO0 / "Casa", CASA, symlinks=True)
        togli(S4 / "sorgenti"); shutil.copytree(STATO0 / "sorgenti", S4 / "sorgenti")


if __name__ == "__main__":
    for x in sys.argv[1:]: globals()[x]()
