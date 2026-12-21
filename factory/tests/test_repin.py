"""A pin moves without an AI only when nothing the intake read changed and nothing new was added (owner, 2026-11-29)."""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

import pytest

from mukade.repin import repin

ROOT = Path(__file__).resolve().parents[1]
MIT = (ROOT / "LICENSE").read_text(encoding="utf-8")


def git(repo: Path, *args: str) -> str:
    return subprocess.run(["git", "-C", str(repo), *args], check=True, capture_output=True, text=True).stdout.strip()


def commit(repo: Path, files: dict[str, str], message: str) -> str:
    for name, text in files.items():
        path = repo / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    git(repo, "add", "--all")
    git(repo, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", message)
    return git(repo, "rev-parse", "HEAD")


@pytest.fixture
def upstream(tmp_path: Path) -> tuple[Path, str]:
    repo = tmp_path / "upstream"
    repo.mkdir()
    git(repo, "init", "-q", "-b", "main")
    first = commit(repo, {"LICENSE": MIT, "skills/a/SKILL.md": "# A\n", "skills/a/notes.md": "notes\n",
                          "docs/readme.md": "docs\n"}, "first")
    return repo, first


def package(tmp_path: Path, repo: Path, pinned: str, *, pin: str = "head", release: str | None = None,
            delivery: dict | None = None) -> Path:
    folder = tmp_path / "package"
    (folder / "capabilities").mkdir(parents=True)
    src = {"id": "demo", "repo_path": str(repo), "commit": pinned, "pin": pin, "license": "MIT",
           "selected_paths": ["skills/a/SKILL.md", "LICENSE"], "excluded_paths": ["docs/**"]}
    if release:
        src["release"] = release
    (folder / "sources.json").write_text(json.dumps({"plugin": {"slug": "demo"}, "sources": [src]}, indent=2), encoding="utf-8")
    (folder / "capabilities" / "a.md").write_text(f"## Sources\n\n- Source: demo@{pinned[:8]} ({release or 'head'})\n", encoding="utf-8")
    (folder / "ROUTER.md").write_text(f"Pinned demo at {pinned}.\n", encoding="utf-8")
    if delivery is not None:
        (folder / "delivery.json").write_text(json.dumps(delivery), encoding="utf-8")
    return folder / "sources.json"


def pinned(manifest: Path) -> dict:
    return json.loads(manifest.read_text(encoding="utf-8"))["sources"][0]


def test_a_pin_whose_read_files_are_the_same_moves_and_its_references_follow(tmp_path, upstream):
    repo, first = upstream
    second = commit(repo, {"skills/a/notes.md": "other notes\n", "docs/new.md": "excluded folder\n"}, "unread changes")
    manifest = package(tmp_path, repo, first)
    row = repin(manifest, "demo")
    assert row["status"] == "moved", row["reasons"]
    assert pinned(manifest)["commit"] == second
    cap = (manifest.parent / "capabilities" / "a.md").read_text(encoding="utf-8")
    assert f"demo@{second[:8]}" in cap and first[:8] not in cap
    assert second in (manifest.parent / "ROUTER.md").read_text(encoding="utf-8")
    assert set(row["files"]) == {"capabilities/a.md", "ROUTER.md"}


def test_a_selected_file_that_changed_is_the_ais(tmp_path, upstream):
    repo, first = upstream
    commit(repo, {"skills/a/SKILL.md": "# A, changed\n"}, "changed")
    manifest = package(tmp_path, repo, first)
    row = repin(manifest, "demo")
    assert row["status"] == "needs-ai"
    assert row["changed"] == ["skills/a/SKILL.md"]
    assert pinned(manifest)["commit"] == first


def test_a_new_file_outside_the_selection_waits_to_be_read(tmp_path, upstream):
    repo, first = upstream
    commit(repo, {"skills/b/SKILL.md": "# B\n"}, "a new skill")
    manifest = package(tmp_path, repo, first)
    row = repin(manifest, "demo")
    assert row["status"] == "needs-ai"
    assert row["added_elsewhere"] == ["skills/b/SKILL.md"]
    assert any("not read yet" in reason for reason in row["reasons"])


def test_a_dry_run_writes_nothing(tmp_path, upstream):
    repo, first = upstream
    commit(repo, {"skills/a/notes.md": "x\n"}, "unread")
    manifest = package(tmp_path, repo, first)
    before = manifest.read_bytes()
    assert repin(manifest, "demo", dry_run=True)["status"] == "movable"
    assert manifest.read_bytes() == before


def test_a_pin_at_the_upstream_is_current(tmp_path, upstream):
    repo, first = upstream
    assert repin(package(tmp_path, repo, first), "demo")["status"] == "current"


def test_a_release_pin_moves_to_the_newest_release_on_the_lines_that_name_it(tmp_path, upstream):
    repo, first = upstream
    git(repo, "tag", "v1.0.0", first)
    second = commit(repo, {"skills/a/notes.md": "x\n"}, "unread")
    git(repo, "tag", "v1.1.0", second)
    manifest = package(tmp_path, repo, first, pin="release", release="v1.0.0")
    row = repin(manifest, "demo")
    assert row["status"] == "moved" and row["release"] == "v1.1.0"
    assert pinned(manifest)["release"] == "v1.1.0" and pinned(manifest)["commit"] == second
    assert "(v1.1.0)" in (manifest.parent / "capabilities" / "a.md").read_text(encoding="utf-8")


def test_a_held_pin_moves_only_to_a_commit_that_is_named(tmp_path, upstream):
    """A held source follows nothing: with no commit named it stays, whatever its upstream did. Named, the move is
    the same comparison as any other, and the pin stays held at the new commit."""
    repo, first = upstream
    second = commit(repo, {"skills/a/notes.md": "x\n"}, "unread")
    held = package(tmp_path / "f", repo, first, pin="static")
    alone = repin(held, "demo")
    assert alone["status"] == "needs-ai" and "--to" in alone["reasons"][0] and pinned(held)["commit"] == first
    with pytest.raises(ValueError, match="name the full 40-character commit"):
        repin(held, "demo", second[:12])
    assert repin(held, "demo", second, dry_run=True)["status"] == "movable" and pinned(held)["commit"] == first
    row = repin(held, "demo", second)
    assert row["status"] == "moved", row["reasons"]
    assert (pinned(held)["pin"], pinned(held)["commit"]) == ("static", second) and "release" not in pinned(held)
    assert f"demo@{second[:8]}" in (held.parent / "capabilities" / "a.md").read_text(encoding="utf-8")

    third = commit(repo, {"skills/a/SKILL.md": "# changed\n"}, "changed")
    row = repin(held, "demo", third)
    assert row["status"] == "needs-ai" and any("selected files changed" in reason for reason in row["reasons"])
    assert pinned(held)["commit"] == second


def test_a_served_source_is_never_moved_here(tmp_path, upstream):
    repo, first = upstream
    commit(repo, {"skills/a/notes.md": "x\n"}, "unread")
    served = package(tmp_path / "s", repo, first, delivery={"mcp_servers": [{"name": "x", "source": "demo", "run": ["x"]}]})
    row = repin(served, "demo")
    assert row["status"] == "needs-ai" and any("MCP server" in reason for reason in row["reasons"])


def test_the_command_exits_2_when_the_ai_must_move_it(tmp_path, upstream):
    repo, first = upstream
    commit(repo, {"skills/a/SKILL.md": "# changed\n"}, "changed")
    manifest = package(tmp_path, repo, first)
    done = subprocess.run([sys.executable, "-m", "mukade", "repin", "--manifest", str(manifest), "demo", "--json"],
                          capture_output=True, text=True, cwd=ROOT)
    assert done.returncode == 2, done.stderr
    assert json.loads(done.stdout)["status"] == "needs-ai"


def test_another_sources_identical_tag_on_the_same_line_is_left_alone(tmp_path, upstream):
    """The session policy is one JSON line: moving one source's tag must not move another's that reads the same."""
    from mukade.repin import rewrite_references
    package = tmp_path / "pkg"
    (package / "capabilities").mkdir(parents=True)
    policy = "Sources: Demo v1.0.0, other v1.0.0 and demo again\nNext line other v1.0.0"
    (package / "delivery.json").write_text(json.dumps({"always_on": policy}), encoding="utf-8")
    rewrite_references(package, "demo", "a" * 40, "b" * 40, "v1.0.0", "v1.1.0", ["other"])
    text = json.loads((package / "delivery.json").read_text(encoding="utf-8"))["always_on"]
    assert text == "Sources: Demo v1.1.0, other v1.0.0 and demo again\nNext line other v1.0.0"


def test_a_commit_two_sources_share_moves_only_where_this_source_is_named(tmp_path):
    from mukade.repin import rewrite_references
    package = tmp_path / "pkg"
    (package / "capabilities").mkdir(parents=True)
    old, new = "c" * 40, "d" * 40
    (package / "capabilities" / "a.md").write_text(f"- Source: demo@{old[:8]}\r\n- Source: other@{old[:8]}\r\n", encoding="utf-8", newline="")
    rewrite_references(package, "demo", old, new, None, None, ["other"], shared_commit=True)
    data = (package / "capabilities" / "a.md").read_bytes()
    assert data == f"- Source: demo@{new[:8]}\r\n- Source: other@{old[:8]}\r\n".encode(), "and the CRLF line endings stay"


def test_a_moved_release_says_the_release_it_moved_from(tmp_path, upstream):
    repo, first = upstream
    git(repo, "tag", "v1.0.0", first)
    second = commit(repo, {"skills/a/notes.md": "x\n"}, "unread")
    git(repo, "tag", "v1.1.0", second)
    row = repin(package(tmp_path, repo, first, pin="release", release="v1.0.0"), "demo")
    assert (row["from_release"], row["release"]) == ("v1.0.0", "v1.1.0")
