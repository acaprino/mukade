"""Exercise the same coordinator through a real stdio client and across generated adapters."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from zipfile import ZipFile

import pytest

from mukade import build_release
from mukade.adapters import HOSTS
from mukade.routing import STRUCTURED_HANDOFF, LEGACY_HANDOFF
from mukade.state_location import import_legacy_state, state_directory
from routing_helpers import response
from test_audit_host import packaged


def rpc(launcher, method, params):
    requests = [{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}},
                {"jsonrpc": "2.0", "id": 2, "method": method, "params": params}]
    done = subprocess.run([sys.executable, str(launcher), "coordinator-server"],
                          input="".join(json.dumps(item, ensure_ascii=False) + "\n" for item in requests),
                          capture_output=True, text=True, encoding="utf-8", timeout=30, check=True)
    hello, answer = [json.loads(line)["result"] for line in done.stdout.splitlines()]
    assert "tools" in hello["capabilities"]
    plugin = json.loads(launcher.with_name("sources.json").read_text(encoding="utf-8"))["plugin"]
    assert hello["serverInfo"]["name"] == plugin["slug"]
    assert hello["serverInfo"]["title"] == plugin["name"]
    return answer


def call(launcher, project, action, **kwargs):
    answer = rpc(launcher, "tools/call", {"name": "coordinate", "arguments": {
        "project": str(project), "action": action, **kwargs}})
    assert not answer["isError"], answer
    return json.loads(answer["content"][0]["text"])


def test_mcp_cli_and_legacy_resume(tmp_path):
    package = packaged(tmp_path)
    launcher = package / "mukade.py"
    project = tmp_path / "consumer"
    project.mkdir()
    task = "Préparer un récit et définir son rythme"
    catalog = call(launcher, project, "plan", task=task)
    assert catalog["context"]["task"] == task
    assert catalog["catalog"] == call(launcher, project, "plan", task=task, brief=True)["catalog"]
    assert list(project.iterdir()) == [] and not Path(catalog["state_dir"]).exists()
    decision = response(call(launcher, project, "plan", task=task, focus=["story-brief", "pacing-spec"]),
                        ["story-brief", "pacing-spec"])
    step = call(launcher, project, "plan", task=task, payload=decision, confirm=True)
    resumed = json.loads(subprocess.check_output([sys.executable, str(launcher), "resume", "--project", str(project)]))
    assert resumed["map_id"] == step["map_id"]
    assert list(project.iterdir()) == []
    state = Path(step["state_dir"])
    legacy = project / ".pressroom"
    state.rename(legacy)
    work = legacy / "work" / "node_modules"
    work.mkdir(parents=True)
    (work / "dependency.js").write_text("temporary build files", encoding="utf-8")
    (legacy / "archive").mkdir()
    prompt = package / "prompts" / "classify.md"
    updated = prompt.read_text(encoding="utf-8")
    assert STRUCTURED_HANDOFF in updated
    assert "replace the saved map on confirmation." in updated
    legacy_prompt = updated.replace(STRUCTURED_HANDOFF, LEGACY_HANDOFF).replace(
        "replace the saved map on confirmation.", "archive the previous map on confirmation."
    )
    prompt.write_text(legacy_prompt, encoding="utf-8")
    lock = legacy / ".write-lock"
    lock.write_text(json.dumps({"token": "old-writer"}), encoding="utf-8")
    inspection = call(launcher, project, "plan", task="Inspect an existing result")
    assert inspection["active_map"] and not state.exists()
    rejected = rpc(launcher, "tools/call", {"name": "coordinate", "arguments": {
        "project": str(project), "action": "unlock", "token": "wrong-token"}})
    assert rejected["isError"] and "token mismatch" in rejected["content"][0]["text"].lower()
    assert lock.is_file() and not state.exists()
    assert call(launcher, project, "unlock", token="old-writer")["unlocked"]
    assert not lock.exists()
    assert call(launcher, project, "resume")["map_id"] == step["map_id"]
    assert {path.name for path in state.iterdir()} == {"state.json", "map.md"}
    assert (legacy / "state.json").exists() and (work / "dependency.js").exists()


def test_previous_profile_import_preserves_only_workflow_metadata(tmp_path, monkeypatch):
    profile = tmp_path / "old-profile"
    temp = tmp_path / "temp"
    temp.mkdir()
    monkeypatch.delenv("MUKADE_STATE_HOME")
    monkeypatch.setenv("LOCALAPPDATA", str(profile))
    monkeypatch.setenv("XDG_STATE_HOME", str(profile))
    monkeypatch.setattr(tempfile, "tempdir", str(temp))
    project = tmp_path / "consumer"
    project.mkdir()
    state = state_directory(project, "pressroom")
    scope = f"workflow-state-{os.getuid()}" if hasattr(os, "getuid") else "workflow-state"
    assert state.is_relative_to(temp / scope)
    assert not state.exists()

    previous = profile / "muro" / "projects" / state.parent.name / "pressroom"
    (previous / "archive").mkdir(parents=True)
    (previous / "context-outputs.json").write_text('{"angle":"draft"}', encoding="utf-8")
    (previous / "archive" / "previous-plan.json").write_text("{}", encoding="utf-8")

    import_legacy_state(project, "pressroom", state)
    assert {path.name for path in state.iterdir()} == {"context-outputs.json"}
    assert json.loads((state / "context-outputs.json").read_text(encoding="utf-8")) == {"angle": "draft"}
    assert (previous / "archive" / "previous-plan.json").exists()
    assert list(project.iterdir()) == []


def test_replacement_checkout_cannot_resume_previous_map(tmp_path, monkeypatch):
    monkeypatch.delenv("MUKADE_STATE_HOME")
    launcher = packaged(tmp_path) / "mukade.py"
    project = tmp_path / "consumer"

    def clone(name):
        origin = tmp_path / name
        subprocess.run(["git", "init", "--bare", "--quiet", str(origin)], check=True)
        subprocess.run(["git", "clone", "--quiet", str(origin), str(project)], check=True)

    clone("first")
    task = "Draft a story and decide its pacing"
    focus = ["story-brief", "pacing-spec"]
    catalog = call(launcher, project, "plan", task=task, focus=focus)
    step = call(launcher, project, "plan", task=task, payload=response(catalog, focus), confirm=True)
    assert Path(step["state_dir"]).is_relative_to(project.resolve() / ".git" / "workflow-state")
    assert call(launcher, project, "resume")["map_id"] == step["map_id"]

    project.rename(tmp_path / "original-checkout")
    clone("second")
    assert call(launcher, project, "plan", task=task)["state_dir"] != step["state_dir"]
    answer = rpc(launcher, "tools/call", {"name": "coordinate", "arguments": {
        "project": str(project), "action": "resume"}})
    assert answer["isError"] and "No active map" in answer["content"][0]["text"]
    assert [p.name for p in project.iterdir()] == [".git"]


def test_old_package_runtime_refused_before_publishing(portable_project, tmp_path):
    (portable_project / "mukade" / "runtime.py").write_text("def runtime_main(argv): return 1\n", encoding="utf-8")
    output = tmp_path / "out"
    with pytest.raises(ValueError, match="Update the package runtime"):
        build_release(portable_project / "sources.json", portable_project, output)
    assert not (output / "mukade").exists()


def test_project_name_slug_and_command_stay_distinct(portable_project, tmp_path):
    source = portable_project / "sources.json"
    manifest = json.loads(source.read_text(encoding="utf-8"))
    manifest["plugin"].update(name="Studio È", slug="studio-e", command="verify", description="Verify a file.")
    source.write_text(json.dumps(manifest), encoding="utf-8")
    adapters = build_release(source, portable_project, tmp_path / "out") / "adapters"

    def read(path):
        return json.loads((adapters / path).read_text(encoding="utf-8"))

    for path in ("claude-code/.claude-plugin/plugin.json", "codex/plugin.json", "codex/.codex-plugin/plugin.json",
                 "antigravity/plugin.json", "hermes/plugin.yaml"):
        doc = read(path)
        assert doc["name"] == "studio-e" and doc["description"] == "Verify a file."
    assert read("codex/.codex-plugin/plugin.json")["interface"]["displayName"] == "Studio È"
    assert read("claude-code/.claude-plugin/plugin.json")["displayName"] == "Studio È"
    assert set(read("codex/mcp.json")["mcpServers"]) == {"studio-e"}
    assert [s["name"] for s in read("deepseek/package.json")["mukade"]["servers"]] == ["studio-e"]
    for host in HOSTS:
        skill = adapters / host / "skills/verify/SKILL.md"
        body = skill.read_text(encoding="utf-8")
        assert "name: verify\n" in body and "# Studio È\n" in body
        assert "tool of the `studio-e` server" in body
        assert "studio-e-coordinator" not in body
    launcher = adapters / "codex/skills/verify/mukade.py"
    assert "Studio È" in rpc(launcher, "tools/list", {})["tools"][0]["description"]


@pytest.mark.parametrize("description", ["  ", ["not text"]])
def test_manifests_fall_back_to_the_project_name(portable_project, tmp_path, description):
    source = portable_project / "sources.json"
    manifest = json.loads(source.read_text(encoding="utf-8"))
    manifest["plugin"].update(name="Studio È", description=description)
    source.write_text(json.dumps(manifest), encoding="utf-8")
    adapters = build_release(source, portable_project, tmp_path / "out") / "adapters"
    for path in ("claude-code/.claude-plugin/plugin.json", "codex/plugin.json", "antigravity/plugin.json",
                 "hermes/plugin.yaml"):
        assert json.loads((adapters / path).read_text(encoding="utf-8"))["description"] == "Studio È"


def test_seven_adapter_transports(portable_project, tmp_path):
    package = tmp_path / "default-runtime-project"
    shutil.copytree(portable_project, package, ignore=shutil.ignore_patterns("mukade"))
    (package / "capabilities" / "report.md").write_text(
        '---\nid: report\nrole: reporting\nwhen: "—"\nafter: ["x"]\noutputs: ["report"]\nchecks: ["ok"]\n'
        'intents: [{"id": "report.present", "description": "Report the verified result.", "excludes": []}]\n'
        'reads: ["x"]\ntools: []\nhooks: []\nconflicts: []\n---\n\n## Sources\nSource: demo\n',
        encoding="utf-8",
    )
    with (package / "ROUTER.md").open("a", encoding="utf-8") as router:
        router.write("| report | reporting | — | x | report | report.present |\n")
    (package / "delivery.json").write_text(json.dumps({
        "decisions": [{"source": "demo", "content": "Verify artifacts", "form": "capability",
                       "targets": ["x", "report"], "reason": "The input verifies an artifact and reports the result."}],
        "package_server": None,
    }), encoding="utf-8")
    release = build_release(package / "sources.json", package, tmp_path / "out")
    project = tmp_path / "consumer"
    project.mkdir()
    registrations = {"claude-code": ".mcp.json", "codex": "mcp.json", "opencode": "index.js",
                     "pi": "extensions/mcp.js", "hermes-mcp": "mcp.json", "antigravity": "mcp_config.json",
                     "vscode-copilot": "mcp.json"}
    launchers = []
    for host, filename in registrations.items():
        adapter = release / "adapters" / host
        registration = (adapter / filename).read_text(encoding="utf-8")
        assert '"mukade"' in registration and "mukade-coordinator" not in registration
        launcher = adapter / ("mukade.py" if host == "hermes-mcp" else "skills/mukade/mukade.py")
        launchers.append(launcher)
        assert rpc(launcher, "tools/list", {})["tools"][0]["name"] == "coordinate"
        assert call(launcher, project, "plan", task="Verify the artifact", brief=True)["mode"] == "classification-required"
    assert list(project.iterdir()) == []

    task = "Verify the artifact"
    bundle = launchers[0].with_name("mukade-runtime.zip")
    with ZipFile(bundle) as archive:
        assert "mukade/runtime.py" in archive.namelist()
        assert not {"mukade/cli.py", "mukade/release.py", "mukade/project.py"}.intersection(archive.namelist())
        assert all(entry.create_system == 3 for entry in archive.infolist())
    assert len({launcher.with_name(bundle.name).read_bytes() for launcher in launchers}) == 1
    assert not (release / bundle.name).exists() and not (release / "mukade").exists()
    assert call(release / "mukade.py", project, "plan", task=task)["mode"] == "classification-required"
    assert not (release / "adapters" / "hermes-mcp" / "GUIDE.html").exists()
    for launcher in launchers:
        rules = Path(call(launcher, project, "plan", task=task)["classification_rules"])
        assert rules.is_absolute() and rules == launcher.parent / "prompts" / "classify.md"
        assert rules.is_file()

    catalog = call(launchers[0], project, "plan", task=task)
    assert catalog["active_map"] is False
    direct = call(launchers[1], project, "plan", task=task, payload=response(catalog, ["x"]))
    assert direct["mode"] == "direct"
    stored = call(launchers[2], project, "record", capability="x", direct=True, payload={"x": "verified"})
    assert stored["recorded_outputs"]["x"] == "verified"
    # A native skill sees the saved inputs its capability reads, and its own earlier outputs to revise them.
    inputs = call(launchers[1], project, "inputs", capability="x")
    assert inputs["mode"] == "inputs" and inputs["recorded_outputs"] == {"x": "verified"}
    assert call(launchers[1], project, "inputs", capability="report")["recorded_outputs"] == {"x": "verified"}
    for launcher in launchers[3:]:
        assert call(launcher, project, "plan", task=task, payload=response(catalog, ["x"]))["recorded_outputs"] == {
            "x": "verified"}
    assert list(project.iterdir()) == []

    # A workspace install (e.g. VS Code Copilot) also runs without creating Python cache files.
    skill_dir = project / ".github" / "skills" / "mukade"
    skill_dir.parent.mkdir(parents=True)
    launchers[-1].parent.rename(skill_dir)
    before = set(project.rglob("*"))
    assert call(skill_dir / "mukade.py", project, "plan", task=task)["mode"] == "classification-required"
    assert set(project.rglob("*")) == before

    # Start work with an explicit prerequisite and resume it through another adapter.
    task = "Verify the artifact and report the result"
    catalog = call(launchers[0], project, "plan", task=task)
    step = call(launchers[0], project, "plan", task=task, payload=response(catalog, ["x", "report"]), confirm=True)
    assert step["mode"] == "step" and step["remaining_steps"] == ["report"]
    resumed = call(launchers[1], project, "resume")
    assert resumed["map_id"] == step["map_id"] and resumed["step_id"] == step["step_id"]
    assert call(launchers[1], project, "plan", task=task)["active_map"] is True
    assert call(launchers[1], project, "inputs", capability="x")["mode"] == "active-map"
    conflict = rpc(launchers[1], "tools/call", {"name": "coordinate", "arguments": {
        "action": "record", "project": str(project), "capability": "x", "direct": True, "payload": {"x": "late"}}})
    assert conflict["isError"] and "active map" in conflict["content"][0]["text"]
    assert call(launchers[1], project, "resume")["map_id"] == step["map_id"]
    # A user can ask to resume later even when their single capability is normally immediate.
    separate = tmp_path / "later"
    separate.mkdir()
    request = call(launchers[0], separate, "plan", task="Verify later")
    saved = call(launchers[0], separate, "plan", task="Verify later", new=True,
                 confirm=True, payload=response(request, ["x"]))
    assert saved["mode"] == "step" and call(launchers[1], separate, "resume")["map_id"] == saved["map_id"]
