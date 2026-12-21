"""A package is used for the whole result, again on later turns, and without talk of its mechanics.

Owner, 2026-11-27, watching a production session (ADR-0037): the host had designed screens by hand
until told to use the package, then selected one capability for a request that named a result
("too static, rigid, square; icons instead of buttons?"), and announced its plans and steps.

The prompt and the generated skills state the rules. That a host applies them is not proved here: the
live runs are in docs/verification/2026-11-27-natural-use.md.
"""
import json
from pathlib import Path

import pytest

from mukade import parse_capabilities
from mukade.adapters import _skill
from mukade.runtime import focused_catalog

ROOT = Path(__file__).resolve().parent.parent
FIXTURE = Path(__file__).resolve().parent / "fixtures" / "package"
PLUGIN = {"slug": "pressroom", "name": "Pressroom", "command": "pressroom", "version": "0.1.0"}


def _flat(text):
    return " ".join(text.split())


def test_the_selection_is_sized_to_the_result_not_to_the_words():
    text = _flat((ROOT / "prompts" / "classify.md").read_text(encoding="utf-8"))
    assert "smallest sufficient set" not in text
    assert "Size the selection to the outcome, not to the words of the request" in text
    assert "the user names a result, not the crafts it takes" in text
    assert "the brief groups included" in text
    # what stays: a precise operation is one capability, a ruled-out stage stays out, no repeated work
    assert "A precise operation" in text and "is the capability that does it" in text
    assert "A stage the user rules out stays out" in text
    assert "a specification asked for on its own does not ask for its code" in text
    assert "Never add a capability whose work only repeats one already selected" in text


def _skills():
    caps = parse_capabilities(FIXTURE / "capabilities")
    entry = {"name": "pressroom-stories", "description": "Use when writing a story.",
             "capabilities": [caps[0].id]}
    for host in ("claude-code", "codex", "pi", "opencode", "hermes"):
        umbrella = _skill(PLUGIN, host, capabilities=caps, entries=[entry])
        yield host, _flat(umbrella)
        narrow = _skill(PLUGIN, host, capabilities=caps, entry=entry, entries=[entry])
        assert "(../pressroom/SKILL.md#coordinated-work)" in narrow
        yield host, _flat(narrow + umbrella)


def test_every_skill_comes_back_for_later_work_and_speaks_of_the_work():
    for host, text in _skills():
        assert "This skill holds for the rest of the conversation" in text, host
        assert "a part of a larger task you are doing" in text and "invoke this skill again" in text, host
        # Live run of 2026-11-27: a follow-up that ran the launcher without invoking the skill again was
        # denied, because a skill pre-approves its calls only in the turn that invokes it.
        assert "The invocation is what lets the host run its launcher calls" in text, host
        assert "Speak to the user about the work" in text, host
        assert "without announcing or recapping them" in text, host


def test_work_the_user_asked_for_is_confirmed_in_the_classification_call():
    # One call fewer per plan: `plan --classification FILE --confirm` returns the first step
    # (the mechanics are tested in test_audit_p1); approval is asked only when the user asked for a proposal.
    for host, text in _skills():
        assert "add `--confirm` to that same call" in text, host
        assert "If `confirm` (the call had no `--confirm`)" in text, host
        assert "obtain one-line approval unless already authorized" not in text, host


def test_the_umbrella_description_says_when_to_use_it_inside_a_larger_task():
    caps = parse_capabilities(FIXTURE / "capabilities")
    text = _skill({**PLUGIN, "description": "Use when " + "writing stories, " * 80}, "claude-code",
                  capabilities=caps)
    line = next(ln for ln in text.split("---", 2)[1].splitlines() if ln.startswith("description:"))
    description = line.split(": ", 1)[1].strip('"')
    assert len(description) <= 1024
    assert description.endswith("Use Pressroom also when this work comes up inside a "
                                "larger task.")


def test_the_first_call_names_every_area_the_result_needs():
    caps = parse_capabilities(FIXTURE / "capabilities")
    entries = json.loads((FIXTURE / "entries.json").read_text(encoding="utf-8"))["entries"]
    for host in ("claude-code", "codex", "pi", "opencode", "hermes"):
        entry = _flat(_skill(PLUGIN, host, capabilities=caps, entry=entries[0], entries=entries))
        assert "Include `pressroom-stories` and every other area the result needs in `--focus`" in entry, host
        umbrella = _flat(_skill(PLUGIN, host, capabilities=caps, entries=entries))
        assert "--focus <pressroom- skill>[,<another pressroom- skill>…]" in umbrella, host
        assert "When none of them fits, run it with `--brief`" in umbrella, host
        # a package without entries keeps the index
        alone = _flat(_skill(PLUGIN, host, capabilities=caps))
        assert "plan --compact --brief --task" in alone and "Decide which areas" not in alone, host


