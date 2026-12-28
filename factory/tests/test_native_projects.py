"""The offline, per-source path from .mp to native harness adapters."""
import json
import os
import shlex
import shutil
import subprocess
from zipfile import ZipFile

import pytest

from mukade import adapters, native_projects, project


def archive(tmp_path, *, mapping=None, routes=None, command="studio"):
    mp = tmp_path / "studio.mp"
    source = {"id": "store", "repo_url": "https://example.test/store", "commit": "a" * 40}
    with ZipFile(mp, "w") as z:
        z.writestr("mimetype", project.MIMETYPE)
        z.writestr("sources.json", json.dumps({
            "plugin": {"slug": "studio", "name": "Studio", "command": command, "version": "1.2.3"},
            "sources": [source]}))
        z.writestr("inputs/store/plugins/art/skills/draw/SKILL.md",
                   "---\nname: draw\ndescription: >-\n  Draw a\n  landscape.\n---\nUse examples/sky.txt")
        z.writestr("inputs/store/plugins/art/skills/draw/examples/sky.txt", "blue")
        z.writestr("inputs/store/plugins/art/commands/export.md", "Export one file.")
        z.writestr("inputs/store/hooks/hooks.json", '{"SessionStart": []}')
        z.writestr("inputs/store/LICENSE", "licence")
        if mapping is not None:
            z.writestr("native-sources.json", json.dumps(mapping))
        if routes is not None:
            z.writestr("native-workflows.json", json.dumps(routes))
    return mp


def test_discovery_generates_semantic_intents_and_manual_commands(tmp_path):
    mp = archive(tmp_path)
    out = tmp_path / "generated"
    result = native_projects.export(mp, out, project.digest(mp))
    assert result["plugins"][0]["hosts"] == list(adapters.HOSTS)
    assert result["plugins"][0]["manual"] == ["export"]
    intent, = result["routes"]["intents"]
    assert intent["goal"] == "Draw a landscape."
    assert intent["steps"] == ["store/skills/draw"]
    for host in adapters.HOSTS:
        root = out / "store" / "adapters" / host
        assert (root / "skills/draw/examples/sky.txt").read_text() == "blue"
        assert not (root / "hooks").exists()
        assert (root / "LICENSE").read_text() == "licence"
        command = root / "skills/export/SKILL.md"
        if host in ("opencode", "hermes"):
            assert not command.exists()
        else:
            assert "disable-model-invocation: true" in command.read_text()
            assert (root / "manual/export/export.md").read_bytes() == b"Export one file."
    assert "allow_implicit_invocation: false" in (
        out / "store/adapters/codex/skills/export/agents/openai.yaml").read_text()
    assert json.loads((out / "store/adapters/deepseek/package.json").read_text())["mukade"]["commands"] == ["export"]
    with pytest.raises(ValueError, match="new folder"):
        native_projects.export(mp, out)


def mapping():
    return {"store": {"repository": "https://example.test/store", "commit": "a" * 40,
                      "skills": {"draw": "plugins/art/skills/draw/SKILL.md"}}}


@pytest.mark.parametrize("embedded", [True, False])
def test_reviewed_workflow_in_package_or_pinned_sidecars(tmp_path, embedded):
    config = mapping()
    routes = {"intents": [{"id": "sketch", "command": "sketch", "goal": "Disegnare un lago",
                           "exclude": "Una foto", "steps": ["store/skills/draw"]}]}
    if embedded:
        mp = archive(tmp_path, mapping=config, routes=routes)
    else:
        mp = archive(tmp_path)
        (tmp_path / "native-sources.json").write_text(json.dumps(config))
        (tmp_path / "native-workflows.json").write_text(json.dumps(routes))
    out = tmp_path / "out"
    result = native_projects.export(mp, out)
    assert result["routes"] == routes
    skill = (out / "store/adapters/opencode/skills/draw/SKILL.md").read_text(encoding="utf-8")
    assert "Disegnare un lago" not in skill and "Una foto" not in skill
    assert "Use examples/sky.txt" in skill
    coordinator = (out / "_coordinator/adapters/opencode/skills/studio/SKILL.md").read_text(encoding="utf-8")
    assert "Disegnare un lago" in coordinator and "Una foto" in coordinator
    assert "store/skills/draw" in coordinator and "Use examples/sky.txt" not in coordinator
    assert not (out / "store/adapters/codex/skills/export").exists()


