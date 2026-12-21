"""The Antigravity CLI adapter (`agy`), shaped after a live run of agy 1.5.19.

docs/verification/2026-11-28-antigravity-cli-live-probe.md records what the host did with each part:
a root `plugin.json`, `skills/`, `rules/AGENTS.md` (cut by the host past 24,000 bytes), a root `hooks.json`
whose `SessionStart` text reaches the model whole, and a root `mcp_config.json` with `${PLUGIN_ROOT}` expanded.
These tests prove file shape; the live runs are in that record.
"""
import json
import shutil
import subprocess
import sys

import pytest

from mukade import build_release
from mukade.antigravity_adapter import RULES_LIMIT, write_antigravity_adapter
from mukade.delivery import antigravity_hooks, antigravity_mcp, validate_delivery

TEXT = "Demo facts: this package verifies the requested test artifact."
SERVER = {"name": "stub", "source": "demo", "run": ["python", "<package_root>/scripts/demo/server.py"],
          "env": {"DATA": "<package_root>/scripts/demo/data"}}
PLUGIN = {"slug": "mukade", "name": "Mukade", "command": "mukade", "version": "0.1.0"}


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def with_policy(project, text=TEXT):
    (project / "delivery.json").write_text(json.dumps({
        "decisions": [
            {"source": "demo", "content": "The whole skill.", "form": "capability", "targets": ["x"],
             "reason": "One task-specific procedure."},
            {"source": "demo", "content": "A fact for every session.", "form": "always-on", "targets": [],
             "reason": "Fixture."},
        ],
        "always_on": text,
    }), encoding="utf-8")


def adapter(project, tmp_path):
    return build_release(project / "sources.json", project, tmp_path / "out") / "adapters" / "antigravity"


def test_manifest_has_only_known_fields(portable_project, tmp_path):
    manifest = read(adapter(portable_project, tmp_path) / "plugin.json")
    assert set(manifest) == {"name", "displayName", "version", "description", "author"}
    assert manifest["name"] == "mukade" and manifest["version"] == "0.1.0"


def test_minimal_adapter_has_only_manifest_and_skills(portable_project, tmp_path):
    root = adapter(portable_project, tmp_path)
    assert (root / "skills" / "mukade" / "SKILL.md").is_file()
    assert not (root / "hooks.json").exists()
    assert set(read(root / "mcp_config.json")["mcpServers"]) == {"mukade"}
    # Every release with a skill carries the Mukade system section (ADR-0037), here as the plugin's rule.
    assert (root / "rules" / "AGENTS.md").read_bytes() == (root / "policy.md").read_bytes()


def test_short_policy_goes_to_rules(portable_project, tmp_path):
    with_policy(portable_project)
    root = adapter(portable_project, tmp_path)
    rule = (root / "rules" / "AGENTS.md").read_text(encoding="utf-8")
    assert rule == (root / "policy.md").read_text(encoding="utf-8")
    assert TEXT in rule
    assert not (root / "hooks.json").exists()


def test_policy_channel_counts_bytes(tmp_path):
    assert RULES_LIMIT == 24000
    at_limit, over = tmp_path / "at", tmp_path / "over"
    for root, policy in ((at_limit, "é" * 12000), (over, "é" * 12001)):
        root.mkdir()
        (root / "policy.md").write_text(policy, encoding="utf-8")
        write_antigravity_adapter(root, PLUGIN, policy, None, None)
    assert (at_limit / "rules" / "AGENTS.md").read_text(encoding="utf-8") == "é" * 12000
    assert not (at_limit / "hooks.json").exists()
    assert not (over / "rules").exists()
    assert read(over / "hooks.json") == {
        "mukade": {"SessionStart": [{"type": "command", "command": "python hooks/policy.py", "timeout": 30}]}}
    assert (over / "hooks" / "policy.py").is_file()


def test_policy_hook_prints_the_whole_policy(tmp_path):
    policy = "".join(f"Line {n}: a rule for every session, with àccents.\n" for n in range(700))
    assert len(policy.encode("utf-8")) > RULES_LIMIT
    (tmp_path / "policy.md").write_text(policy, encoding="utf-8", newline="")
    write_antigravity_adapter(tmp_path, PLUGIN, policy, None, None)
    result = subprocess.run([sys.executable, "hooks/policy.py"], cwd=tmp_path, capture_output=True, input=b"{}")
    assert result.returncode == 0, result.stderr
    assert json.loads(result.stdout.decode("utf-8"))["injectSteps"][0]["systemMessage"]["systemMessage"] == policy


def test_servers_use_plugin_root():
    servers = antigravity_mcp({"mcp_servers": [SERVER]}, "mukade")
    assert servers == {"mcpServers": {"stub": {
        "command": "python", "args": ["${PLUGIN_ROOT}/skills/mukade/scripts/demo/server.py"],
        "env": {"DATA": "${PLUGIN_ROOT}/skills/mukade/scripts/demo/data"}}}}
    assert antigravity_mcp({}, "mukade") is None and antigravity_mcp(None, "mukade") is None


