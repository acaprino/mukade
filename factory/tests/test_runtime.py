"""Executable coordinator workflow tests."""
import json
import shutil

import pytest

from mukade.state_location import state_directory
from mukade.runtime import RESTRICTED_PLACEHOLDER, Coordinator
from routing_helpers import FIXTURE, copy_delivery, copy_prompts, decision, declare_prerequisite, proposed


@pytest.fixture
def package(tmp_path):
    # Capabilities and router only, with no manifest: the copy keeps the default identity and its state
    # folder is `.mukade`.
    root = tmp_path / "package"
    root.mkdir()
    shutil.copytree(FIXTURE / "capabilities", root / "capabilities")
    shutil.copy2(FIXTURE / "ROUTER.md", root / "ROUTER.md")
    copy_prompts(root)
    copy_delivery(root)
    return root


SCROLL_STORY = ["story-brief", "pacing-spec", "scroll-build-gsap"]
BRIEF_OUTPUTS = {"audience": "first-time beekeepers", "angle": "one hive, one year",
                 "outline": "spring, summer, autumn, winter", "voice": "plain, warm, exact"}


def test_scroll_task_proposes_ordered_steps_without_writing_map(package, tmp_path):
    coordinator = Coordinator(package, tmp_path / "consumer")
    result = proposed(coordinator, "Plan a story and build its scroll movement", SCROLL_STORY, {"stack:gsap"})
    assert result["mode"] == "confirm"
    assert result["plan"] == SCROLL_STORY
    assert "instructions" not in result
    assert not (state_directory(tmp_path / "consumer", "mukade") / "map.md").exists()


def test_single_step_needs_no_map_or_confirmation(package, tmp_path):
    # A short step runs directly; a step the catalog declares resumable gets a map (ADR-0015).
    result = proposed(Coordinator(package, tmp_path / "consumer"), "Decide how long each reveal lasts", ["pacing-spec"])
    assert result["mode"] == "direct"
    assert result["capability"] == "pacing-spec"
    assert "# Pacing specification" in result["instructions"]


def test_confirm_then_record_advances_one_step_at_a_time(package, tmp_path):
    coordinator = Coordinator(package, tmp_path / "consumer")
    task = "Plan a story and build its scroll movement"
    plan = proposed(coordinator, task, SCROLL_STORY, {"stack:gsap"})["plan"]
    step = coordinator.confirm(task, plan)
    assert step["capability"] == "story-brief"
    assert "Pacing specification" not in step["instructions"]
    map_id = step["map_id"]
    with pytest.raises(ValueError, match="voice"):
        coordinator.record({"angle": "one hive, one year"}, map_id, "story-brief")
    nxt = coordinator.record(dict(BRIEF_OUTPUTS), map_id, "story-brief")
    assert nxt["capability"] == "pacing-spec"
    with pytest.raises(ValueError, match="already recorded"):
        coordinator.record({"angle": "two hives"}, map_id, "pacing-spec")
    nxt = coordinator.record({"pacing-plan": "scrub", "reduced-motion": "disable"}, map_id, "pacing-spec")
    assert nxt["capability"] == "scroll-build-gsap"
    final = coordinator.record({"scroll-patch": "src/Story.tsx", "scroll-verified": "pending"}, map_id, "scroll-build-gsap")
    assert final["mode"] == "checks"
    assert final["map_id"] == map_id
    assert list(final["checks_by_capability"]) == ["story-brief", "pacing-spec", "scroll-build-gsap"]
    assert final["results"] == []
    text = (state_directory(tmp_path / "consumer", "mukade") / "map.md").read_text(encoding="utf-8")
    assert "## Plan" in text and "## Outputs" in text
    assert "scroll-build-gsap" in text


def test_existing_outputs_skip_prerequisites_on_resume(package, tmp_path):
    # The catalog has no prerequisite edges; declare fixture edges to test the mechanism.
    declare_prerequisite(package, "scroll-build-gsap", "pacing-spec")
    # An after prerequisite needs one check scope (ADR-0018): story-brief scopes two, series-concept one.
    declare_prerequisite(package, "pacing-spec", "series-concept")
    coordinator = Coordinator(package, tmp_path / "consumer")
    state = state_directory(tmp_path / "consumer", "mukade") / "state.json"
    state.parent.mkdir(parents=True)
    task = "Plan a story and build its scroll movement"
    route = decision(coordinator, task, ["scroll-build-gsap"], {"stack:gsap"})
    state.write_text(json.dumps({"schema_version": 2, "map_id": "saved-map", "classification": route, "task": task,
                                "plan": ["series-concept", "pacing-spec", "scroll-build-gsap"],
                                "stack_tokens": ["stack:gsap"],
                                "outputs": {"pacing-plan": "done", "reduced-motion": "done"},
                                "results": []}), encoding="utf-8")
    result = coordinator.resume()
    assert result["capability"] == "scroll-build-gsap"
    assert result["map_id"] == "saved-map"


