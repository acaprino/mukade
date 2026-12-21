"""Caso C: profilo disabilitato, plugin deselezionato ma installato e plugin estraneo, nello stesso profilo della prova."""
import importlib.util, json, sys
from pathlib import Path
s = importlib.util.spec_from_file_location("caso", Path(__file__).with_name("caso.py")); m = importlib.util.module_from_spec(s); s.loader.exec_module(m)
sys.stdout.reconfigure(encoding="utf-8")
uno = m.TRAY / "C/profili/uno è 日本"
if sys.argv[1] == "prima":
    m.salva("C", "save_plugin", plugin=m.plugin("C", "alfa", ["uno", "due"]))
    m.salva("C", "save_plugin", plugin=m.plugin("C", "beta", ["uno"]))
else:
    reg = m.plugins("C", "registry")
    due = next(t for t in reg["targets"] if t["id"] == "due")
    m.salva("C", "save_target", target=due | {"enabled": False})
    beta = next(p for p in m.plugins("C", "registry")["plugins"] if p["id"] == "prova-beta")
    m.salva("C", "save_plugin", plugin=beta | {"targets": []})
    estraneo = m.lab.PLUGIN / "estraneo"
    assert estraneo.exists()
    cfg = uno / "settings.json"
    d = json.loads(cfg.read_text("utf-8"))
    d["packages"].append(str(estraneo))
    d["impostazione-della-persona"] = "non toccare"
    cfg.write_text(json.dumps(d, indent=2, ensure_ascii=False), "utf-8")
    print(cfg.read_text("utf-8"))
reg = m.plugins("C", "registry")
print("C revisione", reg["revision"], [(t["id"], t["enabled"]) for t in reg["targets"]], [(p["id"], p["targets"]) for p in reg["plugins"]])
