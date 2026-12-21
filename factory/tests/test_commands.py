"""Commands the user types: a delivery form the harmonizing AI declares (owner, 2026-12-05, ADR-0044).

"oggi mukade non sa generare comandi, ma dovrebbe". The AI decides which commands a package offers, starting
from the commands its sources ship; Python checks shape and names and writes each host's native form of a
command the user types and the model is not offered. Running one hands its request to the package's own
skill, focused on its capabilities: the same coordinator classifies and runs the work. The host evidence is
in docs/verification/2026-12-05-host-command-forms.md.
"""
import copy
import json
import shutil
import subprocess

import pytest

from mukade import build_release
from mukade.cli import main
from mukade.commands import name_errors as command_name_errors
from mukade.delivery import validate_delivery
from mukade.guide import guide_data
from mukade.routing import catalog_digest
from mukade.runtime import Coordinator
from routing_helpers import copy_fixture

PLUGIN = {"slug": "mukade", "name": "Mukade", "command": "mukade", "version": "0.1.0"}
TASK = "Check the current draft against the house rules and report what breaks them."


class Cap:
    def __init__(self, identifier):
        self.id = identifier
        self.hooks = []


def command(**over):
    base = {"name": "mukade-check", "description": "Check a draft against the house rules.", "task": TASK,
            "capabilities": ["x"], "reason": "The source shipped /check and its users type it daily.",
            "argument_hint": "[file or section]"}
    base.update(over)
    return base


def doc(*commands, decisions=None):
    document = {"decisions": decisions or [
        {"source": "demo", "content": "The whole skill.", "form": "capability", "targets": ["x"],
         "reason": "One task-specific procedure."}]}
    if commands:
        document["commands"] = list(commands)
    return document


def errors_for(document, capabilities=("x",)):
    return validate_delivery(document, [Cap(c) for c in capabilities], {"demo"})


def test_a_declared_command_with_every_field_is_valid():
    assert errors_for(doc(command())) == []
    without_hint = command()
    del without_hint["argument_hint"]
    assert errors_for(doc(without_hint)) == []


@pytest.mark.parametrize("broken, message", [
    ({"task": ""}, "task"),
    ({"reason": " "}, "reason"),
    ({"description": "Two\nlines."}, "description"),
    ({"description": "x" * 1025}, "1024"),
    ({"capabilities": []}, "capabilities"),
    ({"capabilities": ["ghost"]}, "unknown capability ghost"),
    ({"capabilities": ["x", "x"]}, "duplicate capability"),
    ({"argument_hint": "a\nb"}, "argument_hint"),
    ({"argument_hint": "x" * 81}, "argument_hint"),
    ({"when": "keyword"}, "exactly"),
    ({"name": ["mukade-check"]}, "name must be nonempty text"),
    ({"capabilities": [{"a": 1}]}, "capabilities must be a nonempty list"),
    ({"description": "One two."}, "description must be one nonempty line"),
    ({"argument_hint": "a\rb"}, "argument_hint"),
    ({"task": "Flag every invoice above $5 and pay $1."}, "a host rewrites"),
    ({"description": "Check $ARGUMENTS now."}, "a host rewrites"),
    ({"task": "Check ${draft}."}, "a host rewrites"),
    ({"task": "Run !`ls` first."}, "a host rewrites"),
    ({"task": "Read the following block.\n```!\nplaceholder\n```"}, "a host rewrites"),
    ({"task": "Check @draft.md."}, "a host rewrites"),
    ({"description": "A line with a terminator.\n"}, "description must be one nonempty line"),
], ids=["empty-task", "empty-reason", "two-line-description", "long-description", "no-capability",
        "unknown-capability", "duplicate-capability", "two-line-hint", "long-hint", "extra-key", "list-name",
        "dict-capability", "line-separator", "carriage-return-hint", "dollar-digit", "arguments", "dollar-brace",
         "shell-line", "shell-fence", "file-reference", "trailing-newline"])
def test_command_shapes_are_checked(broken, message):
    errors = errors_for(doc(command(**broken)))
    assert any(message in error for error in errors), errors


def test_commands_must_be_a_nonempty_array_of_unique_names():
    assert any("commands" in e for e in errors_for({**doc(), "commands": []}))
    assert any("commands" in e for e in errors_for({**doc(), "commands": {"mukade-check": {}}}))
    assert any("duplicate command" in e for e in errors_for(doc(command(), command())))