def tree(folder):
    return {p.relative_to(folder).as_posix(): p.read_bytes() for p in folder.rglob("*") if p.is_file()}


def test_project_and_sync_keep_original_trees_byte_for_byte(tmp_path):
    mp = archive(tmp_path, mapping=mapping())
    with ZipFile(mp, "a") as z:
        z.writestr("inputs/store/plugins/art/.claude-plugin/plugin.json", b'{ "name": "art" }\r\n')
        z.writestr("inputs/store/plugins/art/skills/draw/agents/openai.yaml", b"# comment\r\ninterface: {}\n")
        z.writestr("inputs/store/plugins/art/skills/draw/examples/palette.bin", bytes(range(256)))
        z.writestr("inputs/store/plugins/art/skills/draw/examples/nested/SKILL.md", b"\xef\xbb\xbf# Sample\r\n")
    before = mp.read_bytes()
    with ZipFile(mp) as z:
        source = {p.removeprefix("inputs/store/"): z.read(p) for p in z.namelist() if p.startswith("inputs/store/")}
    prefix = "plugins/art/skills/draw/"
    skill = {p.removeprefix(prefix): data for p, data in source.items() if p.startswith(prefix)}
    out = tmp_path / "out"
    native_projects.export(mp, out)
    assert mp.read_bytes() == before
    assert tree(out / "store/original") == source
    for host in adapters.HOSTS:
        root = out / "store/adapters" / host
        assert tree(root / "skills/draw") == skill
        assert not (root / "hooks").exists()
    assert json.loads((out / "store/adapters/opencode/skills.json").read_text())[0]["description"] == "Draw a landscape."


@pytest.mark.skipif(not shutil.which("node"), reason="Node runs the generated DeepSeek adapter")
def test_adapters_can_register_unedited_files_with_or_without_frontmatter(tmp_path):
    root = tmp_path / "example"
    payloads = {
        "draw": b"\xef\xbb\xbf---\r\nname: draw\r\ndescription: >-\r\n  Draw a\r\n  landscape.\r\n---\r\nBody\r\nEnd\n",
        "plain": b"# Instructions\r\nTake notes.\n",
    }
    for name, data in payloads.items():
        folder = root / "skills" / name
        folder.mkdir(parents=True)
        (folder / "SKILL.md").write_bytes(data)
    out = tmp_path / "out"
    native_projects.export_plugin(root, out, "1.0.0")
    adapters_dir = out / "example/adapters"
    script = """import {apply} from './deepseek.mjs';
const skills = [];
await apply({skills: {register: entry => skills.push(entry)}});
console.log(JSON.stringify(skills));
"""
    run = subprocess.run(["node", "--input-type=module", "-e", script], cwd=adapters_dir / "deepseek",
                         check=True, capture_output=True, text=True)
    for entries in [json.loads(run.stdout), json.loads((adapters_dir / "opencode/skills.json").read_text())]:
        registered = {s["name"]: (s["description"], s["content"]) for s in entries}
        assert registered["draw"] == ("Draw a landscape.", "Body\r\nEnd\n")
        assert registered["plain"] == ("plain", "# Instructions\r\nTake notes.\n")
    for host in adapters.HOSTS:
        for name, data in payloads.items():
            assert (adapters_dir / host / "skills" / name / "SKILL.md").read_bytes() == data