def test_record_check_requires_evidence(package, tmp_path):
    coordinator = Coordinator(package, tmp_path / "consumer")
    task = "Plan a story"
    proposal = proposed(coordinator, task, ["story-brief"])
    step = coordinator.confirm(task, proposal["plan"])
    with pytest.raises(ValueError, match="evidence"):
        coordinator.record_check({"name": "audience_named", "status": "pass"}, step["map_id"], step["capability"])


def test_forbidden_stack_is_not_silently_replaced(package, tmp_path):
    coordinator = Coordinator(package, tmp_path / "consumer")
    with pytest.raises(ValueError, match="[Ii]ncompatible"):
        proposed(coordinator, "Plan a story and build its scroll movement", ["scroll-build-gsap"], {"stack:forbidden"})


def test_scroll_request_with_stated_behavior_needs_no_pacing_or_brief_step(package, tmp_path):
    coordinator = Coordinator(package, tmp_path / "consumer")
    result = proposed(coordinator, "Pin the opening section and scrub its image scale with ScrollTrigger",
                      ["scroll-build-gsap"], {"stack:gsap"})
    assert result["mode"] == "direct"
    assert result["capability"] == "scroll-build-gsap"


@pytest.mark.parametrize("atomic", [False, True])
@pytest.mark.parametrize("status", ["pass", "not-tested"])
def test_completed_map_supersedes_direct_handoff(package, tmp_path, atomic, status):
    co = Coordinator(package, tmp_path / "consumer")
    co.record_direct({**BRIEF_OUTPUTS, "angle": "old"}, "story-brief")
    co.record_direct({"claims_table": "other", "corrections": "none"}, "fact-check")
    task = "Refresh the brief and pace it"
    step = co.confirm(task, proposed(co, task, ["story-brief", "pacing-spec"])["plan"])
    mid = step["map_id"]
    for cap, values in [("story-brief", BRIEF_OUTPUTS), ("pacing-spec", {"pacing-plan": "slow", "reduced-motion": "off"})]:
        checks = [dict(name=name, status=status, evidence="fixture") for name in step["checks"]]
        if atomic:
            step = co.step_atomic({"outputs": values, "checks": checks}, mid, cap)
        else:
            step = co.record(values, mid, cap)
            co.record_check(checks, mid, cap)
        if cap == "story-brief":
            assert co.resume()["recorded_outputs"]["angle"] == BRIEF_OUTPUTS["angle"]
            assert co.native_inputs("pacing-spec")["mode"] == "active-map"
    if not atomic:
        step = co.complete(mid)
    assert step["mode"] == "completed"
    fresh = Coordinator(package, tmp_path / "consumer")
    saved = fresh.native_inputs("pacing-spec")["recorded_outputs"]
    assert saved == ({"angle": BRIEF_OUTPUTS["angle"], "outline": BRIEF_OUTPUTS["outline"]} if status == "pass" else {})
    assert fresh._direct_outputs()["claims_table"] == "other"
    fresh.record_direct({**BRIEF_OUTPUTS, "angle": "newer"}, "story-brief")
    fresh.complete(mid)
    assert fresh.native_inputs("pacing-spec")["recorded_outputs"]["angle"] == "newer"


def test_failed_completion_keeps_the_old_handoff_until_the_retry(package, tmp_path, monkeypatch):
    co = Coordinator(package, tmp_path / "consumer")
    co.record_direct({**BRIEF_OUTPUTS, "angle": "old"}, "story-brief")
    task = "Refresh the brief"
    step = co.confirm(task, proposed(co, task, ["story-brief"])["plan"])
    mid = step["map_id"]
    payload = {"outputs": BRIEF_OUTPUTS, "checks": [
        dict(name=name, status="pass", evidence="fixture") for name in step["checks"]]}
    with monkeypatch.context() as patch:
        def fail(state):
            raise OSError("map write failed")
        patch.setattr(co, "_write_state", fail)
        with pytest.raises(OSError, match="map write failed"):
            co.step_atomic(payload, mid, "story-brief")
    assert co._direct_outputs()["angle"] == "old"
    assert co.native_inputs("pacing-spec")["mode"] == "active-map"
    assert co.step_atomic(payload, mid, "story-brief")["mode"] == "completed"
    assert co.native_inputs("pacing-spec")["recorded_outputs"]["angle"] == BRIEF_OUTPUTS["angle"]