def test_a_command_decision_names_the_capabilities_a_declared_command_starts():
    covered = doc(command(), decisions=[
        {"source": "demo", "content": "skills/**", "form": "capability", "targets": ["x", "y"], "reason": "R."},
        {"source": "demo", "content": "commands/check.md (/check)", "form": "command", "targets": ["x"], "reason": "R."}])
    assert errors_for(covered, ("x", "y")) == []
    uncovered = copy.deepcopy(covered)
    uncovered["decisions"][1]["targets"] = ["y"]
    assert any("no one declared command starts all of them" in e for e in errors_for(uncovered, ("x", "y")))
    empty = copy.deepcopy(covered)
    empty["decisions"][1]["targets"] = []
    assert any("form command needs at least one target" in e for e in errors_for(empty, ("x", "y")))
    alone = doc(decisions=covered["decisions"])
    assert any("no one declared command starts all of them" in e for e in errors_for(alone, ("x", "y")))


def test_one_command_starts_all_the_targets_of_a_command_decision():
    # Two commands that start x and y between them do not carry one source command whose work is x and y.
    split = doc(command(name="mukade-x", capabilities=["x"]), command(name="mukade-y", capabilities=["y"]), decisions=[
        {"source": "demo", "content": "skills/**", "form": "capability", "targets": ["x", "y"], "reason": "R."},
        {"source": "demo", "content": "commands/check.md (/check)", "form": "command", "targets": ["x", "y"],
         "reason": "R."}])
    errors = errors_for(split, ("x", "y"))
    assert any("command decision of demo targets x, y" in e for e in errors), errors
    whole = copy.deepcopy(split)
    whole["commands"][0]["capabilities"] = ["x", "y"]
    assert errors_for(whole, ("x", "y")) == []


def test_command_decision_names_the_shortcut_that_carries_it():
    decisions = [
        {"source": "demo", "content": "commands/check.md", "form": "command", "targets": ["x"],
         "reason": "R.", "command": "mukade-check"},
    ]
    document = doc(command(capabilities=["y"]), command(name="mukade-other"), decisions=decisions)
    assert any("mukade-check does not start all" in error for error in errors_for(document, ("x", "y")))
    document["commands"][0]["capabilities"] = ["x"]
    assert errors_for(document, ("x", "y")) == []
    del decisions[0]["command"]
    assert any("multiple declared commands" in error for error in errors_for(document, ("x", "y")))


@pytest.mark.parametrize("name, entries, message", [
    ("Mukade-Check", None, "kebab-case"),
    ("check", None, "start with 'mukade-'"),
    ("mukade-stories", {"entries": [{"name": "mukade-stories", "description": "Use when x.", "capabilities": ["x"]}]},
     "entry"),
])
def test_command_names_cannot_collide_with_other_skills(name, entries, message):
    errors = command_name_errors(doc(command(name=name)), PLUGIN, entries)
    assert any(message in error for error in errors), errors
    assert command_name_errors(doc(command()), PLUGIN, entries) == []
    assert command_name_errors(doc(), PLUGIN, entries) == []
    assert command_name_errors(None, PLUGIN, entries) == []


def test_command_focus_uses_safe_catalog_ids():
    capability = "x @draft.md"
    errors = errors_for(doc(command(capabilities=[capability])), (capability,))
    assert any("must be a kebab-case id to use as focus" in error for error in errors)


@pytest.mark.parametrize("prefix, name", [("scoped", "scoped-models"), ("create", "create-skill")])
def test_command_name_cannot_shadow_a_native_command(prefix, name):
    plugin = {**PLUGIN, "command": prefix}
    assert command_name_errors(doc(command(name=name)), plugin, None) == [
        f"command name {name} is a reserved host command"]


def test_command_name_limit_includes_the_plugin_prefix():
    name = (PLUGIN["command"] + "-").ljust(64, "x")
    assert command_name_errors(doc(command(name=name)), PLUGIN, None) == []
    assert command_name_errors(doc(command(name=name + "x")), PLUGIN, None) == [
        f"command name {name}x exceeds 64 characters"]


def test_name_checks_leave_a_malformed_declaration_to_the_shape_checks():
    # `--validate` runs them beside `validate_delivery`, which reports these; they neither crash nor add noise.
    for document in ({"commands": "mukade-check"}, {"commands": [7, {"name": ["mukade-check"]}]}, ["a", "list"]):
        assert command_name_errors(document, PLUGIN, None) == []
    for entries in ({"entries": 5}, {"entries": [{"name": ["mukade-check"]}, 7]}, ["a", "list"]):
        assert command_name_errors(doc(command()), PLUGIN, entries) == []