def test_an_entry_name_in_focus_stands_for_its_capabilities():
    catalog = [{"id": name, "role": "r-" + name, "when": "—", "after": [], "outputs": ["o-" + name],
                "reads": ["o-a"] if name == "d" else [],
                "intents": [{"id": "i." + name, "description": "d " + name, "excludes": ["x"]}]} for name in "abcd"]
    entries = [{"name": "pkg-ab", "description": "Use when a or b.", "capabilities": ["a", "b"]},
               {"name": "pkg-cd", "description": "Use when c or d.", "capabilities": ["c", "d"]}]
    both = focused_catalog(catalog, {"pkg-ab", "c"}, entries)
    assert [e.get("id") for e in both] == ["a", "b", "c", None]
    assert both[3] == {"brief": True, "description": "Use when c or d.", "capabilities": ["d"],
                       "reads": {"d": ["o-a"]}}
    assert focused_catalog(catalog, {"pkg-ab", "pkg-cd"}, entries) == focused_catalog(catalog, set("abcd"), entries)
    with pytest.raises(ValueError, match="unknown capability or entry: pkg-zz"):
        focused_catalog(catalog, {"pkg-zz"}, entries)


def test_native_entry_links_only_independent_capabilities_and_shares_the_workflow():
    caps = parse_capabilities(FIXTURE / "capabilities")
    entries = json.loads((FIXTURE / "entries.json").read_text(encoding="utf-8"))["entries"]
    text = _skill(PLUGIN, "codex", caps, entry=entries[0], entries=entries)
    assert "(../pressroom/capabilities/series-concept.md)" in text
    assert "(../pressroom/capabilities/story-brief.md)" not in text  # resumable
    assert "(../pressroom/capabilities/newsletter-edition.md)" not in text  # conditional prerequisite
    assert "(../pressroom/SKILL.md" in text
    assert "--classification-json" not in text
    alone = _skill(PLUGIN, "codex", caps)
    assert "(capabilities/fact-check.md)" in alone
    assert "(capabilities/scroll-build-css.md)" not in alone  # stack constraint
    next(c for c in caps if c.id == "series-concept").after = ["fact-check"]
    assert "(capabilities/series-concept.md)" not in _skill(PLUGIN, "codex", caps)


def test_brief_groups_surface_cross_entry_producers_and_consumers_from_fixture():
    from mukade.core import parse_router
    from mukade.routing import catalog_entries
    caps = {c.id: c for c in parse_capabilities(FIXTURE / "capabilities")}
    rows = parse_router(FIXTURE / "ROUTER.md")
    entries = json.loads((FIXTURE / "entries.json").read_text(encoding="utf-8"))["entries"]
    # Focusing downstream scroll surfaces upstream producer outputs (only keys actually read in the catalog).
    focused_scroll = focused_catalog(catalog_entries(rows, caps), {"pressroom-scroll"}, entries)
    stories_group = next(item for item in focused_scroll if item.get("brief") and "story-brief" in item["capabilities"])
    assert stories_group["outputs"] == {"story-brief": ["audience", "angle", "outline", "voice"]}
    assert "reads" not in stories_group
    # Focusing upstream stories surfaces downstream cross-entry consumers reading its outputs.
    focused_stories = focused_catalog(catalog_entries(rows, caps), {"pressroom-stories"}, entries)
    scroll_group = next(item for item in focused_stories if item.get("brief") and "pacing-spec" in item["capabilities"])
    assert scroll_group["reads"] == {"pacing-spec": ["angle", "outline"]}
    classify = _flat((ROOT / "prompts" / "classify.md").read_text(encoding="utf-8"))
    assert "Brief entries also list `outputs` and `reads`" in classify


def test_session_text_draws_its_boundary_with_the_capabilities_it_reaches():
    delivery = _flat((ROOT / "prompts" / "delivery.md").read_text(encoding="utf-8"))
    assert "Session text acts before any skill is chosen" in delivery
    assert "Draw that boundary in a marked line in the section" in delivery
    assert "through the discovery entry you name, also when it comes up inside a larger task" in delivery
    assert "is not a rule for how much of a capability's work the result gets" in delivery
    review = _flat((ROOT / "prompts" / "review.md").read_text(encoding="utf-8"))
    assert "**Session text against capabilities.**" in review and "that is a finding" in review