def test_repeated_producers_do_not_promote_one_arbitrary_brief(package, tmp_path):
    co = Coordinator(package, tmp_path / "consumer")
    co.record_direct({**BRIEF_OUTPUTS, "angle": "old"}, "story-brief")
    task = "Write two separate briefs"
    answer = decision(co, task, ["story-brief", "story-brief"])
    for index, selection in enumerate(answer["selections"], 1):
        selection["step_id"] = f"story-brief#{index}"
    step = co.confirm(task, co.propose(task, classification=answer)["plan"])
    for index in (1, 2):
        payload = {"outputs": {**BRIEF_OUTPUTS, "angle": f"angle {index}"}, "checks": [
            dict(name=name, status="pass", evidence="fixture") for name in step["checks"]]}
        step = co.step_atomic(payload, step["map_id"], step["step_id"])
    assert step["mode"] == "completed"
    assert co.native_inputs("pacing-spec")["recorded_outputs"] == {}


def test_saved_context_is_scoped_across_direct_and_mapped_work(package, tmp_path):
    co = Coordinator(package, tmp_path / "consumer")
    co.record_direct(BRIEF_OUTPUTS, "story-brief")
    other = {"claims_table": "unrelated", "corrections": "none"}
    receipt = co.record_direct(other, "fact-check")
    assert receipt["recorded_outputs"] == other
    direct = proposed(co, "Pace the opening", ["pacing-spec"])
    expected = {key: BRIEF_OUTPUTS[key] for key in ["angle", "outline"]}
    assert direct["recorded_outputs"] == co.native_inputs("pacing-spec")["recorded_outputs"] == expected
    task = "Refresh the brief and pace it"
    step = co.confirm(task, proposed(co, task, ["story-brief", "pacing-spec"])["plan"])
    # The producer receives its own saved brief to refresh it, and nothing it neither reads nor produces.
    assert step["recorded_outputs"] == BRIEF_OUTPUTS
    co.record(BRIEF_OUTPUTS, step["map_id"], "story-brief")
    assert co.resume()["recorded_outputs"] == BRIEF_OUTPUTS


def test_restricted_results_reach_only_explicit_readers_on_resume(package, tmp_path):
    path = package / "capabilities/story-brief.md"
    original = path.read_text(encoding="utf-8")
    before = Coordinator(package, tmp_path).digest
    path.write_text(original.replace("id: story-brief", "id: story-brief\nrestricted_handoff: true"), encoding="utf-8")
    co = Coordinator(package, tmp_path)
    assert co.digest != before
    task = "Make a brief then pace the opening"
    step = co.confirm(task, proposed(co, task, ["story-brief", "pacing-spec"])["plan"])
    co.record(BRIEF_OUTPUTS, step["map_id"], "story-brief")
    assert Coordinator(package, tmp_path).resume()["recorded_outputs"] == {
        "angle": BRIEF_OUTPUTS["angle"], "outline": BRIEF_OUTPUTS["outline"]}
    path.write_text(original.replace("id: story-brief", "id: story-brief\nrestricted_handoff: 1"), encoding="utf-8")
    with pytest.raises(ValueError, match="restricted_handoff"):
        Coordinator(package, tmp_path)


@pytest.mark.parametrize("empty", [{}, [], " { } ", "[\n ]"])
def test_empty_structured_output_is_refused_before_persistence(package, tmp_path, empty):
    co = Coordinator(package, tmp_path / "consumer")
    with pytest.raises(ValueError, match="nonempty"):
        co.record_direct(dict(BRIEF_OUTPUTS, angle=empty), "story-brief")
    assert co._direct_outputs() == {}


FACT_CHECK = {"claims_table": "Three claims traced to their sources.", "corrections": "None needed."}


def _walk_map(co, step, outputs):
    """Hand every step its fixture outputs with passing checks until the map completes."""
    while step["mode"] == "step":
        checks = [{"name": name, "status": "pass", "evidence": "fixture"} for name in step["checks"]]
        step = co.step_atomic({"outputs": outputs[step["capability"]], "checks": checks}, step["map_id"], step["step_id"])
    return step


