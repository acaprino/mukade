"""Fixes for what whole jobs in live Claude Code sessions found (2026-12-03, docs/verification/).

1. The host calls the coordinator tool before it has read its schema: every answer carries the
   arguments of the call that follows it, and a wrong call says what to pass.
2. A decision or step data arrives as JSON text, and an output as an object: one meaning each, so
   they are read instead of refused.
3. A selection whose conditional prerequisite did not apply came without its judgment: the catalog
   answer names the capabilities to judge, and the refusal shows the judgment to add.
4. An area in focus listed what every capability uses every tool for, and three areas no longer
   fit in what the host keeps inline: an area lists tools by name.
5. A refinement after the last step was sent as an amendment of a map that was already completed.

Decisions below are fixtures: they prove the mechanics, not the reasoning of a host.
"""
import json
import shutil

import pytest

from muro import parse_capabilities
from muro.adapters import _skill
from muro.runtime import Coordinator, area_view, focused_catalog
from routing_helpers import FIXTURE, copy_delivery, copy_prompts, response
from test_audit_host import packaged
from test_coordinator_transport import call, rpc


@pytest.fixture
def coordinator(tmp_path):
    pkg = tmp_path / "pkg"
    pkg.mkdir()
    shutil.copytree(FIXTURE / "capabilities", pkg / "capabilities")
    for name in ("ROUTER.md", "entries.json"):
        shutil.copy2(FIXTURE / name, pkg / name)
    copy_prompts(pkg)
    copy_delivery(pkg)
    (tmp_path / "consumer").mkdir()
    return Coordinator(pkg, tmp_path / "consumer")


def refused(launcher, **arguments):
    answer = rpc(launcher, "tools/call", {"name": "coordinate", "arguments": arguments})
    assert answer["isError"], answer
    return answer["content"][0]["text"]


# 1. the next call ------------------------------------------------------------------------------

def test_every_answer_carries_the_arguments_of_the_call_that_follows_it(tmp_path):
    launcher = packaged(tmp_path) / "muro.py"
    project = tmp_path / "consumer"
    project.mkdir()
    task = "Decide what moves while the reader scrolls, then build it with CSS only"
    asked = call(launcher, project, "plan", task=task, focus=["pressroom-scroll"], stack=["stack:css-only"])
    decide = asked["submit_arguments"]
    assert decide["action"] == "plan" and decide["project"] == str(project) and decide["task"] == task
    assert decide["stack"] == ["stack:css-only"]                 # the same stack options, or the context differs
    assert {key: decide["payload"][key] for key in asked["context"]} == asked["context"]
    assert set(decide["payload"]) == {"task", "stack_tokens", "catalog_digest", "status", "selections", "reason", "questions"}

    # The host fills the marked values in and sends the arguments back as they are.
    decision = response(asked, ["pacing-spec", "scroll-build-css"])
    step = call(launcher, **{**decide, "payload": decision, "confirm": True})
    assert step["mode"] == "step" and step["capability"] == "pacing-spec"
    submit = step["submit_arguments"]
    assert submit["action"] == "step" and submit["map_id"] == step["map_id"] and submit["capability"] == "pacing-spec"
    assert submit["payload"]["outputs"] == {key: "<text>" for key in step["required_outputs"]}
    assert set(submit["payload"]["checks"][0]) == {"name", "status", "evidence"}

    def done(current):
        outputs = {key: f"{key} done" for key in current["required_outputs"]}
        checks = [{"name": name, "status": "pass", "evidence": "Fixture evidence."} for name in current["checks"]]
        return call(launcher, **{**current["submit_arguments"], "payload": {"outputs": outputs, "checks": checks}})

    second = done(step)
    assert second["capability"] == "scroll-build-css" and second["submit_arguments"]["capability"] == "scroll-build-css"
    assert done(second)["mode"] == "completed"


