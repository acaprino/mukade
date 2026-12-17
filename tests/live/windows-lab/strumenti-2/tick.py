"""Fotografia di ogni caso della tray prima e dopo lo scatto del timer vero, e confronto.
  python -I tick.py prima NOME CASO...   |   python -I tick.py dopo NOME CASO..."""
import sys, json
from pathlib import Path
sys.path.insert(0, str(Path(__file__).parent))
import caso
lab = caso.lab
sys.stdout.reconfigure(encoding="utf-8")


def stato(c):
    d = caso.dati(c); leggi = lambda n, a: json.loads((d / n).read_text("utf-8")) if (d / n).exists() else a
    s, act = leggi("sync-status.json", {}), leggi("activity.json", [])
    act = act if isinstance(act, list) else act.get("events") or act.get("activity") or []
    return {"last_check": s.get("last_check"), "last_sync": s.get("last_sync"), "pending": s.get("pending"), "blockers": s.get("blockers"), "errors": s.get("errors"),
            "attivita": len(act), "ultime": [(a.get("time"), a.get("action"), a.get("status"), a.get("message")) for a in act[-3:]],
            "piani": sorted(p.name for p in (d / "plans").glob("*.json")) if (d / "plans").exists() else [],
            "ricevute": {r: (v.get("plugin_id"), v.get("target_id"), v.get("version")) for r, v in leggi("receipts.json", {}).items()},
            "settings": leggi("registry.json", {}).get("settings"), "foto": lab.foto([caso.TRAY / c / "profili", d])}


def dove(nome, c):
    f = lab.PROVE / "tick" / f"{nome}-{c}.json"; f.parent.mkdir(parents=True, exist_ok=True); return f


if sys.argv[1] == "prima":
    for c in sys.argv[3:]:
        s = stato(c); dove(sys.argv[2], c).write_text(json.dumps(s, ensure_ascii=False, indent=1), "utf-8")
        print(lab.ora(), c, "last_sync", s["last_sync"], "| piani", len(s["piani"]), "| attività", s["attivita"], "|", sorted(v for v in s["ricevute"].values()), "|", s["settings"])
else:
    for c in sys.argv[3:]:
        a, b = json.loads(dove(sys.argv[2], c).read_text("utf-8")), stato(c)
        d = lab.confronta(a["foto"], b["foto"]); nuovi = [p for p in b["piani"] if p not in a["piani"]]
        print(f"\n{lab.ora()} == {c}: last_check {a['last_check']} -> {b['last_check']} | last_sync {a['last_sync']} -> {b['last_sync']} | attività {a['attivita']} -> {b['attivita']} | piani nuovi {len(nuovi)} | pending {b['pending']} | blocchi {b['blockers']} | errori {b['errors']}")
        print("   ricevute", sorted(a["ricevute"].values()), "->", sorted(b["ricevute"].values()))
        for x in b["ultime"][-max(0, b["attivita"] - a["attivita"]):] if b["attivita"] > a["attivita"] else []: print("   attività:", x)
        for k, v in d.items():
            if v: print("  ", k, len(v), [x.replace(str(caso.TRAY / c), "").replace("\\casa\\dati mukade\\plugins", "<dati>") for x in v][:9])