def test_a_producer_receives_its_own_saved_outputs_on_a_new_request(package, tmp_path):
    # "Revise last week's document": the producer's own saved result is its input, without listing it in reads.
    co = Coordinator(package, tmp_path / "consumer")
    co.record_direct(FACT_CHECK, "fact-check")
    co.record_direct(BRIEF_OUTPUTS, "story-brief")
    direct = proposed(co, "Revise last week's fact check", ["fact-check"])
    assert direct["mode"] == "direct" and direct["recorded_outputs"] == FACT_CHECK
    assert co.native_inputs("fact-check")["recorded_outputs"] == FACT_CHECK
    task = "Revise last week's brief"
    step = co.confirm(task, proposed(co, task, ["story-brief"])["plan"])
    assert step["mode"] == "step" and step["recorded_outputs"] == BRIEF_OUTPUTS
    assert Coordinator(package, tmp_path / "consumer").resume()["recorded_outputs"] == BRIEF_OUTPUTS


def test_saved_outputs_skip_a_capability_that_neither_reads_nor_produces_them(package, tmp_path):
    co = Coordinator(package, tmp_path / "consumer")
    co.record_direct(FACT_CHECK, "fact-check")
    co.record_direct(BRIEF_OUTPUTS, "story-brief")
    direct = proposed(co, "Plan a series of hive stories", ["series-concept"])
    assert direct["mode"] == "direct" and direct["recorded_outputs"] == {}
    assert co.native_inputs("series-concept")["recorded_outputs"] == {}
    assert co.native_inputs("pacing-spec")["recorded_outputs"] == {key: BRIEF_OUTPUTS[key] for key in ("angle", "outline")}


def test_map_completion_refreshes_a_producers_saved_output_no_other_capability_reads(package, tmp_path):
    co = Coordinator(package, tmp_path / "consumer")
    old = {"claims_table": "Last week's table.", "corrections": "Last week's corrections."}
    co.record_direct(old, "fact-check")
    task = "Check the claims again and pace the story"
    step = co.confirm(task, proposed(co, task, ["fact-check", "pacing-spec"])["plan"])
    assert step["capability"] == "fact-check" and step["recorded_outputs"] == old
    pacing = {"pacing-plan": "slow", "reduced-motion": "off"}
    assert _walk_map(co, step, {"fact-check": FACT_CHECK, "pacing-spec": pacing})["mode"] == "completed"
    # Only its producer receives claims_table: the checked value replaces the old one instead of removing it,
    # and outputs that were never saved directly stay in the map.
    assert co._direct_outputs() == FACT_CHECK
    assert co.native_inputs("fact-check")["recorded_outputs"] == FACT_CHECK


def test_a_restricted_output_stays_out_of_the_map_file_but_reaches_its_reader(package, tmp_path):
    path = package / "capabilities/story-brief.md"
    path.write_text(path.read_text(encoding="utf-8").replace("id: story-brief", "id: story-brief\nrestricted_handoff: true"),
                    encoding="utf-8")
    co = Coordinator(package, tmp_path / "consumer")
    task = "Make a brief then pace the opening"
    step = co.confirm(task, proposed(co, task, ["story-brief", "pacing-spec"])["plan"])
    nxt = co.record(BRIEF_OUTPUTS, step["map_id"], "story-brief")
    assert nxt["capability"] == "pacing-spec"
    assert nxt["recorded_outputs"] == {key: BRIEF_OUTPUTS[key] for key in ("angle", "outline")}
    text = (co.state_dir / "map.md").read_text(encoding="utf-8")
    assert nxt["map_path"] == str(co.state_dir / "map.md")
    assert all(value not in text for value in BRIEF_OUTPUTS.values())
    assert all(f"- {key}: {RESTRICTED_PLACEHOLDER}" in text for key in BRIEF_OUTPUTS)
    assert co._state()["outputs"] == BRIEF_OUTPUTS
    end = co.record({"pacing-plan": "slow reveal", "reduced-motion": "static"}, step["map_id"], "pacing-spec")
    assert end["mode"] == "checks"
    assert "- pacing-plan: slow reveal" in (co.state_dir / "map.md").read_text(encoding="utf-8")


@pytest.mark.parametrize("empty", ['[{}]', '[[]]', '""', '" "', 'null', '{"a": {}}', '{"a": [null, ""]}',
                                   [{}], [[]], {"a": {}}, [None, ""]])
