"""Move one source's pin without an AI, when nothing the intake read has changed (owner, 2026-11-29).

Owner, on a project that could not be rebuilt because two inputs pinned to their upstream's latest commit had
moved ("fixa tutto", after being asked whether Mukade may move a pin by itself when the selected files, LICENSE and
NOTICE are identical): a pin moves mechanically when the new commit holds byte for byte the files the intake read
(every selected file, the license file and the NOTICE beside it) and adds no file anywhere else in the repository.
Then nothing the AI judged has changed, and nothing new waits to be judged: the move is bookkeeping. Anything
else (a selected file that differs, appears or disappears, a new file outside the selection, a source whose MCP
server was judged on its commit) is the AI's re-pin procedure (AGENTS.md, "Adding or re-pinning a source"), and
this module says why, without deciding anything about what the difference means.

Owner, 2026-12-04, once a source without releases is held at a reviewed commit (ADR-0009, amendment): a held source
moves the same way, to a commit that is named. With no commit named it stays where it is, since it follows nothing.

Python compares Git object ids and rewrites the pin. Where the package names the old commit (a capability's
`## Sources` line, the router's record, a line of the session policy) the old commit, or a prefix of it of seven
characters or more, becomes the new one at the same length. A release tag, and a commit another source is pinned
to as well, are replaced only right after a mention of the source, before the next source or the end of the line
(an escaped newline in JSON): another source's identical tag is never touched. Nothing else is rewritten, and the
line endings of a file stay as they were.
"""
from __future__ import annotations

import json
import re
import tempfile
from pathlib import Path
from typing import Any, Callable

from .baseline import _newest_stable, _remote, _tags
from .core import COMMIT_PATTERN
from .sources import _covers, _git, _matches, license_evidence, license_files, license_undeclared, pin_mode

# The files of a package that may name a pinned commit: the capabilities, the router and the delivery document.
_TEXT_FILES = ("ROUTER.md", "delivery.json")
_MAX_LISTED = 20


def _tree(repo: Path, commit: str) -> dict[str, str]:
    """Every regular file at `commit` with its blob id (submodules are other repositories: left out)."""
    found: dict[str, str] = {}
    for item in _git(repo, "ls-tree", "-r", "-z", commit).split(b"\0"):
        if not item:
            continue
        meta, name = item.split(b"\t", 1)
        mode, kind, obj = meta.decode("ascii").split()
        if kind == "blob":
            found[name.decode("utf-8")] = f"{mode}:{obj}"
    return found


def _target(src: dict[str, Any], base_dir: Path, to: str | None) -> tuple[str, str | None]:
    """The commit (and, for a release pin, the tag) the pin moves to: `to`, else the newest one upstream."""
    mode, tag = pin_mode(src)
    if mode == "static":
        if not to or not re.fullmatch(r"[0-9a-f]{40}", to):
            raise ValueError(f"{src['id']} is held at a reviewed commit: name the full 40-character commit to move it to")
        return to, None
    remote = _remote(src, base_dir)
    if mode == "head":
        if to:
            if not re.fullmatch(r"[0-9a-f]{40}", to):
                raise ValueError(f"{src['id']} follows its upstream's latest commit: name a full 40-character commit, or nothing")
            return to, None
        listing = _git(base_dir, "ls-remote", "--", remote, "HEAD").decode("utf-8", "replace").split()
        if not listing:
            raise ValueError(f"the upstream of {src['id']} reports no HEAD")
        return listing[0], None
    tags = _tags(_git(base_dir, "ls-remote", "--tags", "--", remote).decode("utf-8", "replace"))
    name = to or _newest_stable(tags, tag or "")
    if not name or name not in tags:
        raise ValueError(f"release {to or 'newer than ' + str(tag)} not found upstream of {src['id']}")
    return tags[name], name


def _served(document: dict[str, Any] | None, source_id: str) -> bool:
    """Whether the source ships an MCP server or a package-server child: its tools were judged on its commit."""
    if not isinstance(document, dict):
        return False
    servers = document.get("mcp_servers") or []
    return any(isinstance(s, dict) and s.get("source") == source_id for s in servers)


