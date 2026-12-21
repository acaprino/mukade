"""Model answers can be incomplete or wrong. Test the real CLI validators on a private package."""
import json
from pathlib import Path

import pytest

from mukade.cli import _run_agent
from routing_helpers import copy_fixture


@pytest.fixture
def project(tmp_path):
    return copy_fixture(tmp_path / "package")


def run(project, monkeypatch, *answers, step="harmonize"):
    manifest = json.loads((project / "sources.json").read_text(encoding="utf-8"))
    replies = iter(answers)

    def reply(*args):
        files = next(replies)
        return json.dumps({"files": files() if callable(files) else files})

    monkeypatch.setattr("mukade.agent._post_chat", reply)
    monkeypatch.setattr("mukade.agent.read_api_key", lambda name: "fixture")
    return _run_agent(step, None, manifest, project, "https://unused.invalid", "fixture", None, len(answers))


@pytest.mark.parametrize("filename, invalid", [
    ("entries.json", "{}"), ("eval-cases.json", '{"cases":[]}'),
    ("trigger-eval-cases.json", '{"cases":[]}'), ("guide-examples.json", '{"examples":[]}'),
])
def test_bad_answer_does_not_replace_catalog(project, monkeypatch, filename, invalid):
    path = project / filename
    original = path.read_bytes()
    assert run(project, monkeypatch, {filename: invalid, "capabilities/mistake.md": "invalid"}) == 1
    assert path.read_bytes() == original
    assert not (project / "capabilities/mistake.md").exists()
    assert run(project, monkeypatch, {filename: invalid}) == 1
    assert path.read_bytes() == original


def test_omitting_a_rejected_edit_keeps_the_original_entry(project, monkeypatch):
    entries = project / "entries.json"
    original = entries.read_bytes()
    path = project / "guide-examples.json"
    replacement = path.read_text(encoding="utf-8") + "\n"

    def retry():
        assert entries.read_bytes() == original
        return {"guide-examples.json": replacement}

    assert run(project, monkeypatch, {"entries.json": "{}"}, retry) == 0
    assert entries.read_bytes() == original
    assert path.read_text(encoding="utf-8") == replacement


def test_concurrent_edit_wins(project, monkeypatch):
    path = project / "entries.json"
    before = path.read_text(encoding="utf-8")

    def during_request():
        path.write_text(before + " ", encoding="utf-8")
        return {"entries.json": before}

    assert run(project, monkeypatch, during_request) == 1
    assert path.read_text(encoding="utf-8") == before + " "


def test_commit_failure_rolls_back_earlier_writes(project, monkeypatch):
    targets = [project / name for name in ("entries.json", "guide-examples.json")]
    before = [p.read_bytes() for p in targets]
    replace = Path.replace

    def fail_second(self, target):
        if target == targets[1]:
            raise OSError("simulated failure")
        return replace(self, target)

    monkeypatch.setattr(Path, "replace", fail_second)
    assert run(project, monkeypatch, {p.name: p.read_text(encoding="utf-8") + " " for p in targets}) == 1
    assert [p.read_bytes() for p in targets] == before


def test_empty_review_requires_a_repair(project, monkeypatch):
    assert run(project, monkeypatch, {"REVIEW.md": "  "}, {"REVIEW.md": "Findings"}, step="review") == 0
    assert (project / ".mukade/factory/review/REVIEW.md").read_text(encoding="utf-8") == "Findings"


def test_rejected_review_leaves_previous_report_intact(project, monkeypatch):
    assert run(project, monkeypatch, {"REVIEW.md": "First report"}, step="review") == 0
    assert run(project, monkeypatch, {"REVIEW.md": ""}, step="review") == 1
    assert (project / ".mukade/factory/review/REVIEW.md").read_text(encoding="utf-8") == "First report"
