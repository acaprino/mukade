"""Session evidence, paired intent boundaries and blind comparisons on an invented package."""
import hashlib
import json
import shutil
from types import SimpleNamespace

import pytest

from mukade import antigravity_adapter, cli, context_eval as ctx, factory, project, store_lab
from test_fleet_surface import _make_fleet_package
from test_project_file import cache, upstream  # noqa: F401
from test_store_lab import built  # noqa: F401


def write(path, data):
    path.write_text(json.dumps(data), encoding="utf-8")


@pytest.fixture
def suite(tmp_path, built):
    root = tmp_path / "source"
    shutil.copytree(built, root, ignore=shutil.ignore_patterns("release"))
    routes = ctx._read(root / "eval-cases.json")["cases"]
    refusal, ambiguous = routes[0].pop("alternatives")
    routes.extend([dict(id="decline", task="Define a fixture", stack_tokens=[], expect=refusal),
                   dict(id="clarify", task="Handle this", stack_tokens=[], expect=ambiguous)])
    write(root / "eval-cases.json", dict(cases=routes))
    triggers = ctx._read(root / "trigger-eval-cases.json")["cases"]
    triggers.append(dict(id="ignore", task="Define a fixture", expect=dict(action="abstain", skills=[])))
    write(root / "trigger-eval-cases.json", dict(cases=triggers))
    policy = ctx._read(root / "delivery.json")["always_on"]
    case = dict(id="waiting", path="custom-instructions/rules.md", quote="Owner rules with CRLF kept",
                rule="Report progress", turns=[
                    dict(prompt="Check a fixture", applies=True, trigger="activate", expect="Report what remains."),
                    dict(prompt="Define a fixture", applies=False, trigger="ignore", expect="No progress message.")])
    pair = dict(capability="x", intent="testing.verify", positive="route", negative="decline",
                why="A definition has nothing to verify.")
    write(root / ctx.CASES_FILE, dict(policy_sha256=hashlib.sha256(policy.encode()).hexdigest(),
                                      cases=[case], contrasts=[pair]))
    return root


def test_suite_travels_without_shipping_gold_to_the_model(suite, tmp_path, cache):
    assert cli.main(["eval", "check", "--manifest", str(suite / "sources.json")]) == 0
    mp = project.pack(suite, tmp_path / "demo.mp", sources_cache=cache)
    unpacked = project.unpack(mp, tmp_path / "unpacked")
    assert (unpacked / ctx.CASES_FILE).read_bytes() == (suite / ctx.CASES_FILE).read_bytes()
    assert not list((unpacked / "release").rglob(ctx.CASES_FILE))
    out = tmp_path / "design"
    assert cli.main(["eval", "design", "--manifest", str(suite / "sources.json"), "--out", str(out)]) == 0
    task = (out / "PROMPT.md").read_text(encoding="utf-8")
    assert "Test designer" in task and "Report what remains" not in task
    assert ctx._read(out / "inventory.json")["context"]["contrasts"] == 1
    harm = factory.harmonize_prompt(suite, tmp_path / "harm")
    task = (harm / "PROMPT.md").read_text(encoding="utf-8")
    assert "Test designer" in task and "Report what remains" in task
    (out / "observations.json").write_text("mine", encoding="utf-8")
    with pytest.raises(ValueError, match="move them first"):
        factory.test_design_prompt(suite, out)