def test_servers_are_written_at_the_root(tmp_path):
    mcp = antigravity_mcp({"mcp_servers": [SERVER]}, "mukade")
    write_antigravity_adapter(tmp_path, PLUGIN, "", mcp, None)
    assert read(tmp_path / "mcp_config.json") == mcp
    assert not (tmp_path / "rules").exists()


class Cap:
    def __init__(self, identifier, hooks=()):
        self.id = identifier
        self.hooks = list(hooks)


ACTIVE = {"event": "Stop", "action": "Print a marker.", "tools": ["shell"], "policy": "active"}


def hooked(*wirings):
    base = {"host": "antigravity", "capability": "x", "event": "Stop", "matcher": "",
            "run": ["python", "<package_root>/scripts/demo/mark.py"]}
    return {"decisions": [{"source": "demo", "content": "The hook.", "form": "hook", "targets": ["x"],
                           "reason": "Because."}],
            "hooks": [{**base, **wiring} for wiring in wirings]}


def wiring_errors(*wirings):
    return validate_delivery(hooked(*wirings), [Cap("x", [ACTIVE])], {"demo"})


def test_antigravity_wiring_events_are_checked():
    assert wiring_errors({}) == []
    assert wiring_errors({"event": "PreToolUse", "matcher": "run_command"}) == []
    assert any("matcher" in error and "Stop" in error for error in wiring_errors({"matcher": "x"}))
    errors = wiring_errors({"event": "UserPromptSubmit"})
    assert any("UserPromptSubmit" in error and "PreInvocation" in error for error in errors), errors


def test_antigravity_hooks_shape():
    document = hooked({}, {"event": "PreToolUse", "matcher": "run_command"}, {"host": "codex", "event": "Stop"})
    events = antigravity_hooks(document, "mukade")
    assert set(events) == {"Stop", "PreToolUse"}
    [stop] = events["Stop"]
    assert stop["type"] == "command" and stop["command"].startswith('python -c "')
    assert "PLUGIN_ROOT" not in stop["command"]   # the root travels encoded, expanded inside the trampoline
    [group] = events["PreToolUse"]
    assert group["matcher"] == "run_command" and len(group["hooks"]) == 1
    assert antigravity_hooks({"hooks": []}, "mukade") is None and antigravity_hooks(None, "mukade") is None


def test_an_empty_matcher_matches_every_tool():
    [group] = antigravity_hooks(hooked({"event": "PostToolUse"}), "mukade")["PostToolUse"]
    assert group["matcher"] == "*"


def test_policy_hook_and_declared_hooks_share_hooks_json(tmp_path):
    policy = "x" * (RULES_LIMIT + 1)
    (tmp_path / "policy.md").write_text(policy, encoding="utf-8")
    write_antigravity_adapter(tmp_path, PLUGIN, policy, None,
                              antigravity_hooks(hooked({"event": "SessionStart"}), "mukade"))
    [first, second] = read(tmp_path / "hooks.json")["mukade"]["SessionStart"]
    assert first["command"] == "python hooks/policy.py"
    assert second["command"].startswith('python -c "')


def test_the_delivery_prompt_tells_the_ai_how_to_wire_antigravity():
    # Review of 2026-11-28: the prompt still said only Claude Code and Codex take wirings, so none was ever authored.
    from pathlib import Path
    text = " ".join((Path(__file__).resolve().parent.parent / "prompts" / "delivery.md").read_text(encoding="utf-8").split())
    assert "Claude Code, Codex and Antigravity accept source command wirings" in text
    for event in ("SessionStart", "PreToolUse", "PostToolUse", "PreInvocation", "PostInvocation", "Stop"):
        assert event in text


def test_a_package_with_servers_names_the_permission_form_that_was_run():
    from mukade.delivery import install_note
    note = install_note({"mcp_servers": [SERVER]}, "antigravity", "mukade")
    assert """--settings '{"permissions":{"allow":["mcp(*)"]}}'""" in note
    assert "mcp(*)" not in install_note({}, "antigravity", "mukade", "A short policy.")


def test_the_rules_note_states_the_rules_budget_and_claims_no_more_than_was_run():
    from mukade.delivery import install_note
    note = install_note({}, "antigravity", "mukade", "A short policy.")
    assert "20,000-token" in note and "path" in note
    assert "so a longer policy never goes there" not in note


@pytest.mark.skipif(shutil.which("agy") is None, reason="agy not installed")
def test_agy_validator_accepts_the_folder(portable_project, tmp_path):
    root = adapter(portable_project, tmp_path)
    result = subprocess.run(["agy", "plugin", "validate", str(root), "--json"], capture_output=True, text=True,
                            encoding="utf-8")
    assert result.returncode == 0, result.stdout + result.stderr
    assert json.loads(result.stdout)["components"]["skills"] >= 1
