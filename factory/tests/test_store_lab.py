"""Offline gate on an invented project and its real packaged coordinator."""
import json
import shutil
from types import SimpleNamespace

import pytest

from mukade import project, release, store_lab as lab
from mukade.coordinator_server import PAYLOAD
from mukade.jsonrpc import capture_command
from mukade.project_work import _packaged_inputs
from mukade.routing import step_capability, step_output_keys
from mukade.runtime import Coordinator, runtime_main
from routing_helpers import copy_fixture, decision
from test_project_file import SLUG, cache, make_package, upstream  # noqa: F401


@pytest.fixture(scope="module")
def built(tmp_path_factory, upstream, cache):
    work = tmp_path_factory.mktemp("lab")
    package = make_package(work / "package", *upstream)
    delivery = lab._json(package / "delivery.json")
    delivery["commands"] = [dict(name="tester-check", description="Check one fixture.", task="Check the fixture.",
                                 capabilities=["x"], reason="The user invokes a check directly.")]
    (package / "delivery.json").write_text(json.dumps(delivery), encoding="utf-8")
    case = dict(id="route", task="Check a fixture", stack_tokens=[],
                expect=dict(status="selected", capabilities=["x"],
                            selections=[dict(capability="x", intent="testing.verify")]),
                alternatives=[dict(status="no_match", capabilities=[]),
                              dict(status="needs_clarification", capabilities=[])])
    trigger = dict(id="activate", task=case["task"], expect=dict(action="invoke", skills=[SLUG]))
    for filename, item in (("eval-cases.json", case), ("trigger-eval-cases.json", trigger)):
        (package / filename).write_text(json.dumps({"cases": [item]}), encoding="utf-8")
    mp = project.pack(package, work / "store.mp", sources_cache=cache)
    root = project.unpack(mp, work / "root")
    inputs = _packaged_inputs(root, lab._json(root / "sources.json"))
    release.build_release(root / "sources.json", root, root / "release", packaged_inputs=inputs)
    return root


def check(tmp_path, root, *, build=None, code=0):
    path = tmp_path / "report.json"
    args = [str(root), "--store", str(tmp_path), "--report", str(path)]
    if build:
        args += ["--build", str(build)]
    assert lab.main(args) == code, path.read_text(encoding="utf-8")
    return lab._json(path)


def test_real_launchers_and_mcp_without_a_tests_folder(built, tmp_path, monkeypatch):
    summary = tmp_path / "summary"
    monkeypatch.setenv("GITHUB_STEP_SUMMARY", str(summary))
    monkeypatch.setenv("STORE_PROJECT_SHA256", "a" * 64)
    report = check(tmp_path, built, build=built / "release")
    assert report["status"] == "passed" and report["rebuild_compared"]
    assert report["project_sha256"] == "a" * 64
    assert report["launchers"] == [*lab.HOSTS, "hermes-mcp"]
    assert report["trigger_cases_validated"] == 1 and report["intents_replayed"] == report["commands"] == 1
    assert report["refusals"] == 2 and report["replays"] == 6 and report["graph_only"] == []
    assert report["outcomes"]["route"] in {"direct", "single-map"}
    assert report["outcomes"]["route/alternative-1"] == "no_match"
    assert report["outcomes"]["route/alternative-2"] == "needs_clarification"
    assert "6 offline replays" in summary.read_text(encoding="utf-8")
    assert "Check a fixture" not in json.dumps(report)


def test_carried_release_with_old_server_and_description_still_replays(built, tmp_path):
    root = tmp_path / "carried"
    shutil.copytree(built, root)
    hosts = root / "release" / SLUG / "adapters"
    config = hosts / "codex/mcp.json"
    doc = lab._json(config)
    doc["mcpServers"][SLUG + "-coordinator"] = doc["mcpServers"].pop(SLUG)
    config.write_text(json.dumps(doc), encoding="utf-8")
    material = lab.evals.trigger_material(root)
    main = next(item for item in material.skills if item["name"] == SLUG)
    old = main["description"].replace("Use Tester also when", "Tester AI-routed coordinator: use it also when")
    assert old != main["description"]
    for host in lab.HOSTS:
        skill = hosts / host / "skills" / SLUG / "SKILL.md"
        text = skill.read_text(encoding="utf-8").replace(lab.adapters._yaml_scalar(main["description"]),
                                                        lab.adapters._yaml_scalar(old))
        skill.write_text(text, encoding="utf-8")
    assert check(tmp_path, root)["status"] == "passed"


