"""An adapter is something a host can install with its own command (owner, 2026-11-12).

"Se installo [il plugin] in una harness" has to mean one documented command per host,
after which what `delivery.json` declares is active. The Claude Code and Codex adapters
were plugin folders with no marketplace manifest, so neither host could install them
permanently; `INSTALL.md` named no command. These tests cover the generated manifests
and the install steps. They prove file shape only: the real installs are recorded in
docs/verification/2026-11-12-policy-active-by-default-live.md.
"""
import json

from mukade import build_release

HOSTS = ("claude-code", "codex", "pi", "opencode", "hermes", "antigravity", "vscode-copilot")
TEXT = "Demo facts: this package verifies the requested test artifact."


def with_policy(project):
    (project / "delivery.json").write_text(json.dumps({
        "decisions": [
            {"source": "demo", "content": "The whole skill.", "form": "capability", "targets": ["x"],
             "reason": "One task-specific procedure."},
            {"source": "demo", "content": "A fact for every session.", "form": "always-on", "targets": [],
             "reason": "Fixture."},
        ],
        "always_on": TEXT,
    }), encoding="utf-8")


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def test_claude_code_adapter_is_its_own_marketplace(portable_project, tmp_path):
    release = build_release(portable_project / "sources.json", portable_project, tmp_path / "out")
    root = release / "adapters" / "claude-code"
    market = read(root / ".claude-plugin" / "marketplace.json")
    plugin = read(root / ".claude-plugin" / "plugin.json")
    assert market["name"] == plugin["name"] == "mukade"
    assert market["owner"]["name"]
    assert market["metadata"]["description"]
    # The plugin is the folder that holds the manifest: one folder, one install.
    assert market["plugins"] == [{"name": "mukade", "source": "./", "description": plugin["description"],
                                  "version": plugin["version"]}]


def test_codex_adapter_is_its_own_marketplace(portable_project, tmp_path):
    release = build_release(portable_project / "sources.json", portable_project, tmp_path / "out")
    root = release / "adapters" / "codex"
    market = read(root / ".agents" / "plugins" / "marketplace.json")
    assert market["name"] == read(root / ".codex-plugin" / "plugin.json")["name"] == "mukade"
    assert market["interface"]["displayName"] == "Mukade"
    assert market["plugins"] == [{"name": "mukade", "source": {"source": "local", "path": "./"},
                                  "policy": {"installation": "AVAILABLE", "authentication": "ON_INSTALL"},
                                  "category": "Productivity"}]


def test_hosts_without_a_marketplace_format_get_none(portable_project, tmp_path):
    release = build_release(portable_project / "sources.json", portable_project, tmp_path / "out")
    for host in ("pi", "opencode", "hermes"):
        assert not list((release / "adapters" / host).rglob("marketplace.json"))


def test_install_notes_name_the_host_command_and_what_is_active_after_it(portable_project, tmp_path):
    with_policy(portable_project)
    release = build_release(portable_project / "sources.json", portable_project, tmp_path / "out")
    notes = {host: (release / "adapters" / host / "INSTALL.md").read_text(encoding="utf-8") for host in HOSTS}
    for host in ("claude-code", "codex", "pi", "opencode", "antigravity", "vscode-copilot"):
        assert "## Install" in notes[host], host
    assert "~/.copilot/skills/" in notes["vscode-copilot"]
    assert "agy plugin install <path of this folder>" in notes["antigravity"]
    assert "no further step" in notes["antigravity"]
    # The permission advice is the form that was run, and only where the package has a server to allow.
    assert "mcp(*)" not in notes["antigravity"]
    assert "claude plugin marketplace add" in notes["claude-code"]
    assert "claude plugin install mukade@mukade" in notes["claude-code"]
    assert "claude --plugin-dir" in notes["claude-code"]
    assert "codex plugin marketplace add" in notes["codex"]
    assert "codex plugin add mukade@mukade" in notes["codex"]
    assert "pi install" in notes["pi"]
    assert "`plugins`" in notes["opencode"] and "opencode.json" in notes["opencode"] and "file:///" in notes["opencode"]
    # Three hosts need nothing after the install. Codex reviews a plugin's hooks first, and no package can skip that.
    for host in ("claude-code", "pi", "opencode"):
        assert "no further step" in notes[host], host
    assert "/hooks" in notes["codex"] and "trust" in notes["codex"]
    assert "not active on Codex until" in notes["codex"]
    assert "no further step" not in notes["codex"]


def test_antigravity_note_names_its_policy_channel(portable_project, tmp_path):
    with_policy(portable_project)
    note = (build_release(portable_project / "sources.json", portable_project, tmp_path / "short")
            / "adapters" / "antigravity" / "INSTALL.md").read_text(encoding="utf-8")
    assert "rules/AGENTS.md" in note and "SessionStart" not in note
    # Four always-on sources allow 24,000 characters; with the Mukade system section the policy passes 24,000 bytes.
    document = json.loads((portable_project / "delivery.json").read_text(encoding="utf-8"))
    document["decisions"] += [{"source": name, "content": "Session facts.", "form": "always-on", "targets": [],
                               "reason": "Fixture."} for name in ("b", "c", "d")]
    document["always_on"] = ("A fact for every session, said at length. " * 600)[:23995]
    assert len(document["always_on"] + "\n\nMukade system") > 24000
    from mukade.delivery import install_note
    long = install_note(document, "antigravity", "mukade", document["always_on"] + "\n\nMukade system")
    assert "`SessionStart` hook" in long and "does not go to `rules/AGENTS.md`" in long
    wired = install_note({"hooks": [{"host": "antigravity", "capability": "x", "event": "Stop", "matcher": "",
                                     "run": ["python", "x.py"]}]}, "antigravity", "mukade")
    assert "`hooks.json`" in wired and "hooks/hooks.json" not in wired


def test_codex_asks_for_the_review_of_the_mukade_system_hooks_even_with_nothing_declared(portable_project, tmp_path):
    # ADR-0037: the Mukade system section reaches Codex through SessionStart and SubagentStart, and Codex runs a
    # plugin's hooks only after its user trusts them in /hooks, so every release with a skill asks for that review.
    release = build_release(portable_project / "sources.json", portable_project, tmp_path / "out")
    note = (release / "adapters" / "codex" / "INSTALL.md").read_text(encoding="utf-8")
    assert "codex plugin add mukade@mukade" in note
    assert "/hooks" in note and (release / "adapters" / "codex" / "hooks" / "hooks.json").is_file()