def test_coordinator_uses_project_identity_and_only_factory_activation(tmp_path):
    mp = archive(tmp_path, command="create")
    out = tmp_path / "out with spaces"
    result = native_projects.export(mp, out, reserved=["store"])
    assert result["plugins"][-1]["skills"] == ["create"]
    adapters_dir = out / "_coordinator/adapters"
    for host in adapters.HOSTS:
        root = adapters_dir / host
        assert list((root / "skills").iterdir()) == [root / "skills/create"]
        skill = (root / "skills/create/SKILL.md").read_text(encoding="utf-8")
        assert "name: create" in skill and "Draw a landscape." in skill
        source = "store-studio" if host in ("hermes", "antigravity", "deepseek") else "store"
        assert f"{source}/skills/draw" in skill
        policy = (root / "policy.md").read_text(encoding="utf-8")
        assert "Draw a landscape." in policy and "Export one file" not in policy
        assert "Use examples" not in policy and "create" in policy
    codex = adapters_dir / "codex"
    manifest = json.loads((codex / "plugin.json").read_text())
    assert manifest["name"] == "studio"
    assert manifest["extensions"]["com.openai"]["hooks"] == "./hooks/hooks.json"
    events = json.loads((codex / "hooks/hooks.json").read_text())["hooks"]
    assert set(events) == {"SessionStart", "SubagentStart"}
    for event, groups in events.items():
        hook, = groups[0]["hooks"]
        run = subprocess.run(shlex.split(hook["command"]), env={**os.environ, "PLUGIN_ROOT": str(codex)},
                             check=True, capture_output=True, text=True)
        assert json.loads(run.stdout)["hookSpecificOutput"] == {
            "hookEventName": event, "additionalContext": (codex / "policy.md").read_text(encoding="utf-8")}
    assert json.loads((adapters_dir / "claude-code/hooks/hooks.json").read_text()) == {"modules": ["./policy.mjs"]}
    assert "prompt.compose" in (adapters_dir / "claude-code/hooks/policy.mjs").read_text()
    assert "before_agent_start" in (adapters_dir / "pi/extensions/policy.js").read_text()
    assert "appendPolicy" in (adapters_dir / "opencode/index.js").read_text()
    assert "register_system_prompt_section" in (adapters_dir / "hermes/__init__.py").read_text()
    assert (adapters_dir / "antigravity/rules/AGENTS.md").read_text() == policy
    assert "policy.md" in (adapters_dir / "deepseek/deepseek.mjs").read_text()
    assert policy in (adapters_dir / "vscode-copilot/instructions/studio.instructions.md").read_text()


def test_empty_profile_keeps_identity_and_drops_goals_and_hooks(tmp_path):
    result = native_projects.export(archive(tmp_path), tmp_path / "all")
    spec = tmp_path / "selection.json"
    spec.write_text(json.dumps({"plugin": result["coordinator"], "intents": []}))
    out = tmp_path / "filtered"
    native_projects.export_coordinator(spec, out, "codex")
    root = out / "codex"
    assert json.loads((root / "plugin.json").read_text())["name"] == "studio"
    assert not (root / "policy.md").exists()
    assert not (root / "hooks").exists()
    assert "landscape" not in (root / "skills/studio/SKILL.md").read_text()


def test_large_index_keeps_the_complete_catalog_outside_startup_context(tmp_path):
    intents = [{"id": f"draw-{n}", "goal": f"Draw {n} " + "x" * 800, "exclude": "Keep the original",
                "steps": ["store/skills/draw"]} for n in range(40)]
    mp = archive(tmp_path, mapping=mapping(), routes={"intents": intents})
    native_projects.export(mp, tmp_path / "out")
    root = tmp_path / "out/_coordinator/adapters/codex"
    assert (root / "policy.md").stat().st_size <= 24 * 1024
    content = (root / "skills/studio/SKILL.md").read_text(encoding="utf-8")
    assert intents[-1]["goal"] in content and intents[-1]["exclude"] in content


@pytest.mark.parametrize("fault", ["traversal", "old_pin", "manual_step", "changed_archive"])
def test_failed_export_publishes_nothing(tmp_path, fault):
    config = mapping()
    if fault == "traversal":
        config["store"]["skills"]["draw"] = "../outside/SKILL.md"
    if fault == "old_pin":
        config["store"]["commit"] = "b" * 40
    if fault == "manual_step":
        config["store"]["disable_model_invocation"] = ["draw"]
    routes = {"intents": [{"id": "art", "goal": "Sketch", "steps": ["store/skills/draw"]}]}
    mp = archive(tmp_path, mapping=config, routes=routes)
    out = tmp_path / "out"
    with pytest.raises(ValueError):
        native_projects.export(mp, out, "b" * 64 if fault == "changed_archive" else None)
    assert not out.exists()