def test_an_output_whose_json_holds_no_content_is_refused(package, tmp_path, empty):
    co = Coordinator(package, tmp_path / "consumer")
    with pytest.raises(ValueError, match="Output values must be nonempty strings: angle is not"):
        co.record_direct(dict(BRIEF_OUTPUTS, angle=empty), "story-brief")
    assert co._direct_outputs() == {}


@pytest.mark.parametrize("value", ['0', 'false', '- [ ] write tests', '{"a": 1}', '["", "x"]', 'one hive, one year',
                                   '{not json'])
def test_an_output_with_content_is_recorded_as_given(package, tmp_path, value):
    co = Coordinator(package, tmp_path / "consumer")
    co.record_direct(dict(BRIEF_OUTPUTS, angle=value), "story-brief")
    assert co._direct_outputs()["angle"] == value


def test_a_contentless_value_saved_before_the_check_does_not_reach_readers(package, tmp_path):
    co = Coordinator(package, tmp_path / "consumer")
    co.record_direct(BRIEF_OUTPUTS, "story-brief")
    co.context_outputs_path.write_text(json.dumps(dict(BRIEF_OUTPUTS, angle="[{}]", outline="null")), encoding="utf-8")
    assert co.native_inputs("pacing-spec")["recorded_outputs"] == {}
    assert co.native_inputs("story-brief")["recorded_outputs"] == {
        key: BRIEF_OUTPUTS[key] for key in ("audience", "voice")}


def test_a_passing_map_refreshes_a_saved_value_an_earlier_runtime_accepted_without_content(package, tmp_path):
    # An earlier runtime refused only a top-level {} or []: such a value is not handed out, but its key is still
    # saved, so the map's checked result replaces it instead of being dropped with it.
    co = Coordinator(package, tmp_path / "consumer")
    co.record_direct(BRIEF_OUTPUTS, "story-brief")
    co.context_outputs_path.write_text(json.dumps(dict(BRIEF_OUTPUTS, angle='{"points": []}')), encoding="utf-8")
    assert co.native_inputs("pacing-spec")["recorded_outputs"] == {"outline": BRIEF_OUTPUTS["outline"]}
    co.record_direct({"claims_table": "Two claims traced.", "corrections": "None."}, "fact-check")
    assert json.loads(co.context_outputs_path.read_text(encoding="utf-8"))["angle"] == '{"points": []}'
    task = "Refresh the brief"
    step = co.confirm(task, proposed(co, task, ["story-brief"])["plan"])
    refreshed = dict(BRIEF_OUTPUTS, angle="B2", outline="three seasons")
    assert _walk_map(co, step, {"story-brief": refreshed})["mode"] == "completed"
    assert co.native_inputs("pacing-spec")["recorded_outputs"] == {"angle": "B2", "outline": "three seasons"}


def test_a_repeated_restricted_producer_receives_its_earlier_instance_and_a_non_reader_does_not(package, tmp_path):
    path = package / "capabilities/story-brief.md"
    path.write_text(path.read_text(encoding="utf-8").replace("id: story-brief", "id: story-brief\nrestricted_handoff: true"),
                    encoding="utf-8")
    co = Coordinator(package, tmp_path / "consumer")
    task = "Write two briefs, check their claims, then pace the second"
    answer = decision(co, task, ["story-brief", "story-brief", "fact-check", "pacing-spec"])
    for index, selection in enumerate(answer["selections"][:2], 1):
        selection["step_id"] = f"story-brief#{index}"
    step = co.confirm(task, co.propose(task, classification=answer)["plan"])
    assert step["step_id"] == "story-brief#1" and step["recorded_outputs"] == {}
    first, second = dict(BRIEF_OUTPUTS, angle="angle 1"), dict(BRIEF_OUTPUTS, angle="angle 2")
    step = co.record(first, step["map_id"], "story-brief#1")
    # Its own outputs count as read, so the second instance receives the first one's restricted results.
    assert step["step_id"] == "story-brief#2"
    assert step["recorded_outputs"] == {f"story-brief#1.{key}": value for key, value in first.items()}
    step = co.record(second, step["map_id"], "story-brief#2")
    assert step["capability"] == "fact-check" and step["recorded_outputs"] == {}
    step = co.record(FACT_CHECK, step["map_id"], "fact-check")
    assert step["capability"] == "pacing-spec"
    assert step["recorded_outputs"] == dict(FACT_CHECK, **{f"story-brief#{index}.{key}": brief[key]
                                                         for index, brief in ((1, first), (2, second))
                                                         for key in ("angle", "outline")})
