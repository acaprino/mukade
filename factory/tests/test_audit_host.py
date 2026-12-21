"""Fixes for frictions measured in the first live Claude Code host test (2026-11-11).

p4 showed: the classification-required output (29.4 KB) was persisted to a file by the
host, and a multi-line heredoc carrying the classification did not match the
`Bash(python *)` allow rule (newlines split commands). Decisions below are fixtures.
"""
import json
import shutil
import subprocess
import sys
from pathlib import Path

from mukade import build_release
from mukade.runtime import Coordinator
from routing_helpers import FIXTURE, copy_delivery, copy_prompts, response

ROOT = Path(__file__).resolve().parent.parent
# Claude Code 2.1.322 persisted p4's 29.4 KB plan output to a file instead of showing it inline.
# The exact host threshold is not documented; this bound keeps a wide margin under it, and the
# live reruns recorded in docs/verification/ are the real check. It applies to the focused view:
# the full catalog grows with every absorbed source (26 KB at 18 capabilities). The fixture package
# is small, so the bound means something only at the size of a real package, which asserts it itself.
INLINE_LIMIT = 20000


def packaged(tmp_path, source=FIXTURE):
    """A package as a host holds it: catalog, entries, delivery, the runtime and its one-file launcher."""
    pkg = tmp_path / "pkg"
    pkg.mkdir()
    shutil.copytree(source / "capabilities", pkg / "capabilities")
    for name in ("ROUTER.md", "sources.json", "entries.json"):
        shutil.copy2(source / name, pkg / name)
    copy_prompts(pkg)
    copy_delivery(pkg, source)
    shutil.copytree(ROOT / "mukade", pkg / "mukade", ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
    (pkg / "mukade.py").write_text(
        "from pathlib import Path\nimport sys\npackage = Path(__file__).resolve().parent\n"
        "sys.path.insert(0, str(package))\nfrom mukade.runtime import runtime_main\n"
        "raise SystemExit(runtime_main(['--package', str(package), *sys.argv[1:]]))\n", encoding="utf-8")
    return pkg


def run(pkg, consumer, *args):
    done = subprocess.run([sys.executable, str(pkg / "mukade.py"), *args, "--project", str(consumer)],
                          capture_output=True, text=True, encoding="utf-8")
    assert done.returncode == 0, done.stderr
    return done.stdout


def test_compact_plan_fits_inline_and_keeps_what_the_ai_needs(tmp_path):
    pkg = packaged(tmp_path)
    consumer = tmp_path / "consumer"
    consumer.mkdir()
    task = "Scrivi l'edizione della newsletter su una storia nuova. Non abbiamo ancora un taglio."
    full = run(pkg, consumer, "plan", "--compact", "--task", task)
    # The full catalog grows with every source; the focused view is what a host skill asks for.
    out = run(pkg, consumer, "plan", "--compact", "--focus", "story-brief,series-concept,newsletter-edition", "--task", task)
    assert len(out.encode("utf-8")) < INLINE_LIMIT < 30000, len(out.encode("utf-8"))
    brief_all = run(pkg, consumer, "plan", "--compact", "--brief", "--task", task)
    assert len(brief_all.encode("utf-8")) < len(out.encode("utf-8")) < len(full.encode("utf-8"))
    data = json.loads(out)
    assert json.loads(full)["context"] == data["context"] == json.loads(brief_all)["context"]
    assert data["mode"] == "classification-required"
    assert data["context"]["task"] == task
    assert len(data["context"]["catalog_digest"]) == 64
    assert len(data["instructions"]) < 800 and "prompts/classify.md" in data["instructions"]
    assert not Path(data["state_dir"]).is_relative_to(consumer)
    entries = {e["id"]: e for e in json.loads(full)["catalog"]}
    assert len(entries) == 8
    in_focus = ("story-brief", "series-concept", "newsletter-edition")
    full_part = {e["id"]: e for e in data["catalog"] if "id" in e}
    assert set(full_part) == set(in_focus)
    for name in in_focus:
        assert full_part[name] == entries[name]              # focused entries are complete
    # The rest is indexed by discovery entry (2026-11-14): the per-capability index grew by ~540 bytes
    # with every capability and crossed the bound at 34. Entries are what the harmonizing AI authored.
    authored = {e["description"]: e for e in
                json.loads((FIXTURE / "entries.json").read_text(encoding="utf-8"))["entries"]}
    groups = [e for e in data["catalog"] if "id" not in e]
    listed = [cap for group in groups for cap in group["capabilities"]]
    assert set(listed) | set(in_focus) == set(entries)       # nothing is hidden from the classifier
    assert not set(listed) & set(in_focus) and len(listed) == len(set(listed))
    assert len(groups) == len(authored) - 1                  # the entry wholly in focus leaves nothing to index
    read_keys = {k for e in entries.values() for k in e.get("reads", [])}
    focused_outputs = {k for cid in in_focus for k in entries[cid].get("outputs", [])}
    for group in groups:
        source = authored[group["description"]]
        # Live run of 2026-11-14: a group that carried its entry's skill name was read as "another skill's
        # work" and left out of the plan. A group is part of this catalog and names no skill.
        assert group["brief"] is True and "name" not in group
        assert {"brief", "description", "capabilities", "absorbs"} <= set(group) <= {
            "brief", "description", "capabilities", "absorbs", "outputs", "reads"
        }
        assert group.get("outputs", {}) == {
            c: used
            for c in group["capabilities"]
            if (used := [k for k in entries[c].get("outputs", []) if k in read_keys])
        }
        assert group.get("reads", {}) == {
            c: matched
            for c in group["capabilities"]
            if (matched := [k for k in entries[c].get("reads", []) if k in focused_outputs])
        }
        assert group["absorbs"] == source["absorbs"] and "pressroom-" not in json.dumps(group["capabilities"])
        assert group["capabilities"] == [cap for cap in source["capabilities"] if cap not in in_focus]
    index = json.loads(brief_all)["catalog"]
    assert all(e["brief"] is True and "id" not in e for e in index) and len(index) == len(authored)
    assert {cap for group in index for cap in group["capabilities"]} == set(entries)
    assert "--focus" in data["instructions"] and "brief" in data["instructions"]
    assert "whole request" in data["instructions"]
    bad = subprocess.run([sys.executable, str(pkg / "mukade.py"), "plan", "--compact", "--focus", "ghost", "--task", task,
                          "--project", str(consumer)], capture_output=True, text=True, encoding="utf-8")
    assert bad.returncode == 1 and "ghost" in bad.stderr
    for entry in entries.values():
        assert entry["intents"] and entry["role"] and "outputs" in entry
        for key in ("after", "conflicts", "hooks", "reads", "needs"):
            assert entry.get(key, ["x"]) != [], (entry["id"], key)
        assert entry.get("when") != "—"
    assert entries["newsletter-edition"]["needs"][0]["capability"] == "story-brief"
    assert entries["scroll-build-gsap"]["when"] == "stack:gsap"
    assert entries["scroll-build-css"]["conflicts"] == ["scroll-build-gsap"]
    assert not (consumer / ".pressroom").exists()  # still writes nothing

    decision = response(data, ["story-brief", "newsletter-edition"])
    nxt = json.loads(run(pkg, consumer, "plan", "--task", task, "--classification-json", json.dumps(decision)))
    assert nxt == {"mode": "confirm", "task": task, "plan": ["story-brief", "newsletter-edition"]}
    assert not (consumer / ".pressroom").exists()


def test_python_api_still_returns_the_full_catalog_and_prompt(tmp_path):
    pkg = packaged(tmp_path)
    full = Coordinator(pkg, tmp_path / "consumer").propose("Converti capitolo.docx in PDF", set())
    assert "semantic decision" in full["instructions"]
    assert any(entry["hooks"] == [] for entry in full["catalog"])


def test_first_write_keeps_state_outside_project(tmp_path):
    pkg = packaged(tmp_path)
    consumer = tmp_path / "consumer"
    c = Coordinator(pkg, consumer)
    task = "Check the facts of the draft and convert it"
    req = c.propose(task, set())
    route = response(req, ["fact-check", "manuscript-files"])
    plan = c.propose(task, set(), classification=route)["plan"]
    c.confirm(task, plan)
    assert not (consumer / ".pressroom").exists()


def test_skill_shares_rules_uses_one_line_calls_and_preapproves_them_on_claude_code(portable_project, tmp_path):
    release = build_release(portable_project / "sources.json", portable_project, tmp_path / "out")
    classify = (release / "prompts" / "classify.md").read_text(encoding="utf-8")
    for host in ("claude-code", "codex", "pi", "opencode", "hermes"):
        text = (release / "adapters" / host / "skills" / "mukade" / "SKILL.md").read_text(encoding="utf-8")
        front, body = text.split("---", 2)[1], text.split("---", 2)[2]
        assert "`prompts/classify.md`" in body and "catalog_digest" in body
        assert "Copied from `prompts/classify.md`" not in body
        assert (release / "adapters" / host / "skills" / "mukade" / "prompts" / "classify.md").is_file()
        assert "plan --compact --brief" in body          # the umbrella starts from the index
        assert "--focus <ids>" in body and "marked `brief`" in body
        assert "The plan covers the whole request" in " ".join(body.split())
        assert "Work in the current checkout." in body
        assert "Reuse its dependencies and valid build outputs" in body
        assert ".mukade/classification.json" not in body
        assert "coordinate" in body and "--classification-json" in body
        # The compact skill plus the tool calls and next-call arguments of the live host fixes (2026-12-03).
        assert len(text.splitlines()) <= 100
        if host == "claude-code":
            line = next(ln for ln in front.splitlines() if ln.startswith("allowed-tools:"))
            assert "Bash(python ${CLAUDE_PLUGIN_ROOT}/skills/mukade/mukade.py *)" in line
            # Live run of 2026-11-14: the host quoted the launcher path and the unquoted rule denied the call.
            assert 'Bash(python "${CLAUDE_PLUGIN_ROOT}/skills/mukade/mukade.py" *)' in line
            # Live run of 2026-11-27 on Windows: Claude Code can invoke the launcher via PowerShell as well as Bash.
            assert "PowerShell(python ${CLAUDE_PLUGIN_ROOT}/skills/mukade/mukade.py *)" in line
            assert 'PowerShell(python "${CLAUDE_PLUGIN_ROOT}/skills/mukade/mukade.py" *)' in line
            # Owner, 2026-11-14: a step opens its packaged originals without a permission prompt.
            assert "Read(${CLAUDE_PLUGIN_ROOT}/**)" in line and "Read(/${CLAUDE_PLUGIN_ROOT}/**)" in line
            assert "Edit(./.mukade/**)" not in line
        else:
            assert "allowed-tools" not in front
    assert len(classify) > 1000


def test_index_without_entries_or_for_a_capability_no_entry_lists_stays_per_capability():
    from mukade.runtime import focused_catalog
    catalog = [{"id": name, "role": "r-" + name, "when": "—", "after": [], "outputs": ["o-" + name],
                "reads": ["o-a"] if name == "c" else [],
                "intents": [{"id": "i." + name, "description": "d " + name, "excludes": ["x"]}]} for name in "abc"]
    line = {"id": "c", "role": "r-c", "brief": True, "outputs": ["o-c"], "reads": ["o-a"],
            "intents": [{"id": "i.c", "description": "d c"}]}
    # A package that declares no discovery entries keeps the index of ADR-0015.
    plain = focused_catalog(catalog, {"a"})
    assert [e["id"] for e in plain] == ["a", "b", "c"] and plain[2] == line and "brief" not in plain[0]
    # With entries, a capability outside the focus that no entry lists is still shown, never dropped.
    entries = [{"name": "pkg-ab", "description": "Use when a or b.", "capabilities": ["a", "b"]}]
    mixed = focused_catalog(catalog, {"a"}, entries)
    assert mixed[0]["id"] == "a" and mixed[-1] == line
    assert mixed[1] == {"brief": True, "description": "Use when a or b.", "capabilities": ["b"]}