def test_standalone_skill_honors_manual_codex_policy_across_hosts(tmp_path):
    root = tmp_path / "example"
    (root / "agents").mkdir(parents=True)
    (root / "SKILL.md").write_bytes(b"\xef\xbb\xbf---\r\nname: sketch\r\ndescription: Make a sketch\n---\r\nBody")
    (root / "agents/openai.yaml").write_bytes(b"# preserve me\r\npolicy:\r\n  allow_implicit_invocation: false\r\n")
    before = tree(root)
    (root / ".git").mkdir()
    (root / ".git/config").write_bytes(b"private remote")
    out = tmp_path / "out"
    result = native_projects.export_plugin(root, out, "1.2.3")
    assert result["routes"] == {"intents": []}
    assert "hermes" not in result["plugins"][0]["hosts"]
    assert tree(root) == {**before, ".git/config": b"private remote"}
    assert tree(out / "example/original") == before
    assert tree(out / "example/adapters/codex/skills/sketch") == before
    assert tree(out / "example/adapters/claude-code/manual/sketch") == before
    assert "disable-model-invocation: true" in (out / "example/adapters/claude-code/skills/sketch/SKILL.md").read_text()


def test_adapter_looks_only_at_top_level_portable_skills(tmp_path):
    root = tmp_path / "source"
    for folder in ["skills/paint", "examples/other/skills/film"]:
        (root / folder).mkdir(parents=True)
        (root / folder / "SKILL.md").write_text("# A skill\n")
    out = tmp_path / "out"
    result = native_projects.export_plugin(root, out, "1.2.3")
    assert result["plugins"][0]["skills"] == ["paint"]
    assert result["routes"]["intents"][0]["steps"] == ["source/skills/paint"]


def test_same_store_in_two_collections_disambiguates_only_single_name_hosts(tmp_path):
    mp = archive(tmp_path)
    out = tmp_path / "out"
    result = native_projects.export(mp, out, reserved=["store"])
    assert result["plugins"][0]["id"] == "store"
    adapters_dir = out / "store/adapters"
    for path in ["antigravity/plugin.json", "deepseek/package.json", "hermes/plugin.yaml"]:
        assert json.loads((adapters_dir / path).read_text())["name"] == "store-studio"
    for path in ["codex/plugin.json", "claude-code/.claude-plugin/plugin.json", "pi/package.json"]:
        assert json.loads((adapters_dir / path).read_text())["name"] == "store"


def test_hook_only_entry_is_listed_without_an_automatic_installation(tmp_path):
    config = mapping()
    config["store"].pop("skills")
    config["store"]["hooks"] = {"hooks/hooks.json": ["SessionStart"]}
    result = native_projects.export(archive(tmp_path, mapping=config), tmp_path / "out")
    assert result["plugins"][0]["hosts"] == []
    assert result["routes"]["intents"] == []
    assert "executable hooks" in result["warnings"][0]


def test_shared_folder_ignores_empty_or_foreign_sidecars_and_honors_scoped_sidecar(tmp_path):
    mp = archive(tmp_path)
    (tmp_path / "native-sources.json").write_text("{}")
    from_empty = native_projects.export(mp, tmp_path / "out-empty")
    assert from_empty["plugins"][0]["skills"] == ["draw", "export"]

    (tmp_path / "native-sources.json").write_text(json.dumps({
        "foreign": {"repository": "https://example.test/foreign", "commit": "b" * 40, "skills": {}}
    }))
    from_foreign = native_projects.export(mp, tmp_path / "out-foreign")
    assert from_foreign["plugins"][0]["skills"] == ["draw", "export"]

    (tmp_path / "studio.native-sources.json").write_text(json.dumps(mapping()))
    from_scoped = native_projects.export(mp, tmp_path / "out-scoped")
    assert from_scoped["plugins"][0]["skills"] == ["draw"]

    yaml_skill = tmp_path / "yaml_skill.md"
    yaml_skill.write_text('---\nname: draw\ndescription: "Path C:\\tools\\draw"\n---\nBody\n', encoding="utf-8")
    fields, _ = native_projects._metadata(yaml_skill)
    assert fields["description"] == "Path C:\\tools\\draw"