def test_old_launcher_and_generated_policy_are_replayed_without_weakening_publication(built, tmp_path):
    root = tmp_path / "previous"
    shutil.copytree(built, root)
    dist = root / "release" / SLUG
    for path in dist.rglob("mukade.py"):
        path.unlink()  # Only the old launcher name existed.
    hosts = dist / "adapters"
    config = hosts / "codex/mcp.json"
    config.write_text(config.read_text(encoding="utf-8").replace("/mukade.py", "/muro.py"), encoding="utf-8")
    for host in lab.HOSTS:
        for path in (hosts / host / "policy.md", hosts / host / "rules/AGENTS.md"):
            if path.exists():
                policy = path.read_text(encoding="utf-8").replace("# Mukade system:", "# Muro system:", 1)
                path.write_text(policy.replace("built with Mukade.", "built with Muro.", 1),
                                encoding="utf-8", newline="\n")
    command = hosts / "claude-code/skills/tester-check/SKILL.md"
    command.write_text(command.read_text(encoding="utf-8").replace("/mukade.py", "/muro.py"), encoding="utf-8")
    assert check(tmp_path, root)["status"] == "passed"
    assert "before publishing" in check(tmp_path, root, build=built / "release", code=1)["error"]
    (hosts / "codex/policy.md").write_text("unexpected", encoding="utf-8")
    assert "Wrong system prompt" in check(tmp_path, root, code=1)["error"]


@pytest.mark.parametrize("target, stage", [
    ("trigger-eval-cases.json", "case validation"),
    ("eval-cases.json", "case validation"),
    (f"release/{SLUG}/adapters/claude-code/skills/{SLUG}/scripts/extra.py", "adapter/claude-code"),
    (f"release/{SLUG}/adapters/claude-code/skills/{SLUG}/mukade.py", "adapter/claude-code"),
    (f"release/{SLUG}/adapters/codex/skills/tester-check/agents/openai.yaml", "adapter/codex"),
    (f"release/{SLUG}/scripts/extra.py", "release"),
    (f"release/{SLUG}/mukade/custom_audit.py", "release"),
])
def test_regressions_stop_the_gate_and_keep_a_report(built, tmp_path, target, stage):
    root = tmp_path / "broken"
    shutil.copytree(built, root)
    path = root / target
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("{}", encoding="utf-8")
    report = check(tmp_path, root, build=built / "release", code=1)
    assert report["status"] == "failed" and report["stage"] == stage and report["error"]


def test_an_unambiguous_legacy_case_runs_but_no_judgment_is_invented(built):
    material, cases = lab.evals._package(built)
    case = cases[0]
    del case["expect"]["selections"]
    assert next(lab._decisions(built, material, cases))[2]["selections"][0]["intent"] == "testing.verify"
    material.by_id["x"].intents.append({"id": "testing.another"})
    assert next(lab._decisions(built, material, cases))[2] is None


def test_conditional_prerequisite_is_never_guessed():
    case = dict(id="choose", expect=dict(capabilities=["x"], status="selected"))
    cap = SimpleNamespace(intents=[{"id": "testing.verify"}], needs=[{"capability": "y"}])
    material = SimpleNamespace(by_id={"x": cap})
    assert list(lab._decisions(None, material, [case])) == [("choose", case, None)]