def compare(src: dict[str, Any], base_dir: Path, new_commit: str) -> dict[str, Any]:
    """What differs, between the pinned commit and `new_commit`, in what the intake read and around it."""
    old_commit = src.get("commit")
    if not isinstance(old_commit, str) or not COMMIT_PATTERN.fullmatch(old_commit):
        raise ValueError("commit must be a 40-character hexadecimal SHA")
    if not isinstance(new_commit, str) or not COMMIT_PATTERN.fullmatch(new_commit):
        raise ValueError("target commit must be a 40-character hexadecimal SHA")
    remote = _remote(src, base_dir)
    selected = [p for p in src.get("selected_paths", []) if isinstance(p, str)]
    excluded = [p for p in src.get("excluded_paths", []) if isinstance(p, str)]
    license_path, notice_path = license_files(src)
    with tempfile.TemporaryDirectory(prefix="mukade-repin-") as temp:
        repo = Path(temp)
        _git(repo, "init", "--bare", "-q")
        # Trees only: object ids are compared, contents never read. Git takes a filter only from a promisor remote.
        _git(repo, "remote", "add", "--", "origin", remote)
        _git(repo, "config", "remote.origin.promisor", "true")
        _git(repo, "config", "remote.origin.partialclonefilter", "blob:none")
        for commit in (old_commit, new_commit):
            _git(repo, "fetch", "--no-tags", "--depth=1", "--filter=blob:none", "--", "origin", commit, timeout=180)
        old, new = _tree(repo, old_commit), _tree(repo, new_commit)

    def read(tree: dict[str, str]) -> dict[str, str]:
        names = {n for n in tree if any(_covers(n, p) for p in selected)} | {license_path, notice_path}
        if license_undeclared(src):
            names.update(license_evidence(tree, selected))
        return {n: tree[n] for n in names if n in tree}

    before, after = read(old), read(new)
    changed = sorted(n for n in before.keys() & after.keys() if before[n] != after[n])
    appeared = sorted(after.keys() - before.keys())
    vanished = sorted(before.keys() - after.keys())
    # A new file under an excluded path was judged with its folder at intake; any other new file was never read.
    added_elsewhere = sorted(n for n in new.keys() - old.keys()
                             if n not in after and not any(_matches(n, p) or _covers(n, p) for p in excluded))
    return {"changed": changed, "appeared": appeared, "vanished": vanished, "added_elsewhere": added_elsewhere}


def _listed(names: list[str]) -> str:
    shown = ", ".join(names[:_MAX_LISTED])
    return shown + (f" and {len(names) - _MAX_LISTED} more" if len(names) > _MAX_LISTED else "")


def _replace_commit(text: str, old: str, new: str) -> str:
    """Every spelling of `old` of seven characters or more becomes `new` at the same length."""
    def swap(match: re.Match[str]) -> str:
        found = match.group(0)
        return new[: len(found)] if old.startswith(found) else found
    return re.sub(rf"(?<![0-9a-f]){old[:7]}[0-9a-f]{{0,33}}(?![0-9a-f])", swap, text)


_SPAN = 200          # how far after a mention of the source its pin is looked for


def _mentions(text: str, name: str) -> re.Pattern[str]:
    return re.compile(rf"(?<![\w-]){re.escape(name)}(?![\w-])", re.IGNORECASE)


def _in_spans(text: str, source_id: str, others: list[str], replace: Callable[[str], str]) -> str:
    """`replace` applied to the stretch after each mention of `source_id`: up to the next mention of another source,
    the end of the line (or an escaped newline, in JSON) and at most `_SPAN` characters."""
    other = [_mentions(text, name) for name in others if name != source_id]
    out, at = [], 0
    for found in _mentions(text, source_id).finditer(text):
        if found.start() < at:
            continue
        start, end = found.end(), min(len(text), found.end() + _SPAN)
        for stop in ("\n", "\\n"):
            cut = text.find(stop, start, end)
            end = cut if cut != -1 else end
        for pattern in other:
            hit = pattern.search(text, start, end)
            end = hit.start() if hit else end
        out += [text[at:start], replace(text[start:end])]
        at = end
    out.append(text[at:])
    return "".join(out)


def _replace_tag(text: str, source_id: str, old_tag: str, new_tag: str, others: list[str] | None = None) -> str:
    """The release tag, where it follows a mention of the source (`_in_spans`), first one in each span."""
    tag = re.compile(rf"(?<![\w.]){re.escape(old_tag)}(?![\w])")
    return _in_spans(text, source_id, others or [], lambda span: tag.sub(new_tag, span, count=1))


