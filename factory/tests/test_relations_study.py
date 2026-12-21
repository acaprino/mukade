"""Harmonization studies how the sources relate before it builds the graph (owner, 2026-11-27; ADR-0036).

"Prima deve capire a che serve, poi capire se è affiancabile o lavorare in sinergia con altro."

The factory's prompts state the rule. That an AI applies it is not proved here.
"""
import json
from pathlib import Path

from mukade.sources import parse_capabilities

ROOT = Path(__file__).resolve().parent.parent
KINDS = ("symmetric", "complementary", "subordinate", "dependent", "beside")


def _prompt(name):
    return " ".join((ROOT / "prompts" / name).read_text(encoding="utf-8").split())


def test_intake_ends_with_a_relations_report():
    text = _prompt("intake.md")
    assert "End the intake with a relations report" in text
    assert all(kind in text for kind in KINDS)
    assert "the order, where both act in one task" in text
    assert "`- Relations:`" in text and "Show the whole report to the owner" in text


def test_the_harmonizer_studies_every_pair_and_decides_each_relation():
    text = _prompt("harmonizer.md")
    assert "Read every pair of sources, in both directions, on every harmonization" in text
    # the case that was missed: an alternative for the whole that also supplies a part
    assert "does not end the study" in text
    assert "Every relation you find gets a decision" in text
    # a link never alters a source (ADR-0017), never a second producer, one body per step
    assert "never changes a rule, number, condition or limit of either source" in text
    assert "never makes a second producer of an output" in text
    assert "A source that works alone after the study is a finding" in text


def test_the_review_re_examines_the_study():
    text = _prompt("review.md")
    assert "`- Relations:`" in text and "every pair of sources was judged" in text
    assert "nothing else uses or meets is a finding" in text


def test_harmonizer_and_review_require_nearest_neighbor_contrast_and_uniform_entries():
    harmonizer = _prompt("harmonizer.md")
    review = _prompt("review.md")
    assert "closest confusable neighbor" in harmonizer
    assert "uniform description pattern" in harmonizer
    assert "confusable neighbor capabilities and intents" in harmonizer
    assert "**Contrastive boundaries and uniform discovery.**" in review
    fixture = ROOT / "tests" / "fixtures" / "package"
    entries = json.loads((fixture / "entries.json").read_text(encoding="utf-8"))["entries"]
    assert all(e["description"].startswith("Use when ") and " Not for " in e["description"] for e in entries)
    cases = {c["id"] for c in json.loads((fixture / "eval-cases.json").read_text(encoding="utf-8"))["cases"]}
    assert {"series-not-single-story", "edit-not-fact-check", "pacing-only-no-code", "css-only-scroll"} <= cases


def test_intake_and_review_enforce_body_to_metadata_fidelity_compactness_and_output_shapes():
    intake = _prompt("intake.md")
    review = _prompt("review.md")
    assert "1–2 concise sentences" in intake
    assert "every distinct user-visible operation" in intake
    assert "minimal JSON shape or fields for each declared output key" in intake
    assert "**Body-to-metadata fidelity and output shapes.**" in review
    fixture = ROOT / "tests" / "fixtures" / "package"
    caps = {c.id: c for c in parse_capabilities(fixture / "capabilities")}
    editing = next(i for i in caps["manuscript-files"].intents if i["id"] == "files.editing")
    assert "name or place" in editing["description"]
    for cap in caps.values():
        handoff = cap.body.split("## Output handoff", 1)[1].split("## Checks", 1)[0]
        assert all(f"`{out}`" in handoff for out in cap.outputs), cap.id
    cases = {c["id"] for c in json.loads((fixture / "eval-cases.json").read_text(encoding="utf-8"))["cases"]}
    assert "rename-manuscript-only" in cases


def test_harmonizer_and_review_require_conditional_branches_and_explicit_steps_in_merges():
    harmonizer = _prompt("harmonizer.md")
    review = _prompt("review.md")
    assert "never average, blend or generalize" in harmonizer
    assert "explicit `when <condition> →" in harmonizer
    assert "implicit glue steps" in harmonizer
    assert "**Merged capabilities and explicit steps.**" in review
    fixture = ROOT / "tests" / "fixtures" / "package"
    caps = {c.id: c for c in parse_capabilities(fixture / "capabilities")}
    body = " ".join(caps["newsletter-edition"].body.split())
    assert "When `angle` is recorded or supplied for one new story" in body
    assert "When writing a digest of already-published stories" in body
    cases = {c["id"] for c in json.loads((fixture / "eval-cases.json").read_text(encoding="utf-8"))["cases"]}
    assert "fact-check-then-edit" in cases