def test_fixtures_are_data_local_to_the_store(tmp_path):
    store = tmp_path / "store"
    path = store / ".github" / "store-lab.json"
    path.parent.mkdir(parents=True)
    outside = tmp_path / "outside"
    outside.write_bytes(b"fixture")
    for config in ({"files": ["../outside"]}, {"files": [str(outside)]}, {"command": "external"},
                   {"files": ["missing"]}, {"files": ["sample", "sample"]}):
        (store / "sample").write_bytes(b"fixture")
        path.write_text(json.dumps(config), encoding="utf-8")
        with pytest.raises(ValueError):
            lab._fixtures(store)
    path.write_text(json.dumps({"files": ["sample"], "outputs": {"x": "sample"}}), encoding="utf-8")
    assert lab._fixtures(store) == ([store / "sample"], {"x": "sample"}, [])


def test_a_serialized_artifact_may_resolve_only_to_the_same_existing_file(tmp_path):
    expected = {"file": "one.txt"}
    actual = json.dumps({"file": str(tmp_path / "one.txt")})
    assert not lab._recorded(tmp_path, expected, actual)
    (tmp_path / "one.txt").write_text("one", encoding="utf-8")
    assert lab._recorded(tmp_path, expected, actual)
    (tmp_path / "other.txt").write_text("two", encoding="utf-8")
    assert not lab._recorded(tmp_path, expected, json.dumps({"file": str(tmp_path / "other.txt")}))


def test_guide_replays_when_the_optional_suites_are_absent(built, tmp_path):
    root = tmp_path / "guide only"
    shutil.copytree(built, root, ignore=shutil.ignore_patterns("*eval-cases.json"))
    report = check(tmp_path, root)
    assert not report["rebuild_compared"]
    assert report["trigger_cases_validated"] == report["eval_cases"] == 0
    assert report["outcomes"] == {"guide/1": "no_match"} and report["replays"] == 2


def test_store_cases_extend_the_project_without_overwriting_its_cases(built, tmp_path):
    path = tmp_path / ".github" / "store-lab.json"
    path.parent.mkdir()
    extra = lab._json(built / "eval-cases.json")
    path.write_text(json.dumps(extra), encoding="utf-8")
    assert "unique" in check(tmp_path, built, code=1)["error"]
    case = extra["cases"][0]
    case["id"] = "additional"
    del case["alternatives"]
    path.write_text(json.dumps(extra), encoding="utf-8")
    report = check(tmp_path, built)
    assert report["outcomes"]["additional"] == report["outcomes"]["route"]
    assert report["eval_cases"] == report["store_cases"] == 1
    assert report["replays"] == 8 and report["uncovered_intents"] == []
    del case["expect"]["selections"]
    path.write_text(json.dumps(extra), encoding="utf-8")
    assert "explicit selections" in check(tmp_path, built, code=1)["error"]


def test_a_runtime_change_in_one_host_is_detected_before_replay(built, tmp_path):
    root = tmp_path / "different"
    shutil.copytree(built, root)
    launcher = root / "release" / SLUG / "adapters" / "codex" / "skills" / SLUG / "mukade.py"
    launcher.write_bytes(launcher.read_bytes() + b"\n")
    result = check(tmp_path, root, code=1)
    assert result["stage"] == "adapter/codex" and "runtime differs at mukade.py" in result["error"]


def _in_process(package):
    """The walk's `call`, through the runtime's own command entry in this process instead of a served launcher."""
    def call(consumer, action, *, payload=None, stack=(), confirm=False, direct=False, **text):
        argv = [action, "--package", str(package), "--project", str(consumer), "--compact",
                *(f"--stack={token}" for token in stack), *(f"--{key.replace('_', '-')}={value}" for key, value in text.items()),
                *(["--confirm"] if confirm else []), *(["--direct"] if direct else [])]
        if payload is not None:
            argv.append(f"--{PAYLOAD[action]}={json.dumps(payload)}")
        code, out = capture_command(lambda: runtime_main(argv))
        assert code == 0, out
        return json.loads(out)
    return call