def test_a_step_left_for_the_end_names_the_check_and_complete_calls(coordinator):
    task = "Decide what moves while the reader scrolls"
    asked = coordinator.propose(task, compact=True, focus={"pacing-spec"})
    step = coordinator.confirm(task, ["pacing-spec"], classification=response(asked, ["pacing-spec"]))
    end = coordinator.record({key: "done" for key in step["required_outputs"]}, step["map_id"], "pacing-spec")
    assert end["mode"] == "checks"
    check, complete = end["submit_check_arguments"], end["submit_complete_arguments"]
    assert check["action"] == "check" and check["map_id"] == end["map_id"] and isinstance(check["payload"], list)
    assert complete == {"action": "complete", "project": str(coordinator.project_root), "map_id": end["map_id"]}


def test_a_direct_answer_names_the_record_call(coordinator):
    task = "Check the claims of this draft"
    asked = coordinator.propose(task, compact=True, focus={"fact-check"})
    direct = coordinator.propose(task, classification=response(asked, ["fact-check"]))
    assert direct["mode"] == "direct"
    assert direct["submit_arguments"] == {
        "action": "record", "project": str(coordinator.project_root), "direct": True, "capability": "fact-check",
        "payload": {"claims_table": "<text>", "corrections": "<text>"}}


def test_a_wrong_call_says_what_to_pass(tmp_path):
    launcher = packaged(tmp_path) / "muro.py"
    project = tmp_path / "consumer"
    project.mkdir()
    missing = refused(launcher, action="plan", task="Check the claims")
    assert "project is required" in missing and "absolute path" in missing and "KeyError" not in missing
    assert "absolute path" in refused(launcher, action="plan", project="consumer", task="Check the claims")
    unknown = refused(launcher, action="plan", project=str(project), classification={})
    assert "Unknown argument classification" in unknown and "payload" in unknown    # the names it does take
    assert "plan, resume, inputs, step" in refused(launcher, action="start", project=str(project))
    assert "takes no payload" in refused(launcher, action="resume", project=str(project), payload={})
    assert "as an object and not as text" in refused(launcher, action="plan", project=str(project), task="x",
                                                      payload="the decision")
    tool = rpc(launcher, "tools/list", {})["tools"][0]
    assert all(spec.get("description") for spec in tool["inputSchema"]["properties"].values())


# 2. one meaning, two spellings -----------------------------------------------------------------

def test_a_payload_sent_as_json_text_is_read(tmp_path):
    launcher = packaged(tmp_path) / "muro.py"
    project = tmp_path / "consumer"
    project.mkdir()
    task = "Check the claims of this draft"
    asked = call(launcher, project, "plan", task=task, focus=["fact-check"])
    direct = call(launcher, project, "plan", task=task, payload=json.dumps(response(asked, ["fact-check"])))
    assert direct["mode"] == "direct" and direct["capability"] == "fact-check"


def test_an_output_handed_over_as_data_is_recorded_as_its_json(coordinator):
    task = "Decide what moves while the reader scrolls"
    asked = coordinator.propose(task, compact=True, focus={"pacing-spec"})
    step = coordinator.confirm(task, ["pacing-spec"], classification=response(asked, ["pacing-spec"]))
    plan = {"sections": [{"name": "Apertura", "moves": ["titolo"]}]}
    end = coordinator.step_atomic({"outputs": {"pacing-plan": plan, "reduced-motion": "Static."}}, step["map_id"], "pacing-spec")
    assert end["mode"] == "checks"
    recorded = coordinator._state()["outputs"]
    assert json.loads(recorded["pacing-plan"]) == plan and "Apertura" in recorded["pacing-plan"]   # text, not escaped
    assert recorded["reduced-motion"] == "Static."


@pytest.mark.parametrize("value", ["", "  ", 7, True, None, {}, []])
def test_an_output_that_is_no_content_is_refused_by_name(coordinator, value):
    task = "Check the claims of this draft"
    asked = coordinator.propose(task, compact=True, focus={"fact-check"})
    coordinator.propose(task, classification=response(asked, ["fact-check"]))
    with pytest.raises(ValueError, match="Output values must be nonempty strings: corrections is not"):
        coordinator.record_direct({"claims_table": "Three claims traced.", "corrections": value}, "fact-check")
    assert coordinator._direct_outputs() == {}


def test_a_direct_output_as_data_is_recorded_as_its_json(coordinator):
    stored = coordinator.record_direct({"claims_table": [{"claim": "A", "source": "B"}], "corrections": "None."}, "fact-check")
    assert json.loads(stored["recorded_outputs"]["claims_table"]) == [{"claim": "A", "source": "B"}]