def test_validate_reports_malformed_entries_beside_commands_without_a_traceback(tmp_path, capsys):
    package = copy_fixture(tmp_path / "package")
    (package / "entries.json").write_text(json.dumps({"entries": 5}), encoding="utf-8")
    assert main(["validate", "--manifest", str(package / "sources.json")]) == 1
    captured = capsys.readouterr()
    assert "Traceback" not in captured.out + captured.err and "entries" in captured.out + captured.err


def test_validate_refuses_a_command_name_without_the_plugin_prefix(tmp_path, capsys):
    package = copy_fixture(tmp_path / "package")
    path = package / "delivery.json"
    document = json.loads(path.read_text(encoding="utf-8"))
    document["commands"][0]["name"] = "check"
    path.write_text(json.dumps(document, indent=2), encoding="utf-8")
    assert main(["validate", "--manifest", str(package / "sources.json")]) == 1
    captured = capsys.readouterr()
    assert "command name check must start with 'pressroom-'" in captured.out + captured.err


@pytest.mark.parametrize("filename, value, message", [
    ("delivery.json", "{", "delivery.json is not valid JSON"),
    ("delivery.json", "null", "delivery.json must be an object"),
    ("entries.json", "null", "entries.json must be an object"),
    ("entries.json", "{", "entries.json is not valid JSON"),
    ("entries.json", r'{"entries":[{"name":"\ud800"}]}', "entries.json contains an invalid Unicode escape"),
    ("sources.json", '{"plugin": null}', "plugin must be an object"),
])
def test_validate_fails_cleanly_on_malformed_catalog_files(tmp_path, capsys, filename, value, message):
    package = copy_fixture(tmp_path / "package")
    (package / filename).write_text(value, encoding="utf-8")
    assert main(["--manifest", str(package / "sources.json"), "--validate"]) == 1
    assert message in capsys.readouterr().err


def test_validate_reports_a_decoder_nesting_failure(tmp_path, capsys, monkeypatch):
    package = copy_fixture(tmp_path / "package")
    nested = '{"entries":[[0]]}'
    (package / "entries.json").write_text(nested, encoding="utf-8")
    decode = json.loads

    def decode_with_nesting_failure(text, *args, **kwargs):
        if text == nested:
            raise RecursionError("decoder nesting limit")
        return decode(text, *args, **kwargs)

    monkeypatch.setattr(json, "loads", decode_with_nesting_failure)
    assert main(["--manifest", str(package / "sources.json"), "--validate"]) == 1
    assert "entries.json is nested too deeply" in capsys.readouterr().err


def test_guide_and_coordinator_validate_command_names_and_entries(tmp_path):
    package = copy_fixture(tmp_path / "package")
    manifest = json.loads((package / "sources.json").read_text(encoding="utf-8"))
    path = package / "delivery.json"
    document = json.loads(path.read_text(encoding="utf-8"))
    bad_name = copy.deepcopy(document)
    bad_name["commands"][0]["name"] = "check"
    for decision in bad_name["decisions"]:
        if decision["form"] == "command":
            decision["command"] = "check"
    path.write_text(json.dumps(bad_name), encoding="utf-8")
    with pytest.raises(ValueError, match="must start with 'pressroom-'"):
        guide_data(package, manifest["plugin"], manifest["sources"], packaged=False)
    with pytest.raises(ValueError, match="must start with 'pressroom-'"):
        Coordinator(package, tmp_path)
    path.write_text(json.dumps(document), encoding="utf-8")
    (package / "entries.json").write_text('{"entries": [7]}', encoding="utf-8")
    with pytest.raises(ValueError, match="Invalid discovery entries"):
        Coordinator(package, tmp_path)


def test_coordinator_needs_a_plugin_identity_for_declared_commands(tmp_path):
    package = copy_fixture(tmp_path / "package")
    path = package / "sources.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    del manifest["plugin"]
    path.write_text(json.dumps(manifest), encoding="utf-8")
    with pytest.raises(ValueError, match="plugin.command is required"):
        Coordinator(package, tmp_path)


def test_changing_a_command_changes_the_catalog_digest():
    first, second = doc(command()), doc(command(task="Another request."))
    assert catalog_digest([], {}, "rules", first) != catalog_digest([], {}, "rules", second)