def test_the_walk_holds_a_restricted_handoff_to_its_declared_readers(tmp_path):
    # story-brief restricts its outputs; pacing-spec reads two of them and scroll-build-gsap none.
    package = copy_fixture(tmp_path / "package")
    path = package / "capabilities" / "story-brief.md"
    unrestricted = path.read_text(encoding="utf-8")
    path.write_text(unrestricted.replace("id: story-brief", "id: story-brief\nrestricted_handoff: true"), encoding="utf-8")
    names = ["story-brief", "pacing-spec", "scroll-build-gsap"]
    task = {"task": "Plan a story and build its scroll movement", "stack": ["stack:gsap"]}

    def walk(consumer, material):
        consumer.mkdir()
        route = decision(Coordinator(package, consumer), task["task"], names, set(task["stack"]))
        return lab._walk(_in_process(package), consumer, task, route, names, material, {})

    material = SimpleNamespace(by_id=Coordinator(package, tmp_path).capabilities)
    assert material.by_id["story-brief"].restricted_handoff
    assert walk(tmp_path / "restricted", material) == "chain"
    # A runtime that dropped the restriction hands audience and voice to pacing-spec: the walk must stop there.
    path.write_text(unrestricted, encoding="utf-8")
    with pytest.raises(ValueError, match="Restricted output reached an undeclared reader"):
        walk(tmp_path / "leaking", material)


def _inputs_before_self_read(self, cap, state=None):
    """`Coordinator._inputs_for` as 0.0.12 shipped it: no capability received its own outputs."""
    saved = self._direct_outputs()
    inputs = {key: saved[key] for key in cap.reads if key in saved}
    if state is not None:
        for ref in state["plan"]:
            producer = self.capabilities[step_capability(ref)]
            for key, stored in zip(producer.outputs, step_output_keys(ref, producer.outputs)):
                if stored in state["outputs"] and (not producer.restricted_handoff or key in cap.reads):
                    inputs[stored] = state["outputs"][stored]
    return inputs


@pytest.mark.parametrize("carried", ["current", "0.0.12"])
def test_the_walk_accepts_either_runtime_for_a_repeated_restricted_producer(tmp_path, monkeypatch, carried):
    # The lab code is the pinned factory's, the runtime that answers is the carried release's: a store whose
    # release came from 0.0.12 must not fail because its runtime withholds an instance's own earlier results.
    if carried == "0.0.12":
        monkeypatch.setattr(Coordinator, "_inputs_for", _inputs_before_self_read)
    package = copy_fixture(tmp_path / "package")
    path = package / "capabilities" / "story-brief.md"
    path.write_text(path.read_text(encoding="utf-8").replace("id: story-brief", "id: story-brief\nrestricted_handoff: true"),
                    encoding="utf-8")
    names = ["story-brief#1", "story-brief#2", "pacing-spec"]
    task = {"task": "Write two briefs, then pace the second"}
    consumer = tmp_path / "consumer"
    consumer.mkdir()
    route = decision(Coordinator(package, consumer), task["task"], ["story-brief", "story-brief", "pacing-spec"])
    for index, selection in enumerate(route["selections"][:2], 1):
        selection["step_id"] = f"story-brief#{index}"
    material = SimpleNamespace(by_id=Coordinator(package, tmp_path).capabilities)
    assert lab._walk(_in_process(package), consumer, task, route, names, material, {}) == "chain"


@pytest.mark.parametrize("status", ["pass", "not-tested"])
def test_handoff_probe_tracks_the_declared_key_across_later_steps(tmp_path, status):
    package = copy_fixture(tmp_path / "package")
    consumer = tmp_path / "consumer"
    consumer.mkdir()
    names = ["story-brief", "pacing-spec", "scroll-build-gsap"]
    task = {"task": "Plan a story and build its scroll movement", "stack": ["stack:gsap"]}
    runtime = Coordinator(package, consumer)
    route = decision(runtime, task["task"], names, set(task["stack"]))
    material = SimpleNamespace(by_id=runtime.capabilities)
    link = lab._handoff(names, route, material, {})
    assert link and link[2] not in material.by_id["pacing-spec"].outputs
    assert lab._walk(_in_process(package), consumer, task, route, names, material, {},
                     probe=(*link, status)) == "chain"