# 3. conditional prerequisites ------------------------------------------------------------------

def test_the_catalog_answer_names_the_capabilities_whose_prerequisites_are_judged(coordinator):
    task = "Write this week's digest of the stories already published"
    asked = coordinator.propose(task, compact=True, focus={"pressroom-stories"})
    assert asked["needs_to_judge"] == {"newsletter-edition": ["story-brief"]}
    # Only what the answer shows: an index line carries no `needs`, so there is nothing to judge from it.
    assert "needs_to_judge" not in coordinator.propose(task, compact=True, focus={"pressroom-desk"})
    assert "needs_to_judge" not in coordinator.propose(task, compact=True, focus=set())


def test_a_selection_without_its_judgment_is_told_the_judgment_to_add(coordinator):
    task = "Write this week's digest of the stories already published"
    asked = coordinator.propose(task, compact=True, focus={"pressroom-stories"})
    decision = response(asked, ["newsletter-edition"])
    del decision["selections"][0]["needs"]
    with pytest.raises(ValueError) as refusal:
        coordinator.propose(task, classification=decision)
    text = str(refusal.value)
    assert "must judge exactly its declared conditional prerequisites" in text
    assert '"needs": [{"requires": "story-brief", "applies": true|false, "reason": "<why, for this task>"}]' in text
    assert "applies false" in text
    # The judgment the refusal asks for is accepted, and a prerequisite that does not apply is not planned.
    direct = coordinator.propose(task, classification=response(asked, ["newsletter-edition"]))
    assert direct["mode"] == "direct" and direct["capability"] == "newsletter-edition"


# 4. an area lists tools by name ----------------------------------------------------------------

def test_an_area_lists_tools_by_name_and_a_named_capability_comes_whole(coordinator):
    entries = json.loads((FIXTURE / "entries.json").read_text(encoding="utf-8"))["entries"]
    full = {entry["id"]: entry for entry in coordinator.catalog}["newsletter-edition"]
    assert full["tools"][0]["purpose"]

    def shown(focus):
        return {item["id"]: item for item in focused_catalog(coordinator.catalog, focus, entries) if "id" in item}

    area = shown({"pressroom-stories"})["newsletter-edition"]
    assert area["tools"] == [{"name": "mail-preview", "required": True}]
    # Nothing else of the capability is dropped: the choice among an area's capabilities needs all of it.
    assert {key: value for key, value in area.items() if key != "tools"} == \
           {key: value for key, value in full.items() if key != "tools" and value not in ([], {}, "—", None, False)}
    assert shown({"pressroom-stories", "newsletter-edition"})["newsletter-edition"]["tools"] == full["tools"]
    assert shown({"newsletter-edition"})["newsletter-edition"]["tools"] == full["tools"]
    # A package without entries names capabilities, so they come whole as before.
    alone = {item["id"]: item for item in focused_catalog(coordinator.catalog, {"newsletter-edition"}, None)}
    assert alone["newsletter-edition"]["tools"] == full["tools"]
    assert area_view({"id": "x"}) == {"id": "x"} and "purpose" in full["tools"][0]      # the catalog is not changed


def test_the_step_says_what_the_capability_uses_each_tool_for(coordinator):
    task = "Write this week's digest of the stories already published"
    asked = coordinator.propose(task, compact=True, focus={"pressroom-stories"})
    assert "Tools come by name" in asked["instructions"] and len(asked["instructions"]) < 800
    direct = coordinator.propose(task, classification=response(asked, ["newsletter-edition"]))
    assert direct["tools"][0]["purpose"] == "Render the edition as a subscriber's mail client shows it."


# 5. a refinement after the end -----------------------------------------------------------------