def rewrite_references(package: Path, source_id: str, old_commit: str, new_commit: str,
                       old_tag: str | None, new_tag: str | None, others: list[str] | None = None,
                       shared_commit: bool = False) -> list[str]:
    """Rewrite where the package names the old pin; returns the files changed, relative to `package`.

    `others` are the package's other source ids; `shared_commit` says another source is pinned to the same commit,
    whose mentions then stay as they are (the commit is rewritten only after a mention of this source).
    """
    others = others or []
    files = sorted((package / "capabilities").glob("*.md")) if (package / "capabilities").is_dir() else []
    files += [package / name for name in _TEXT_FILES if (package / name).is_file()]
    touched = []
    for path in files:
        with open(path, encoding="utf-8", newline="") as handle:     # the line endings as they are
            text = handle.read()
        if shared_commit:
            updated = _in_spans(text, source_id, others, lambda span: _replace_commit(span, old_commit, new_commit))
        else:
            updated = _replace_commit(text, old_commit, new_commit)
        if old_tag and new_tag and old_tag != new_tag:
            updated = _replace_tag(updated, source_id, old_tag, new_tag, others)
        if updated != text:
            with open(path, "w", encoding="utf-8", newline="") as handle:
                handle.write(updated)
            touched.append(path.relative_to(package).as_posix())
    return touched


def repin(manifest_path: Path, source_id: str, to: str | None = None, *, dry_run: bool = False) -> dict[str, Any]:
    """Move the pin of `source_id` to `to` (or the newest commit or release upstream) when it is mechanical.

    Returns `{id, status, pin, from, from_release, to, release, reasons, changed, appeared, vanished,
    added_elsewhere, files}`:
    `status` is `current` (already there), `moved` (rewritten; with `dry_run`, `movable`) or `needs-ai`, with the
    reasons in words. The manifest and the package files are written only for `moved`.
    """
    manifest_path = Path(manifest_path)
    package = manifest_path.parent
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    sources = manifest.get("sources") if isinstance(manifest, dict) else None
    src = next((s for s in sources or [] if isinstance(s, dict) and s.get("id") == source_id), None)
    if src is None:
        raise ValueError(f"the package has no input {source_id}")
    mode, tag = pin_mode(src)
    row: dict[str, Any] = {"id": source_id, "pin": mode, "from": src.get("commit"), "from_release": tag,
                           "to": None, "release": tag,
                           "status": "needs-ai", "reasons": [], "changed": [], "appeared": [], "vanished": [],
                           "added_elsewhere": [], "files": []}
    if mode == "static" and not to:
        row["reasons"].append(f"{source_id} is held at a reviewed commit and follows nothing: "
                              "name the commit to move it to (--to)")
        return row
    new_commit, new_tag = _target(src, package, to)
    row["to"], row["release"] = new_commit, new_tag or tag
    if new_commit == src["commit"] and (new_tag or tag) == tag:
        row["status"] = "current"
        return row
    delivery_path = package / "delivery.json"
    delivery = json.loads(delivery_path.read_text(encoding="utf-8")) if delivery_path.is_file() else None
    if _served(delivery, source_id):
        row["reasons"].append(f"{source_id} ships an MCP server whose tools were judged on its commit: they are judged again")
    diff = compare(src, package, new_commit)
    row.update(diff)
    if diff["changed"]:
        row["reasons"].append(f"selected files changed: {_listed(diff['changed'])}")
    if diff["appeared"]:
        row["reasons"].append(f"files the selection now matches: {_listed(diff['appeared'])}")
    if diff["vanished"]:
        row["reasons"].append(f"selected files that are gone: {_listed(diff['vanished'])}")
    if diff["added_elsewhere"]:
        row["reasons"].append(f"new files outside the selection, not read yet: {_listed(diff['added_elsewhere'])}")
    if row["reasons"]:
        return row
    if dry_run:
        row["status"] = "movable"
        return row
    old_commit = src["commit"]
    src["commit"] = new_commit
    if new_tag:
        src["release"] = new_tag
    others = [s["id"] for s in sources if isinstance(s, dict) and isinstance(s.get("id"), str) and s is not src]
    shared = any(isinstance(s, dict) and s is not src and s.get("commit") == old_commit for s in sources)
    row["files"] = rewrite_references(package, source_id, old_commit, new_commit, tag, new_tag, others, shared)
    manifest_path.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    row["status"] = "moved"
    return row
