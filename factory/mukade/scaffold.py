"""Scaffold a single-source package from a repository link, pinned and gated.

Mechanics only: pin resolution follows AGENTS.md ("Adding or re-pinning a
source"): the newest non-prerelease tag; for an upstream with no tag, the
commit that is its HEAD now, held as `static` or, when asked, followed as
`head`. The intake goal, the selection and the license declaration are the
caller's; the license gate (`check_sources`) verifies the declaration against
the pinned objects before anything is written as valid.
"""
from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

from .baseline import _ls_remote, _split_tag, _tags, _PRERELEASE
from .core import SLUG_PATTERN, validate_plugin_identity
from .sources import NO_LICENSE, check_sources, validate_repo_path, validate_repo_url


def resolve_pin(base_dir: Path, remote: str, release: str | None, head: bool, static: bool = False) -> dict[str, Any]:
    """The pin fields for a new source: release tag + commit, or the commit that is the upstream HEAD now.

    `static` holds that commit until a reviewed move; `head` follows the upstream, so each of its commits stops
    the check until the pin is moved. Only one way of pinning is asked at a time.
    """
    if sum((release is not None, head, static)) > 1:
        raise ValueError("pass one of --release <tag>, --static and --head")
    if not isinstance(remote, str) or remote.startswith("-"):
        raise ValueError("repository address must not start with '-'")
    if head or static:
        lines = _ls_remote(base_dir, remote, "HEAD")
        sha = next((p[0] for p in (line.split() for line in lines.splitlines())
                    if len(p) == 2 and p[1] == "HEAD"), None)
        if not sha:
            raise ValueError("upstream reports no HEAD")
        return {"pin": "static" if static else "head", "commit": sha}
    tags = _tags(_ls_remote(base_dir, remote, options=("--tags",)))
    if release is None:
        candidates = []
        for name in tags:
            parts = _split_tag(name)
            if parts is None or _PRERELEASE.search(name):
                continue
            candidates.append((parts[1], name))
        if not candidates:
            raise ValueError("no release tags found; pass --static to hold the commit that is there now, "
                             "--head to follow every upstream commit, or --release <tag>")
        release = max(candidates)[1]
    if release not in tags:
        raise ValueError(f"tag {release} not found upstream")
    return {"pin": "release", "release": release, "commit": tags[release]}


def _source_id(remote: str) -> str:
    tail = remote.replace("\\", "/").rstrip("/").rsplit("/", 1)[-1]
    tail = re.sub(r"\.git$", "", tail).lower()
    tail = re.sub(r"[^a-z0-9]+", "-", tail).strip("-")
    return tail or "source"


def scaffold_package(directory: Path, remote: str, *, slug: str | None, license_name: str | None = None,
                     goal: str, selected: list[str], release: str | None, head: bool,
                     static: bool = False) -> Path:
    """Write <directory>/sources.json for one pinned source and verify it.

    The directory is the new package's root; it must not already hold a
    manifest. Returns the manifest path. Verification contacts the remote.
    """
    slug = slug or _source_id(remote)
    if not re.fullmatch(SLUG_PATTERN, slug):
        raise ValueError(f"slug {slug!r} is not kebab-case")
    if not selected:
        raise ValueError("at least one --select path is required: the selection is curated, not implicit")
    if not goal.strip():
        raise ValueError("an intake goal is required (--goal): it steers the intake AI")
    created = not directory.exists()
    directory.mkdir(parents=True, exist_ok=True)
    try:
        manifest_path = directory / "sources.json"
        if manifest_path.exists():
            raise ValueError(f"{manifest_path} already exists; edit it or choose another directory")
        if not isinstance(remote, str) or remote.startswith("-"):
            raise ValueError("repo_url must be an HTTPS or file URL, or an existing local repository")
        is_url = "://" in remote
        if is_url:
            validate_repo_url(remote)
            repo_field = {"repo_url": remote}
            target_remote = remote
        else:
            local = validate_repo_path(remote, Path.cwd()).resolve()
            if not local.exists():
                validate_repo_url(remote)
            repo_field = {"repo_path": str(local)}
            target_remote = str(local)
        pin = resolve_pin(directory, target_remote, release, head, static)
        source: dict[str, Any] = {
            "id": _source_id(remote),
            **repo_field,
            **pin,
            "license": NO_LICENSE if license_name is None else license_name,
            "selected_paths": list(selected),
            "excluded_paths": [],
            "runtime_deps": [],
            "intake": {"goal": goal.strip()},
        }
        manifest = {
            "plugin": {
                "slug": slug,
                "name": slug.replace("-", " ").title(),
                "command": slug,
                "version": "0.1.0",
            },
            "sources": [source],
        }
        errors = validate_plugin_identity(manifest["plugin"])
        # The intake has not run yet: completing the file selection is its work (ADR-0026).
        errors += check_sources(manifest, directory, coverage=False)
        if errors:
            raise ValueError("source verification failed:\n" + "\n".join(errors))
        manifest_path.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
        return manifest_path
    except ValueError:
        # A failed init leaves no phantom package behind.
        if created and not any(directory.iterdir()):
            directory.rmdir()
        raise