def test_an_amendment_of_a_completed_map_says_how_to_plan_the_refinement(coordinator):
    task = "Decide what moves while the reader scrolls"
    asked = coordinator.propose(task, compact=True, focus={"pacing-spec"})
    decision = response(asked, ["pacing-spec"])
    step = coordinator.confirm(task, ["pacing-spec"], classification=decision)
    done = coordinator.step_atomic({
        "outputs": {key: "done" for key in step["required_outputs"]},
        "checks": [{"name": name, "status": "pass", "evidence": "Fixture evidence."} for name in step["checks"]],
    }, step["map_id"], "pacing-spec")
    assert done["mode"] == "completed"
    with pytest.raises(ValueError, match="the last one is completed: repeat this plan call without --amend"):
        coordinator.confirm(task, ["pacing-spec"], classification=decision, amend=True)
    # What the refusal says to do works: the same call without the amendment starts a new map.
    again = coordinator.confirm(task, ["pacing-spec"], classification=decision)
    assert again["mode"] == "step" and again["map_id"] != step["map_id"]


def test_a_step_the_new_plan_lacks_cannot_be_preserved_and_the_refusal_names_the_plan(coordinator):
    first = "Decide what moves while the reader scrolls"
    asked = coordinator.propose(first, compact=True, focus={"pacing-spec"})
    step = coordinator.confirm(first, ["pacing-spec"], classification=response(asked, ["pacing-spec"]))
    coordinator.step_atomic({
        "outputs": {key: "done" for key in step["required_outputs"]},
        "checks": [{"name": name, "status": "pass", "evidence": "Fixture evidence."} for name in step["checks"]],
    }, step["map_id"], "pacing-spec")
    refined = "Check the claims of this draft instead"
    asked = coordinator.propose(refined, compact=True, focus={"fact-check"}, new=True)
    with pytest.raises(ValueError, match=r"not present in new plan \(fact-check\); preserve only steps the new plan has"):
        coordinator.confirm(refined, ["fact-check"], classification=response(asked, ["fact-check"]),
                            preserve_completed=["pacing-spec"])


# the generated skill ---------------------------------------------------------------------------

def test_every_host_skill_gives_the_tool_calls_and_says_the_method_is_in_the_step():
    capabilities = parse_capabilities(FIXTURE / "capabilities")
    entries = json.loads((FIXTURE / "entries.json").read_text(encoding="utf-8"))["entries"]
    plugin = {"slug": "pressroom", "name": "Pressroom", "command": "pressroom", "version": "0.1.0"}
    for host in ("claude-code", "codex", "pi", "opencode", "hermes", "antigravity", "vscode-copilot"):
        # An entry links to the main skill's coordinated work, which gives the calls once (ADR-0037, 2026-12-05).
        narrow = _skill(plugin, host, capabilities=capabilities, entry=entries[2], entries=entries)
        assert "(../pressroom/SKILL.md#coordinated-work)" in narrow, host
        flat = " ".join(_skill(plugin, host, capabilities=capabilities, entries=entries).split())
        assert "This file holds no method" in flat and "size is no reason to skip the calls" in flat, host
        assert '{"action": "plan", "project": "<project>", "task": "<user task>", "focus": [' in flat, host
        assert '"action": "step", "project": "<project>", "map_id": "<map_id>", "capability": "<step_id>"' in flat
        assert '"action": "record", "project": "<project>", "direct": true' in flat, host
        assert "`payload` is the JSON object itself, never its text, and every output value is text" in flat
        for field in ("submit_arguments", "submit_check_arguments", "submit_complete_arguments", "needs_to_judge"):
            assert f"`{field}`" in flat, (host, field)
        assert "lists its tools by name" in flat, host
    assert '"focus": ["<pressroom- skill>", "<another pressroom- skill>"]' in flat
    # A package without entries reads the index first, names capabilities and links its independent procedures.
    alone = " ".join(_skill(plugin, "codex", capabilities=capabilities).split())
    assert '"task": "<user task>"}`, with `"focus": ["<capability id>"]` to read capabilities in full' in alone
    assert "Beyond the procedures linked above, this file holds no method" in alone
    # A procedure receives its own saved results (ADR-0043), so revising one loads them like declared reads.
    assert "- [Fact check](capabilities/fact-check.md)\n" in _skill(plugin, "codex", capabilities=capabilities)
    assert ("For a link marked **load saved inputs first**, or to revise a result the same procedure saved before, "
            "call `coordinate` on `pressroom-coordinator` with action `inputs`") in alone