def release_with(project, tmp_path, *commands, entries=None):
    (project / "delivery.json").write_text(json.dumps(doc(*commands)), encoding="utf-8")
    if entries:
        (project / "entries.json").write_text(json.dumps(entries), encoding="utf-8")
    return build_release(project / "sources.json", project, tmp_path / "out")


def front_and_body(path):
    _, front, body = path.read_text(encoding="utf-8").split("---", 2)
    return front, body


def test_claude_code_gets_a_skill_the_user_types_and_the_model_is_not_offered(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    skill = release / "adapters" / "claude-code" / "skills" / "mukade-check" / "SKILL.md"
    front, body = front_and_body(skill)
    assert 'name: "mukade-check"' in front.splitlines()
    assert 'description: "Check a draft against the house rules."' in front.splitlines()
    assert "disable-model-invocation: true" in front
    assert 'argument-hint: "[file or section]"' in front.splitlines()   # quoted: bare, YAML reads a list
    assert "user-invocable" not in front
    # The body hands over to the package's own skill, focused on the command's capabilities.
    assert TASK in body and "$ARGUMENTS" in body
    assert "`mukade:mukade` skill" in body and "--focus x" in body
    # The command turn pre-approves the launcher exactly as the umbrella skill it hands over to does.
    umbrella, _ = front_and_body(release / "adapters" / "claude-code" / "skills" / "mukade" / "SKILL.md")
    allowed = [line for line in umbrella.splitlines() if line.startswith("allowed-tools:")]
    assert len(allowed) == 1 and allowed[0] in front.splitlines()
    install = (release / "adapters" / "claude-code" / "INSTALL.md").read_text(encoding="utf-8")
    assert "/mukade:mukade-check" in install and "Run live on Claude Code" in install


def test_command_metadata_stays_quoted_text(portable_project, tmp_path):
    manifest_path = portable_project / "sources.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    manifest["plugin"]["command"] = "1e"
    manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
    release = release_with(portable_project, tmp_path,
                           command(name="1e-check", description="Check:\tDraft", argument_hint="true"),
                           command(name="1e-2", description="42", argument_hint="null"))
    root = release / "adapters" / "claude-code" / "skills"
    first, _ = front_and_body(root / "1e-check" / "SKILL.md")
    second, _ = front_and_body(root / "1e-2" / "SKILL.md")
    assert r'description: "Check:\tDraft"' in first.splitlines()
    assert 'argument-hint: "true"' in first.splitlines()
    assert 'name: "1e-2"' in second.splitlines()
    assert 'description: "42"' in second.splitlines()
    assert 'argument-hint: "null"' in second.splitlines()


def test_codex_gets_an_explicit_skill_without_a_placeholder(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    folder = release / "adapters" / "codex" / "skills" / "mukade-check"
    front, body = front_and_body(folder / "SKILL.md")
    assert 'name: "mukade-check"' in front.splitlines()
    assert TASK in body and "--focus x" in body
    assert "$ARGUMENTS" not in body          # Codex keeps the user's words as their own message
    policy = (folder / "agents" / "openai.yaml").read_text(encoding="utf-8")
    assert "allow_implicit_invocation: false" in policy
    install = (release / "adapters" / "codex" / "INSTALL.md").read_text(encoding="utf-8")
    assert "$mukade:mukade-check" in install and "`/skills`" in install and "not offered" in install
    assert "not run live" in install
    assert "allowed-tools" not in front and "disable-model-invocation" not in front


def test_vscode_copilot_gets_a_user_only_skill_without_a_placeholder(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    front, body = front_and_body(release / "adapters" / "vscode-copilot" / "skills" / "mukade-check" / "SKILL.md")
    assert "disable-model-invocation: true" in front and "argument-hint:" in front
    assert TASK in body and "$ARGUMENTS" not in body
    install = (release / "adapters" / "vscode-copilot" / "INSTALL.md").read_text(encoding="utf-8")
    assert "/mukade-check" in install and "not run live" in install


def test_pi_gets_a_prompt_template_its_manifest_lists(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    root = release / "adapters" / "pi"
    manifest = json.loads((root / "package.json").read_text(encoding="utf-8"))
    assert manifest["pi"]["prompts"] == ["./prompts"]
    front, body = front_and_body(root / "prompts" / "mukade-check.md")
    assert 'description: "Check a draft against the house rules."' in front.splitlines() and "argument-hint:" in front
    assert TASK in body and "$ARGUMENTS" in body and "--focus x" in body
    assert not (root / "skills" / "mukade-check").exists()
    install = (root / "INSTALL.md").read_text(encoding="utf-8")
    assert "/mukade-check" in install and "not run live" in install


def opencode_run(tmp_path, root, script):
    executable = shutil.which("node")
    if not executable:
        pytest.skip("Node is needed to execute the OpenCode package entrypoint")
    path = tmp_path / "opencode-boundary.mjs"
    path.write_text(script, encoding="utf-8")
    done = subprocess.run([executable, str(path), str(root)], cwd=tmp_path, capture_output=True, text=True,
                          encoding="utf-8")
    assert done.returncode == 0, done.stderr or done.stdout
    return json.loads(done.stdout)


OPENCODE_HOST = r'''
import { pathToFileURL } from 'node:url';
import path from 'node:path';
const root = process.argv[2];
const plugin = (await import(pathToFileURL(path.join(root, 'index.js')).href)).default;
const added = [], prompts = [], warnings = [];
const skills = [], hooks = [], servers = [];
console.warn = (...args) => warnings.push(args.join(' '));
const ctx = {
  session: {hook: async (kind) => hooks.push(kind), prompt: async (request) => { prompts.push(request); }},
  mcp: {transform: async (fn) => fn({set: (name) => servers.push(name)})},
  skill: {transform: async (fn) => fn({add: (skill) => skills.push(skill.id)})},
  WITH_COMMAND
};
await plugin.setup(ctx);
for (const [index, text] of ['chapter 3', '', '@chapter.md @writer @draft, literal $& and $$'].entries()) {
  const prompt = {text, agent: 'build'};
  if (index === 2) {
    const mention = (value) => ({start: text.indexOf(value), end: text.indexOf(value) + value.length, text: value});
    prompt.files = [{uri: 'file:///chapter.md', mention: mention('@chapter.md')}, {uri: 'file:///notes.md'}];
    prompt.agents = [{name: 'writer', mention: mention('@writer')}];
    prompt.skills = [{id: 'draft', mention: mention('@draft')}];
  }
  for (const entry of added) {
    await entry.execute({sessionID: 's' + index, prompt, delivery: 'queue'});
  }
}
console.log(JSON.stringify({names: added.map(e => e.name), descriptions: added.map(e => e.description),
  prompts, warnings, skills, hooks, servers}));
'''


def test_opencode_registers_the_command_and_substitutes_the_words_typed(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    result = opencode_run(tmp_path, release / "adapters" / "opencode", OPENCODE_HOST.replace(
        "WITH_COMMAND", "command: {transform: async (fn) => fn({add: (entry) => { added.push(entry); }})},"))
    assert result["names"] == ["mukade-check"]
    assert result["descriptions"] == ["Check a draft against the house rules."]
    first, empty, attached = result["prompts"]
    assert first["sessionID"] == "s0" and first["delivery"] == "queue" and first["agent"] == "build"
    assert TASK in first["text"] and "chapter 3" in first["text"] and "$ARGUMENTS" not in first["text"]
    assert TASK in empty["text"] and "$ARGUMENTS" not in empty["text"]
    assert "@chapter.md @writer @draft, literal $& and $$" in attached["text"]
    for kind, token in (("files", "@chapter.md"), ("agents", "@writer"), ("skills", "@draft")):
        mention = attached[kind][0]["mention"]
        assert attached["text"][mention["start"]:mention["end"]] == token == mention["text"]
    assert attached["files"][1] == {"uri": "file:///notes.md"}
    install = (release / "adapters" / "opencode" / "INSTALL.md").read_text(encoding="utf-8")
    assert "/mukade-check" in install and "not run live" in install


def test_opencode_without_the_command_api_still_starts(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    result = opencode_run(tmp_path, release / "adapters" / "opencode", OPENCODE_HOST.replace("WITH_COMMAND", ""))
    assert result["names"] == [] and result["prompts"] == []
    assert len(result["warnings"]) == 1 and "no command API" in result["warnings"][0]
    assert result["skills"] == ["mukade"] and "context" in result["hooks"]
    assert "mukade" in result["servers"]


def test_opencode_starts_when_its_command_api_refuses_the_commands(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    result = opencode_run(tmp_path, release / "adapters" / "opencode", OPENCODE_HOST.replace(
        "WITH_COMMAND", "command: {transform: async () => { throw new Error('refused by host'); }},"))
    assert result["names"] == [] and result["prompts"] == []
    assert len(result["warnings"]) == 1 and "refused by host" in result["warnings"][0]
    assert result["skills"] == ["mukade"] and "context" in result["hooks"]
    assert "mukade" in result["servers"]


def test_typed_forms_name_the_plugin_and_the_body_names_its_skill(portable_project, tmp_path):
    # A slug and a command that differ: a host types the plugin's slug, and the body invokes the command's skill.
    path = portable_project / "sources.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    manifest["plugin"].update(slug="deskkit", name="Deskkit @notes.md", command="desk")
    path.write_text(json.dumps(manifest), encoding="utf-8")
    task = "Check `draft.md` and report back to editor@example.test!"
    release = release_with(portable_project, tmp_path, command(name="desk-check", task=task))
    claude = release / "adapters" / "claude-code"
    front, body = front_and_body(claude / "skills" / "desk-check" / "SKILL.md")
    assert "`deskkit:desk` skill" in body
    assert "@notes.md" not in body and "@example.test" not in body
    request = next(line for line in body.splitlines() if line.startswith("Request (JSON string): "))
    assert json.loads(request.removeprefix("Request (JSON string): ")) == task
    assert "${CLAUDE_PLUGIN_ROOT}/skills/desk/mukade.py" in front
    assert "/deskkit:desk-check" in (claude / "INSTALL.md").read_text(encoding="utf-8")
    assert "$deskkit:desk-check" in (release / "adapters" / "codex" / "INSTALL.md").read_text(encoding="utf-8")


@pytest.mark.parametrize("host, reason", [("hermes", "runs Python"), ("antigravity", "argument handoff")])
def test_hosts_without_a_verified_form_carry_no_command_and_say_why(portable_project, tmp_path, host, reason):
    release = release_with(portable_project, tmp_path, command())
    root = release / "adapters" / host
    assert not (root / "skills" / "mukade-check").exists() and not (root / "prompts").exists()
    install = (root / "INSTALL.md").read_text(encoding="utf-8")
    assert "mukade-check" in install and reason in install


def test_a_package_without_commands_writes_no_command_surface(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path)
    adapters = release / "adapters"
    for host in ("claude-code", "codex", "pi", "opencode", "hermes", "antigravity", "vscode-copilot"):
        assert sorted(p.name for p in (adapters / host / "skills").iterdir()) == ["mukade"]
        assert "**Commands.**" not in (adapters / host / "INSTALL.md").read_text(encoding="utf-8")
    assert "prompts" not in json.loads((adapters / "pi" / "package.json").read_text(encoding="utf-8"))["pi"]
    assert not (adapters / "pi" / "prompts").exists()
    assert "command.transform" not in (adapters / "opencode" / "index.js").read_text(encoding="utf-8")


def test_the_build_refuses_a_command_named_like_an_entry(portable_project, tmp_path):
    entries = {"entries": [{"name": "mukade-check", "description": "Use when checking.", "capabilities": ["x"]}]}
    with pytest.raises(ValueError, match="Invalid commands"):
        release_with(portable_project, tmp_path, command(), entries=entries)
    assert not (tmp_path / "out" / "mukade").exists()


@pytest.mark.parametrize("relative", ["skills/mukade-check/SKILL.md", "prompts/mukade-check.md", "commands.json"])
def test_the_build_refuses_commands_found_in_supplied_host_roots(portable_project, tmp_path, relative):
    installed = tmp_path / "host"
    artifact = installed / "another-plugin" / relative
    artifact.parent.mkdir(parents=True)
    artifact.write_text('[{"name":"mukade-check"}]' if relative.endswith(".json") else "# Existing", encoding="utf-8")
    (portable_project / "delivery.json").write_text(json.dumps(doc(command())), encoding="utf-8")
    with pytest.raises(ValueError, match="command name mukade-check collides with installed"):
        build_release(portable_project / "sources.json", portable_project, tmp_path / "out", host_roots=[installed])


def test_the_release_guide_lists_the_commands(portable_project, tmp_path):
    release = release_with(portable_project, tmp_path, command())
    guide = (release / "GUIDE.html").read_text(encoding="utf-8")
    assert "Commands the user types" in guide
    assert "mukade-check [file or section]" in guide and TASK in guide