@pytest.mark.parametrize("change,error", [
    ("narrow", "policy changed"), ("quote", "missing original"), ("gone", "untested"),
    ("rule", "missing delivered"), ("link", "linked"), ("escape", "invalid reference"),
    ("duplicate", "repeated id"), ("short", "follow-up"), ("no-positive", "untested"),
    ("trigger", "matching trigger"), ("unlinked", "link both"), ("ambiguous", "unambiguous"), ("missing", "missing intent"),
    ("negative", "unambiguous"), ("abstain", "missing_abstain"), ("malformed", "invalid turn")
])
def test_bad_probes_and_mutations_are_rejected(suite, change, error):
    path = suite / ctx.CASES_FILE
    doc = ctx._read(path)
    case = doc["cases"][0]
    if change == "narrow":
        policy = ctx._read(suite / "delivery.json")
        policy["always_on"] += " Only on explicit request."
        write(suite / "delivery.json", policy)
    elif change == "gone":
        doc["cases"] = []
    elif change == "link":
        case["path"] = "inputs/demo/linked.md"
        (suite / case["path"]).symlink_to(suite / "custom-instructions/rules.md")
    elif change == "escape":
        case["path"] = "inputs/demo/../../delivery.json"
    elif change == "duplicate":
        doc["cases"].append(case)
    elif change == "short":
        case["turns"].pop()
    elif change == "no-positive":
        case["turns"][0]["applies"] = False
    elif change == "malformed":
        case["turns"][0]["applies"] = 1
    elif change == "trigger":
        case["turns"][0]["trigger"] = "ignore"
    elif change == "unlinked":
        case["turns"][1].pop("trigger")
    elif change == "negative":
        doc["contrasts"][0]["negative"] = "route"
    elif change == "ambiguous":
        routes = ctx._read(suite / "eval-cases.json")
        routes["cases"][0]["alternatives"] = [routes["cases"][1]["expect"]]
        write(suite / "eval-cases.json", routes)
    elif change == "missing":
        doc["contrasts"] = []
    elif change == "abstain":
        triggers = ctx._read(suite / "trigger-eval-cases.json")
        triggers["cases"].pop()
        case["turns"][1].pop("trigger")
        write(suite / "trigger-eval-cases.json", triggers)
    else:
        case[change] = "An invented condition"
    write(path, doc)
    with pytest.raises(ValueError, match=error):
        ctx.inspect_suites(suite, strict=True)


def test_absent_suite_is_visible_for_legacy_and_required_in_strict_mode(built):
    report = ctx.inspect_suites(built)
    assert report["context"]["status"] == "unreviewed"
    assert report["coverage_gaps"]["missing_abstain"]
    with pytest.raises(ValueError, match="Missing context"):
        ctx.inspect_suites(built, strict=True)


def test_missing_needs_case_and_implicit_intent_are_visible():
    cap = SimpleNamespace(id="x", intents=[{"id": "test.a"}, {"id": "test.b"}], needs=[{"capability": "y"}])
    step = dict(capability="x", intent="test.a", needs=[dict(requires="y", applies=False)])
    route = dict(id="one", expect=dict(status="selected", selections=[step]), alternatives=[dict(status="selected")])
    surface = SimpleNamespace(skill_names={"demo", "demo-x"}, plugin={"command": "demo"})
    gaps = ctx.coverage(SimpleNamespace(by_id={"x": cap}), [route], surface, [])
    assert gaps["missing_intents"] == [("x", "test.b")]
    assert gaps["missing_needs"] == [("x", "y", True)]
    assert gaps["implicit_routes"] == ["one"] and gaps["missing_entries"] == ["demo-x"]