def test_the_mukade_system_section_is_written_from_the_package_data():
    # Owner, 2026-11-27: "ogni plugin o mukade comunque dovrebbero iniettare automaticamente anche una parte di
    # system prompt per guidare bene l'uso. Chiamato mukade system".
    from mukade.system_section import injected_text, system_section
    caps = parse_capabilities(FIXTURE / "capabilities")
    entries = json.loads((FIXTURE / "entries.json").read_text(encoding="utf-8"))["entries"]
    plugin = {**PLUGIN, "replaces": ["story-skill"]}
    text = system_section(plugin, caps, entries)
    assert text.startswith("# Mukade system: Pressroom\n")
    for entry in entries:                                   # every skill is named, with what it covers
        assert f"- `{entry['name']}`: " in text
    assert "- `pressroom`: the whole catalog" in text
    titles = {cap.id: next(ln[2:].strip() for ln in cap.body.splitlines() if ln.startswith("# ")) for cap in caps}
    assert all(title in text for title in titles.values())  # the capabilities' own titles, nothing invented
    flat = _flat(text)
    assert "when it comes up inside a larger task, and for each later change to it" in flat
    assert "Skip invocation only for a trivial, self-contained edit whose exact change the user already specified" in flat
    assert "name every one of these skills the result needs" in flat
    assert "not about skills, plans or steps" in flat
    assert "Do not invoke a skill or plugin that Pressroom absorbs" in flat
    alone = system_section(PLUGIN, caps, None)              # no entries: the one skill lists its capabilities
    assert "- `pressroom`: " in alone and "first call" not in alone and "absorbs" not in alone.split("\n\n", 2)[2]
    assert system_section(PLUGIN, [], entries) == ""        # a policy-only package has no skill to invoke
    assert injected_text("Rules.", PLUGIN, caps, entries) == system_section(PLUGIN, caps, entries) + "\nRules."
    assert injected_text("Rules.", PLUGIN, [], None) == "Rules."


def test_claude_code_skills_preapprove_powershell_alongside_bash():
    caps = parse_capabilities(FIXTURE / "capabilities")
    entries = json.loads((FIXTURE / "entries.json").read_text(encoding="utf-8"))["entries"]
    for entry in (None, entries[0]):
        front = _skill(PLUGIN, "claude-code", capabilities=caps, entry=entry,
                       entries=entries).split("---", 2)[1]
        line = next(ln for ln in front.splitlines() if ln.startswith("allowed-tools:"))
        assert "Bash(python ${CLAUDE_PLUGIN_ROOT}/skills/pressroom/mukade.py *)" in line
        assert 'Bash(python "${CLAUDE_PLUGIN_ROOT}/skills/pressroom/mukade.py" *)' in line
        assert "PowerShell(python ${CLAUDE_PLUGIN_ROOT}/skills/pressroom/mukade.py *)" in line
        assert 'PowerShell(python "${CLAUDE_PLUGIN_ROOT}/skills/pressroom/mukade.py" *)' in line


def test_guide_and_project_info_expose_the_full_composed_system_prompt(tmp_path):
    from mukade import guide
    from mukade.system_section import injected_text
    manifest = json.loads((FIXTURE / "sources.json").read_text(encoding="utf-8"))
    caps = parse_capabilities(FIXTURE / "capabilities")
    entries = json.loads((FIXTURE / "entries.json").read_text(encoding="utf-8"))["entries"]
    delivery = json.loads((FIXTURE / "delivery.json").read_text(encoding="utf-8"))
    expected = injected_text(delivery.get("always_on", ""), manifest["plugin"], caps, entries)
    data = guide.guide_data(FIXTURE, manifest["plugin"], manifest["sources"], packaged=False)
    assert data["system_prompt"] == expected
    assert data["system_prompt"].startswith("# Mukade system: ")
    # Copy fixture to a scratch dir to write GUIDE.html and verify both Mukade system and declared session text appear.
    import shutil
    scratch = tmp_path / "pkg"
    shutil.copytree(FIXTURE, scratch)
    shutil.copytree(ROOT / "prompts", scratch / "prompts")
    html = guide.write_release_guide(scratch, manifest["plugin"], manifest["sources"]).read_text(encoding="utf-8")
    assert "# Mukade system: " in html
    assert f"{len(expected)} characters, paid by every session" in html
    if delivery.get("always_on"):
        assert delivery["always_on"].splitlines()[0] in html
