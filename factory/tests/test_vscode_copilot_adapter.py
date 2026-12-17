"""The VS Code Copilot adapter (`skills/`, `instructions/<slug>.instructions.md`, `mcp.json`)."""
import json

from muro import build_release
from muro.delivery import install_note, vscode_copilot_mcp
from muro.vscode_copilot_adapter import write_vscode_copilot_adapter

TEXT = "Demo facts: this package verifies the requested test artifact."
SERVER = {"name": "stub", "source": "demo", "run": ["python", "<package_root>/scripts/demo/server.py"],
          "env": {"DATA": "<package_root>/scripts/demo/data"}}
PLUGIN = {"slug": "muro", "name": "Muro", "command": "muro", "version": "0.1.0"}


def adapter(project, tmp_path):
    return build_release(project / "sources.json", project, tmp_path / "out") / "adapters" / "vscode-copilot"


def test_adapter_writes_skills_instructions_and_coordinator(portable_project, tmp_path):
    root = adapter(portable_project, tmp_path)
    assert (root / "skills" / "muro" / "SKILL.md").is_file()
    inst = (root / "instructions" / "muro.instructions.md").read_text(encoding="utf-8")
    assert inst.startswith('---\napplyTo: "**"\n---\n\n')
    assert (root / "policy.md").read_text(encoding="utf-8") in inst
    mcp = json.loads((root / "mcp.json").read_text(encoding="utf-8"))
    assert mcp["servers"]["muro-coordinator"] == {
        "type": "stdio",
        "command": "python",
        "args": ["<path of this folder>/skills/muro/muro.py", "coordinator-server"],
        "env": {},
    }


def test_vscode_copilot_mcp_uses_servers_top_level_key(tmp_path):
    doc = vscode_copilot_mcp({"mcp_servers": [SERVER]}, "muro")
    assert doc is not None
    assert set(doc) == {"servers"}
    assert doc["servers"]["stub"]["type"] == "stdio"
    assert doc["servers"]["stub"]["command"] == "python"
    assert vscode_copilot_mcp({}, "muro") is None and vscode_copilot_mcp(None, "muro") is None

    write_vscode_copilot_adapter(tmp_path, PLUGIN, TEXT, doc)
    written = json.loads((tmp_path / "mcp.json").read_text(encoding="utf-8"))
    assert written == doc


def test_install_note_mentions_vscode_copilot_paths():
    note = install_note({"mcp_servers": [SERVER]}, "vscode-copilot", "muro", TEXT)
    assert "mcp.json" in note
    assert "instructions/<slug>.instructions.md" in note