@pytest.mark.parametrize("fleet", [False, True])
def test_blind_trials_score_each_arm_and_reject_stale_and_partial_reports(suite, tmp_path, fleet):
    out = tmp_path / "blind"
    args = ["--manifest", str(suite / "sources.json"), "--context"]
    if fleet:
        peer = _make_fleet_package(tmp_path, slug="peer", name="Peer", description="Edit a record.",
                                   entries=[("edit", "Edit a record.", ["edit"])], replaces=[])
        args += ["--fleet", str(peer), "--budget", "2"]
    assert cli.main(["eval", "prepare", "--out", str(out), *args]) == 0
    blind = ctx._read(out / "sessions.json")
    assert blind["folded"] is fleet
    assert "Report what remains" not in json.dumps(blind) and "testing.verify" not in json.dumps(blind["sessions"])
    assert blind["sessions"] == {"session-1": ["Check a fixture", "Define a fixture"]}
    turns = [dict(prompt=p, response="Result", evidence="A trace excerpt.", applied=i == 0,
                  met=True, skills=["tester"] if i == 0 else []) for i, p in enumerate(blind["sessions"]["session-1"])]
    run = dict(mode="simulation", host="Test 1", model="fixture", digest=blind["digest"],
               original={"session-1": [dict(t, skills=[]) for t in turns]}, package={"session-1": turns})
    observed = tmp_path / "observations.json"

    def score():
        write(observed, run)
        return cli.main(["eval", "score", str(observed), *args])

    assert score() == 0
    turns[0]["skills"] = []
    assert score() == 1
    turns[0]["skills"] = ["tester"]
    turns[1]["applied"] = True
    assert score() == 1
    turns[1]["applied"] = False
    run["original"]["session-1"][0]["met"] = False
    assert score() == 1
    run["original"]["session-1"][0]["met"] = True
    turns.reverse()
    assert score() == 1
    turns.reverse()
    turns[0]["evidence"] = ""
    assert score() == 1
    turns[0]["evidence"] = "Trace."
    assert score() == 0
    turns.pop()
    assert score() == 1
    turns.append(dict(run["original"]["session-1"][1]))
    assert score() == 0
    doc = ctx._read(suite / ctx.CASES_FILE)
    doc["cases"][0]["turns"][0]["expect"] = "New rubric"
    write(suite / ctx.CASES_FILE, doc)
    assert score() == 1
    run["digest"] = "stale"
    assert score() == 1


@pytest.mark.parametrize("long", [True, False])
def test_native_rule_or_sessionstart_is_checked_independently_of_policy_md(tmp_path, long):
    policy = "é" * (12001 if long else 12000)
    plugin = dict(slug="demo", name="Demo", version="1.0.0")
    antigravity_adapter.write_antigravity_adapter(tmp_path, plugin, policy, None, None)
    (tmp_path / "policy.md").write_text(policy, encoding="utf-8")
    surface = SimpleNamespace(system_prompt=policy, plugin=plugin, skills=[])
    store_lab._discovery(tmp_path, "antigravity", surface, [])
    target = "hooks/policy.py" if long else "rules/AGENTS.md"
    (tmp_path / target).write_text("Changed", encoding="utf-8")
    with pytest.raises(ValueError, match="Antigravity"):
        store_lab._discovery(tmp_path, "antigravity", surface, [])


def test_adversarial_preparation_withholds_gold_and_preserves_review(suite):
    args = ["review", "--manifest", str(suite / "sources.json"), "--adversarial"]
    assert cli.main(args) == 0
    out = suite / ".mukade/factory/adversarial-review"
    prompt = (out / "PROMPT.md").read_text(encoding="utf-8")
    assert str(suite) in prompt and "Report what remains" not in prompt and "Check a fixture" not in prompt
    (out / "REVIEW.md").write_text("Independent observations", encoding="utf-8")
    assert cli.main(args) == 1
    assert (out / "REVIEW.md").read_text(encoding="utf-8") == "Independent observations"


def test_mcp_stages_authoring_and_context_without_calling_a_model(suite):
    from mukade.mcp import call_tool
    manifest = suite / "sources.json"
    assert call_tool("eval_design", {}, manifest)[0] == 0
    assert call_tool("eval_check", {}, manifest)[0] == 0
    assert call_tool("eval_prepare", {"context": True}, manifest)[0] == 0
    assert call_tool("eval_prepare", {"context": True, "trigger": True}, manifest)[0] == 1
    assert call_tool("prepare_review", {"adversarial": True}, manifest)[0] == 0
    assert (suite / ".mukade/factory/adversarial-review/PROMPT.md").exists()


def test_new_source_can_use_a_matching_intake_before_first_pack(tmp_path, upstream):
    from test_project_file import make_package
    root = make_package(tmp_path / "new", *upstream)
    source = ctx._read(root / "sources.json")["sources"][0]
    intake = factory.prepare_intake(source, root, root / ".mukade/factory/intake")
    assert ctx._reference(root, "inputs/demo/SKILL.md") == ("demo", "# Skill\n")
    write(intake / "source.json", {**source, "commit": "f" * 40})
    with pytest.raises(ValueError, match="stale intake"):
        ctx._reference(root, "inputs/demo/SKILL.md")
