"""Verify selected files and licensing against pinned Git objects, not the working tree."""
from __future__ import annotations

from contextlib import contextmanager
import fnmatch
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import tempfile
from typing import Any, Callable, Iterator

from .core import BINARY_EXTS, COMMIT_PATTERN, SLUG_PATTERN, parse_capability
from .coverage import source_coverage

_MIT_BODY_SHA = "fe2a9817987f862eaced948f0468c7f51d2fedfc48c5c505b246a49a3870e9a5"
_APACHE_SHA = "0ffddef9e48f8a09aed5caf2d44f7ba1c1be2d9b8e0a6f693b1635b2d5566645"


def _git(path: Path, *args: str, timeout: float = 45) -> bytes:
    """Run Git in `path` with an argv list and no prompt: a missing credential fails, it does not wait.

    `timeout` is for the steps that move a whole file over the network (a project's release); the rest keep 45 s.
    """
    env = os.environ.copy()
    env["GIT_TERMINAL_PROMPT"] = "0"
    try:
        result = subprocess.run(["git", "-C", str(path), *args], capture_output=True,
                                env=env, timeout=timeout, check=False)
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise ValueError(f"Git unavailable or timed out: {exc}") from exc
    if result.returncode:
        raise ValueError(result.stderr.decode("utf-8", "replace").strip() or "Git command failed")
    return result.stdout


PIN_MODES = ("release", "head", "static")
_TAG_NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9._+-]*(?:/[A-Za-z0-9][A-Za-z0-9._+-]*)*")


def pin_mode(src: dict[str, Any]) -> tuple[str, str | None]:
    """How the pinned commit is anchored upstream (ADR-0009).

    `release`: the commit a published tag points to. `head`: the upstream HEAD.
    `static`: a reviewed commit that follows nothing. Never inferred or defaulted.
    """
    mode, tag = src.get("pin"), src.get("release")
    if not isinstance(mode, str) or mode not in PIN_MODES:
        raise ValueError("pin must be one of release, head, static")
    if mode != "release":
        if tag is not None:
            raise ValueError("release is only allowed with pin release")
        return mode, None
    if not isinstance(tag, str) or not _TAG_NAME.fullmatch(tag) or ".." in tag:
        raise ValueError("release must be the published tag name when pin is release")
    return mode, tag


def _tagged_commit(lines: str, tag: str) -> str | None:
    """Commit behind a tag in ls-remote/show-ref output; an annotated tag is peeled."""
    found = {parts[1]: parts[0] for parts in (line.split() for line in lines.splitlines()) if len(parts) == 2}
    return found.get(f"refs/tags/{tag}^{{}}") or found.get(f"refs/tags/{tag}")


def validate_repo_url(url: Any) -> str:
    """Accept only HTTPS or local file:/// URLs (never leading '-', remote file://host, UNC file:////, backslashes or whitespace)."""
    if (not isinstance(url, str) or url.startswith("-")
            or not url.startswith(("https://", "file:///")) or url.startswith("file:////")
            or any(char.isspace() or ord(char) < 32 or ord(char) == 127 or char == "\\" for char in url)):
        raise ValueError("repo_url must be an HTTPS or file URL")
    return url


def validate_repo_path(repo_path: Any, base_dir: Path, *, expand: bool = True) -> Path:
    """Accept only a local filesystem path (never leading '-', UNC network shares, or control characters)."""
    if (not isinstance(repo_path, str) or not repo_path.strip() or repo_path.startswith("-")
            or repo_path.startswith(("\\\\", "//"))
            or any(ord(char) < 32 or ord(char) == 127 for char in repo_path)):
        raise ValueError("repo_path must be a local path")
    raw = Path(repo_path).expanduser() if expand else Path(repo_path)
    if raw.drive.startswith("\\\\") or str(raw).startswith(("\\\\", "//")):
        raise ValueError("repo_path must be a local path, not a network share")
    return (base_dir / raw) if not raw.is_absolute() else raw


@contextmanager
def source_repository(src: dict[str, Any], base_dir: Path) -> Iterator[Path]:
    """Resolve a local repository or fetch the specified commit into a temporary bare repo."""
    commit = src.get("commit")
    if not isinstance(commit, str) or not COMMIT_PATTERN.fullmatch(commit):
        raise ValueError("commit must be a 40-character hexadecimal SHA")
    mode, tag = pin_mode(src)
    local, remote = src.get("repo_path"), src.get("repo_url")
    if bool(local) == bool(remote):
        raise ValueError("exactly one of repo_path and repo_url is required")
    if local:
        path = validate_repo_path(local, base_dir).resolve()
        if path.drive.startswith("\\\\") or str(path).startswith("\\\\"):
            raise ValueError("repo_path must be a local path, not a network share")
        if not path.is_dir():
            raise ValueError(f"repository not found: {path}")
        try:
            _git(path, "cat-file", "-e", f"{commit}^{{commit}}")
            if mode == "head":
                head = _git(path, "rev-parse", "HEAD").decode("ascii").strip()
                if head != commit:
                    raise ValueError(f"pinned commit {commit} does not match local HEAD {head}")
            elif mode == "release":
                try:
                    tagged = _git(path, "rev-parse", "--verify", "-q", f"refs/tags/{tag}^{{commit}}").decode("ascii").strip()
                except ValueError:
                    tagged = ""
                if not tagged:
                    raise ValueError(f"release {tag} not found in the local repository")
                if tagged != commit:
                    raise ValueError(f"pinned commit {commit} is not release {tag} ({tagged})")
        except ValueError as exc:
            raise ValueError(f"cannot verify pinned commit {commit}: {exc}") from exc
        yield path
    else:
        remote = validate_repo_url(remote)
        with tempfile.TemporaryDirectory(prefix="mukade-source-") as temp:
            path = Path(temp)
            _git(path, "init", "--bare", "-q")
            _git(path, "fetch", "--no-tags", "--depth=1", "--", remote, commit)
            _git(path, "cat-file", "-e", f"{commit}^{{commit}}")
            if mode == "head":
                listing = _git(path, "ls-remote", "--", remote, "HEAD").decode("ascii").split()
                if not listing:
                    raise ValueError("upstream reports no HEAD")
                remote_head = listing[0]
                if remote_head != commit:
                    raise ValueError(f"pinned commit {commit} does not match remote HEAD {remote_head}")
            elif mode == "release":
                listing = _git(path, "ls-remote", "--", remote, f"refs/tags/{tag}", f"refs/tags/{tag}^{{}}")
                tagged = _tagged_commit(listing.decode("ascii"), tag)
                if not tagged:
                    raise ValueError(f"release {tag} not found on the remote")
                if tagged != commit:
                    raise ValueError(f"pinned commit {commit} is not release {tag} ({tagged})")
            yield path


def tree_entries(repo: Path, commit: str) -> dict[str, tuple[str, int]]:
    """Every path at the pinned commit with its Git mode and its size in bytes (0 for a submodule)."""
    entries: dict[str, tuple[str, int]] = {}
    for item in _git(repo, "ls-tree", "-r", "-l", "-z", commit).split(b"\0"):
        if not item:
            continue
        metadata, name = item.split(b"\t", 1)
        mode, _kind, _object, size = metadata.decode("ascii").split()
        entries[name.decode("utf-8")] = (mode, int(size) if size.isdigit() else 0)
    return entries


def _matches(path: str, pattern: str) -> bool:
    if pattern.endswith("/**"):
        prefix = pattern[:-3].rstrip("/")
        return path.startswith(prefix + "/")
    return path == pattern or fnmatch.fnmatchcase(path, pattern)


def _covers(path: str, pattern: str) -> bool:
    """A manifest pattern names this path: exactly, by glob, or as a folder above it."""
    return _matches(path, pattern) or path.startswith(pattern.rstrip("/") + "/")


def file_sizes(tree: dict[str, tuple[str, int]]) -> dict[str, int]:
    """The files of the pinned tree with their sizes. A submodule (mode 160000) is another repository."""
    return {name: size for name, (mode, size) in tree.items() if mode != "160000"}


def _safe_pattern(pattern: Any) -> bool:
    if not isinstance(pattern, str) or not pattern or "\\" in pattern or pattern.startswith("/"):
        return False
    return all(part not in (".", "..", "") for part in pattern.split("/")) and not re.match(r"^[A-Za-z]:", pattern)


def _intake_only_patterns(src: dict[str, Any]) -> list[str]:
    """Selected files the intake AI declared as evidence only: read at intake, never packaged."""
    patterns = src.get("intake_only_paths", [])
    if not isinstance(patterns, list):
        raise ValueError("intake_only_paths must be a list")
    if not all(_safe_pattern(pattern) for pattern in patterns):
        raise ValueError("unsafe source path or pattern")
    return patterns


def media_patterns(src: dict[str, Any]) -> list[str]:
    """Selected files that are not text (images, fonts, video, models), declared by the intake (ADR-0027).

    The declaration says the intake AI read how the source licenses them. It lifts the gate's
    refusal of binary files for these paths only; Python never reads the rights themselves.
    """
    patterns = src.get("media_paths", [])
    if not isinstance(patterns, list) or not all(_safe_pattern(pattern) for pattern in patterns):
        raise ValueError("media_paths must be a list of safe repository-relative paths or patterns")
    return patterns


def omission_patterns(src: dict[str, Any]) -> list[str]:
    """Unselected files the intake AI declared the generated plugin does not need (ADR-0026).

    Each `omissions` entry is `{paths, reason}`: patterns and the source-grounded reason they
    are left out. Python requires the reason to exist; it never judges it.
    """
    entries = src.get("omissions", [])
    shape = "omissions must be a list of {paths, reason}: safe patterns and a nonempty reason"
    if not isinstance(entries, list):
        raise ValueError(shape)
    patterns: list[str] = []
    for entry in entries:
        if not isinstance(entry, dict) or set(entry) != {"paths", "reason"}:
            raise ValueError(shape)
        paths, reason = entry["paths"], entry["reason"]
        if not isinstance(paths, list) or not paths or not all(_safe_pattern(path) for path in paths):
            raise ValueError(shape)
        if not isinstance(reason, str) or not reason.strip():
            raise ValueError(shape)
        patterns += paths
    return patterns


def _coverage_errors(src: dict[str, Any], selected: dict[str, bytes], sizes: dict[str, int]) -> str | None:
    """Why this selection cannot be checked or released as it is, or None (ADR-0026).

    A file that a selected file names must be selected or declared in `omissions`; a named
    folder stands for every unselected file under it. A path check: what the method needs
    is judged by the intake AI, which answers by selecting the file or giving the reason.
    """
    patterns = omission_patterns(src)
    unselected = [name for name in sizes if name not in selected]
    for pattern in patterns:
        if any(_covers(name, pattern) for name in selected):
            return f"omissions pattern matches a selected file: {pattern}"
        if not any(_covers(name, pattern) for name in unselected):
            return f"omissions matched no unselected file: {pattern}"
    unexplained: dict[str, list[str]] = {}
    for row in source_coverage(selected, sizes)["referenced"]:
        under = [row["path"]] if row["kind"] == "file" else [n for n in unselected if n.startswith(row["path"] + "/")]
        for name in under:
            if not any(_covers(name, pattern) for pattern in patterns):
                unexplained.setdefault(name, row["named_in"])
    if not unexplained:
        return None
    names = sorted(unexplained)
    shown = ", ".join(f"{name} (named in {', '.join(unexplained[name][:2])})" for name in names[:8])
    more = f" (+{len(names) - 8} more)" if len(names) > 8 else ""
    plural = "file" if len(names) == 1 else "files"
    return (f"selected files name {len(names)} unselected {plural} with no declared omission: {shown}{more}. "
            "Select what the method uses at run time, or declare the rest in omissions with a reason (ADR-0026)")


def notice_paths(src: dict[str, Any]) -> list[str]:
    """Selected files the source declares as carrying third-party notices for what it ships (ADR-0025).

    A prebuilt artifact can embed code under other licenses than the verified one; the gate cannot see
    inside it. The manifest names the file that lists those notices, and the release points at it.
    Declared, never guessed from a file name.
    """
    paths = src.get("notice_paths", [])
    if not isinstance(paths, list) or not all(isinstance(path, str) for path in paths):
        raise ValueError("notice_paths must be a list of file paths")
    if not all(_safe_pattern(path) and not any(char in path for char in "*?[") for path in paths):
        raise ValueError("notice_paths entries must be plain repository-relative file paths")
    if len(set(paths)) != len(paths):
        raise ValueError("notice_paths lists a file twice")
    return paths


def _blob(repo: Path, commit: str, path: str) -> bytes:
    return _git(repo, "show", f"{commit}:{path}")


def read_blobs(repo: Path, commit: str, names: list[str]) -> dict[str, bytes]:
    """The contents of many files of the pinned commit, read by one Git process.

    One `git show` per file cost about 0.2 s on Windows; a source absorbed whole can
    select over a thousand files (ADR-0026).
    """
    if not names:
        return {}
    if any("\n" in name for name in names):
        raise ValueError("source path contains a line break")
    env = os.environ.copy()
    env["GIT_TERMINAL_PROMPT"] = "0"
    request = "".join(f"{commit}:{name}\n" for name in names).encode("utf-8")
    try:
        result = subprocess.run(["git", "-C", str(repo), "cat-file", "--batch"], input=request,
                                capture_output=True, env=env, timeout=600, check=False)
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise ValueError(f"Git unavailable or timed out: {exc}") from exc
    if result.returncode:
        raise ValueError(result.stderr.decode("utf-8", "replace").strip() or "Git command failed")
    data, offset, blobs = result.stdout, 0, {}
    for name in names:
        end = data.index(b"\n", offset)
        header = data[offset:end].split()
        if len(header) != 3 or header[1] != b"blob":
            raise ValueError(f"cannot read a file at the pinned commit: {name}")
        start, size = end + 1, int(header[2])
        blobs[name] = data[start:start + size]
        offset = start + size + 1
    return blobs


_LICENSE_NAMES = ("LICENSE", "LICENSE.txt", "LICENSE.md", "LICENCE", "LICENCE.txt", "LICENCE.md", "COPYING")
_APACHE_END = "END OF TERMS AND CONDITIONS"
_APACHE_APPENDIX = "APPENDIX: How to apply the Apache License to your work."
_APACHE_INSTRUCTIONS = (
    'APPENDIX: How to apply the Apache License to your work.\n\n'
    'To apply the Apache License to your work, attach the following boilerplate notice, '
    'with the fields enclosed by brackets "[]" replaced with your own identifying information. '
    "(Don't include the brackets!)  The text should be enclosed in the appropriate comment "
    "syntax for the file format. We also recommend that a file or class name and description "
    'of purpose be included on the same "printed page" as the copyright notice for easier '
    "identification within third-party archives."
)
_APACHE_PLACEHOLDER = "Copyright [yyyy] [name of copyright owner]"
_APACHE_NOTICE = re.compile(r"Copyright (?:\(c\) |© )?\d{4}(?:-\d{4})? [^\[\]\r\n]{1,100}")


def _apache_template(text: str) -> str:
    """Restore the appendix placeholder when it holds one plain copyright line.

    The appendix asks licensors to replace its bracketed fields with their own
    identifying information, and some attach that filled boilerplate directly
    after END OF TERMS AND CONDITIONS without repeating the how-to instructions.
    Nothing else is normalized: the terms and boilerplate remain compared with the template.
    """
    head, found, tail = text.partition(_APACHE_APPENDIX)
    has_appendix = bool(found)
    if has_appendix:
        prefix = head + found
    else:
        head, end_found, tail = text.partition(_APACHE_END)
        if not end_found:
            return text
        prefix = f"{head}{end_found}\n\n{_APACHE_INSTRUCTIONS}\n"
    if _APACHE_PLACEHOLDER in tail:
        return text
    lines = tail.splitlines()
    notices = [index for index, line in enumerate(lines) if line.strip().startswith("Copyright")]
    if (len(notices) != 1
            or (not has_appendix and any(line.strip() for line in lines[:notices[0]]))
            or not _APACHE_NOTICE.fullmatch(lines[notices[0]].strip())):
        return text
    lines[notices[0]] = _APACHE_PLACEHOLDER
    return prefix + "\n".join(lines)


def license_section(src: dict[str, Any]) -> dict[str, str] | None:
    """Declared approved section inside a multi-section LICENSE file (ADR-0038).

    When a repository carries one LICENSE file with multiple sections (for example,
    MIT for one part and proprietary terms for another), `license_section` names the
    exact start/end boundaries of the approved MIT or Apache-2.0 text and the
    human/AI-reviewed reason it covers the selected paths.
    """
    section = src.get("license_section")
    if section is None:
        return None
    shape = "license_section must be {start, end, reason} with nonempty strings"
    if not isinstance(section, dict) or set(section) != {"start", "end", "reason"}:
        raise ValueError(shape)
    if not all(isinstance(section[k], str) and section[k].strip() for k in ("start", "end", "reason")):
        raise ValueError(shape)
    return section


def _extract_license_section(data: bytes, section: dict[str, str]) -> bytes:
    """Slice the unique declared section [start..end] from a multi-section LICENSE file."""
    try:
        text = data.decode("utf-8-sig")
    except UnicodeDecodeError as exc:
        raise ValueError("LICENSE is not valid UTF-8") from exc
    start, end = section["start"], section["end"]
    if text.count(start) != 1:
        raise ValueError("license_section.start must match uniquely in LICENSE")
    sub = text[text.index(start):]
    if sub.count(end) != 1:
        raise ValueError("license_section.end must match uniquely after license_section.start in LICENSE")
    return sub[:sub.index(end) + len(end)].encode("utf-8")


def copyright_notices(data: bytes, license_type: str, section: dict[str, str] | None = None) -> list[str]:
    """Copyright notices carried by a verified license, never its prose.

    License terms contain wrapped lines that merely begin with "copyright";
    only the MIT header and the filled Apache appendix line are notices.
    """
    if section:
        data = _extract_license_section(data, section)
    text = data.decode("utf-8-sig")
    if license_type == "MIT":
        header = text.split("Permission is hereby granted, free of charge", 1)[0]
        return [line.strip() for line in header.splitlines() if re.match(r"Copyright\b", line.strip(), re.I)]
    if license_type == "Apache-2.0":
        _, found, appendix = text.partition(_APACHE_APPENDIX)
        if not found:
            _, found, appendix = text.partition(_APACHE_END)
        return [line.strip() for line in appendix.splitlines() if _APACHE_NOTICE.fullmatch(line.strip())] if found else []
    return []


def _license_matches(data: bytes, license_type: str) -> bool:
    try:
        text = data.decode("utf-8-sig")
    except UnicodeDecodeError:
        return False
    if license_type == "MIT":
        marker = "Permission is hereby granted, free of charge"
        if marker not in text:
            return False
        header = text[:text.index(marker)].strip().splitlines()
        header = [line.strip() for line in header if line.strip()]
        if header and header[-1] == "All rights reserved.":
            header.pop()
        if (len(header) < 2
                or header[0] not in {"MIT License", "The MIT License (MIT)"}
                or any(not re.match(r"Copyright\b", line, re.I) for line in header[1:])):
            return False
        text = text[text.index(marker):]
        expected = _MIT_BODY_SHA
    elif license_type == "Apache-2.0":
        text = _apache_template(text)
        expected = _APACHE_SHA
    else:
        return False
    return hashlib.sha256(" ".join(text.split()).encode("utf-8")).hexdigest() == expected


_LICENSE_PREFIXES = ("license", "licence", "copying")
NO_LICENSE = "NOASSERTION"
_LICENSE_METADATA = ("package.json", "plugin.json", ".claude-plugin/plugin.json",
                     ".codex-plugin/plugin.json", ".github/plugin/plugin.json")


def license_scan(folder: Path) -> tuple[list[dict[str, str]], bool]:
    """Return matching files and whether any license candidate was present.

    An unreadable or linked license cannot establish absence. Only the pinned
    gate can determine which declarations cover the selected paths.
    """
    found: list[dict[str, str]] = []
    present = False

    def failed(error: OSError) -> None:
        raise error

    for current, folders, names in os.walk(folder, onerror=failed):
        folders[:] = [name for name in folders if name != ".git"]
        for name in names:
            if not name.lower().startswith(_LICENSE_PREFIXES):
                continue
            present = True
            path = Path(current) / name
            if path.is_symlink() or not path.is_file():
                continue
            try:
                data = path.read_bytes()
            except OSError:
                continue
            kind = next((kind for kind in ("MIT", "Apache-2.0") if _license_matches(data, kind)), None)
            if kind:
                found.append({"path": path.relative_to(folder).as_posix(), "license": kind})
    return sorted(found, key=lambda item: item["path"]), present


def licenses_in(folder: Path) -> list[dict[str, str]]:
    """The complete MIT and Apache-2.0 license files in a folder."""
    return license_scan(folder)[0]


def license_undeclared(src: dict[str, Any]) -> bool:
    return src.get("license") in (None, NO_LICENSE)


def _check_license_declaration(src: dict[str, Any]) -> None:
    if license_undeclared(src):
        if "license_path" in src or "license_section" in src:
            raise ValueError("license_path and license_section require a declared license")
    elif src["license"] not in ("MIT", "Apache-2.0"):
        raise ValueError("license must be MIT or Apache-2.0 when declared")


def license_evidence(names: dict[str, str], selected: list[str]) -> set[str]:
    """License files and package metadata governing the selection, even outside it."""
    folders = {parent for name in names if any(_covers(name, pattern) for pattern in selected)
               for parent in PurePosixPath(name).parents}
    metadata = {str(folder / path) for folder in folders for path in _LICENSE_METADATA}
    candidates = {name for name in names if PurePosixPath(name).name.lower().startswith(_LICENSE_PREFIXES)
                  and PurePosixPath(name).parent in folders}
    return candidates | metadata.intersection(names)


def _check_license_absence(entries: dict[str, str], selected: list[str], read_one: Callable[[str], bytes]) -> None:
    for path in sorted(license_evidence(entries, selected)):
        if PurePosixPath(path).name in ("package.json", "plugin.json") and entries[path] in ("100644", "100755"):
            try:
                package = json.loads(read_one(path))
            except (UnicodeError, json.JSONDecodeError) as exc:
                raise ValueError(f"cannot check license metadata in {path}") from exc
            if isinstance(package, dict) and not (package.get("license") or package.get("licenses")):
                continue
        raise ValueError(f"license declaration requires review: {path}")


def license_files(src: dict[str, Any]) -> tuple[str, str]:
    """The file that licenses a source's folder and the NOTICE that travels with it: the one beside it.

    The root pair unless `license_path` names a license deeper in the repository. The one rule for the
    build and for the project file; a malformed `license_path` is for the caller's own check to refuse.
    """
    license_path = src.get("license_path", "LICENSE")
    scope = PurePosixPath(str(license_path)).parent
    return license_path, "NOTICE" if str(scope) == "." else str(scope / "NOTICE")


def _check_source_paths(src: dict[str, Any]) -> tuple[list[str], list[str], list[str], list[str], str, str, PurePosixPath, bool, str]:
    """Validate path and pattern fields of `src` before opening a repository or packaged copy."""
    if not isinstance(src.get("id"), str) or not SLUG_PATTERN.fullmatch(src["id"]):
        raise ValueError("source id must be kebab-case")
    selected = src.get("selected_paths")
    excluded = src.get("excluded_paths", [])
    if not isinstance(selected, list) or not selected or not isinstance(excluded, list):
        raise ValueError("selected_paths must be a nonempty list; excluded_paths must be a list")
    if not all(_safe_pattern(p) for p in selected + excluded):
        raise ValueError("unsafe source path or pattern")
    intake_only = _intake_only_patterns(src)
    media = media_patterns(src)
    omission_patterns(src)
    # The license is the root LICENSE unless the source declares the file that
    # licenses its own folder; that file then covers only what lies under it.
    _check_license_declaration(src)
    license_path, notice_path = license_files(src)
    if not _safe_pattern(license_path) or any(char in license_path for char in "*?["):
        raise ValueError("license_path must be a plain repository-relative file path")
    scope = PurePosixPath(license_path).parent
    rooted = str(scope) == "."
    license_label = "root LICENSE" if license_path == "LICENSE" else f"license_path {license_path}"
    return selected, excluded, intake_only, media, license_path, notice_path, scope, rooted, license_label


def _inspect_tree(src: dict[str, Any], entries: dict[str, str],
                  read_one: Callable[[str], bytes],
                  read_many: Callable[[list[str]], dict[str, bytes]],
                  *, sizes: dict[str, int] | None = None, coverage: bool = False) -> tuple[bytes | None, bytes | None, dict[str, bytes]]:
    """Validate a source's tree (from Git or from a packaged `inputs/<id>/` copy) and return `(LICENSE, NOTICE, selected_blobs)`."""
    selected, excluded, intake_only, media, license_path, notice_path, scope, rooted, license_label = _check_source_paths(src)
    license_bytes = None
    if license_undeclared(src):
        _check_license_absence(entries, selected, read_one)
    else:
        if license_path not in entries:
            raise ValueError(f"{license_label} missing at pinned commit")
        if entries[license_path] not in ("100644", "100755"):
            raise ValueError(f"{license_label} is not a regular file")
        license_bytes = read_one(license_path)
        section = license_section(src)
        checked_bytes = _extract_license_section(license_bytes, section) if section else license_bytes
        if not _license_matches(checked_bytes, src["license"]):
            raise ValueError("LICENSE does not match the complete approved MIT/Apache-2.0 template"
                             + ("" if rooted else f" (license_path {license_path})"))
    declared_media: dict[str, bool] = {}
    for pattern in selected:
        matches = [name for name in entries if _covers(name, pattern)]
        if not matches:
            raise ValueError(f"selected path/glob matched no files: {pattern}")
        for name in matches:
            if name in declared_media:
                continue
            if entries[name] not in ("100644", "100755"):
                raise ValueError(f"selected path is not a regular file: {name}")
            declared_media[name] = any(_covers(name, pattern) for pattern in media)
            if PurePosixPath(name).suffix.lower() in BINARY_EXTS and not declared_media[name]:
                raise ValueError(f"selected path is binary media not declared in media_paths: {name}")
            if any(_matches(name, pattern) for pattern in excluded):
                raise ValueError(f"selected path matches excluded_paths: {name}")
            parents = PurePosixPath(name).parents
            if not rooted and scope not in parents:
                raise ValueError(f"selected path is outside the folder covered by license_path: {name}")
            # A license deeper than the verified one needs separate rights
            # review; no silent inheritance. Declaring it is that review.
            deeper = [parent for parent in parents if parent != scope and (rooted or scope in parent.parents)]
            if any(str(parent / licence) in entries for parent in deeper for licence in _LICENSE_NAMES):
                raise ValueError(f"nested LICENSE requires review for selected path: {name}")
    raw_blobs = read_many(list(declared_media))
    blobs = dict(raw_blobs)
    for name, data in raw_blobs.items():
        try:
            content = data.decode("utf-8-sig")
        except UnicodeDecodeError as exc:
            if declared_media[name]:
                blobs[name] = b""      # no text in it: no SPDX header to read, no path it could name
                continue
            raise ValueError(f"selected path is not UTF-8 text (binary media is declared in media_paths): {name}") from exc
        if license_bytes is None and PurePosixPath(name).name == "SKILL.md":
            frontmatter = re.match(r"^---\r?\n(.*?)\r?\n---(?:\r?\n|$)", content, re.S)
            if frontmatter and re.search(r"^license[ \t]*:", frontmatter[1], re.M | re.I):
                raise ValueError(f"skill license declaration requires review: {name}")
        headers = re.findall(r"SPDX-License-Identifier:\s*([^\r\n*<>]+)", content, re.I)
        # An HTML comment closes with "-->": the "--" is not part of the identifier.
        if any(header.strip().rstrip("-").strip() != (src.get("license") or NO_LICENSE) for header in headers):
            raise ValueError(f"selected path has a conflicting SPDX license: {name}")
    for pattern in intake_only:
        if not any(_covers(name, pattern) for name in blobs):
            raise ValueError(f"intake_only_paths matched no selected file: {pattern}")
    for pattern in media:
        if not any(_covers(name, pattern) for name in blobs):
            raise ValueError(f"media_paths matched no selected file: {pattern}")
    for declared in notice_paths(src):
        if declared not in blobs:
            raise ValueError(f"notice_paths entry is not a selected file: {declared}")
        if any(_covers(declared, pattern) for pattern in intake_only):
            raise ValueError(f"notice_paths entry is read at intake only and would not ship: {declared}")
    problem = _coverage_errors(src, blobs, sizes or {}) if coverage else None
    if problem:
        raise ValueError(problem)
    notice = read_one(notice_path) if entries.get(notice_path) in ("100644", "100755") else None
    return license_bytes, notice, raw_blobs


def inspect_source_with_files(
    src: dict[str, Any], base_dir: Path, *, coverage: bool = False,
) -> tuple[bytes | None, bytes | None, dict[str, tuple[str, int]], dict[str, bytes]]:
    """Validate the pinned snapshot in one Git session and return `(LICENSE, NOTICE, tree, selected_blobs)`."""
    _check_source_paths(src)
    commit = src.get("commit", "")
    with source_repository(src, base_dir) as repo:
        tree = tree_entries(repo, commit)
        entries = {name: mode for name, (mode, _size) in tree.items()}
        license_bytes, notice, selected_blobs = _inspect_tree(
            src,
            entries,
            lambda path: _blob(repo, commit, path),
            lambda names: read_blobs(repo, commit, names),
            sizes=file_sizes(tree),
            coverage=coverage,
        )
        return license_bytes, notice, tree, selected_blobs


def inspect_source(src: dict[str, Any], base_dir: Path, *, coverage: bool = False) -> tuple[bytes | None, bytes | None]:
    """Validate the pinned snapshot and return its actual LICENSE and optional NOTICE.

    With `coverage`, also refuse a selection that leaves out, unexplained, a file its own
    files name (ADR-0026). The source check and the build ask for it; preparing an intake
    does not, because the workbench is where the intake AI learns what is missing.
    """
    license_bytes, notice, _tree, _selected_blobs = inspect_source_with_files(src, base_dir, coverage=coverage)
    return license_bytes, notice


def packaged_files(input_dir: Path) -> dict[str, Path]:
    """Every regular file under a packaged `inputs/<id>/` directory, refusing symlinks."""
    input_dir = Path(input_dir)
    if not input_dir.is_dir() or input_dir.is_symlink():
        raise ValueError(f"packaged input directory is missing: {input_dir}")
    files: dict[str, Path] = {}
    for current, dirs, names in os.walk(input_dir, followlinks=False):
        root = Path(current)
        for name in sorted(dirs):
            if (root / name).is_symlink():
                raise ValueError(f"packaged input contains a symlink: {(root / name).relative_to(input_dir).as_posix()}")
        dirs.sort()
        for name in sorted(names):
            path = root / name
            rel = path.relative_to(input_dir).as_posix()
            if path.is_symlink() or not path.is_file():
                raise ValueError(f"packaged input is not a regular file: {rel}")
            files[rel] = path
    return files


def inspect_packaged_source(src: dict[str, Any], input_dir: Path) -> tuple[bytes | None, bytes | None]:
    """Validate a source's packaged `inputs/<id>/` copy offline and return its LICENSE and optional NOTICE.

    Used when rebuilding an unchanged project from its own `.mp` copies: every license, SPDX,
    media, excluded, intake-only and notice check still runs on the packaged files, without
    contacting the upstream repository or re-checking unselected upstream files (ADR-0040).
    """
    _validate_source_shape(src)
    files = packaged_files(input_dir)
    entries = {name: "100644" for name in files}
    license_bytes, notice, _selected_blobs = _inspect_tree(
        src,
        entries,
        lambda path: files[path].read_bytes(),
        lambda names: {name: files[name].read_bytes() for name in names},
        coverage=False,
    )
    return license_bytes, notice


def _validate_source_shape(src: dict[str, Any]) -> None:
    if not isinstance(src.get("id"), str) or not SLUG_PATTERN.fullmatch(src["id"]):
        raise ValueError("source id must be kebab-case")
    commit = src.get("commit", "")
    if not isinstance(commit, str) or not COMMIT_PATTERN.fullmatch(commit):
        raise ValueError("commit must be a 40-character hexadecimal SHA")
    pin_mode(src)
    local, remote = src.get("repo_path"), src.get("repo_url")
    if bool(local) == bool(remote):
        raise ValueError("exactly one of repo_path and repo_url is required")
    if local:
        validate_repo_path(local, Path.cwd())
    if remote:
        validate_repo_url(remote)
    _check_license_declaration(src)
    selected = src.get("selected_paths")
    excluded = src.get("excluded_paths", [])
    if not isinstance(selected, list) or not selected or not isinstance(excluded, list):
        raise ValueError("selected_paths must be a nonempty list; excluded_paths must be a list")
    if not all(_safe_pattern(p) for p in selected + excluded):
        raise ValueError("unsafe source path or pattern")
    _intake_only_patterns(src)
    media_patterns(src)
    omission_patterns(src)
    notice_paths(src)
    license_path = src.get("license_path", "LICENSE")
    if not _safe_pattern(license_path) or any(char in license_path for char in "*?["):
        raise ValueError("license_path must be a plain repository-relative file path")
    license_section(src)


def check_sources(manifest: dict[str, Any], base_dir: Path, offline_pins: bool = False,
                  coverage: bool = True) -> list[str]:
    """Every problem of the manifest's sources. `coverage` off only where an intake has not yet run (a scaffold)."""
    errors: list[str] = []
    sources = manifest.get("sources", [])
    if not isinstance(sources, list) or not sources:
        return ["sources.json must contain at least one source"]
    seen: set[str] = set()
    for src in sources:
        sid = src.get("id", "unknown") if isinstance(src, dict) else "unknown"
        if not isinstance(src, dict):
            errors.append("[unknown] invalid source entry")
            continue
        if sid in seen:
            errors.append(f"[{sid}] duplicate source id")
            continue
        seen.add(sid)
        try:
            _validate_source_shape(src)
            if offline_pins and isinstance(src.get("repo_url"), str) and src["repo_url"].startswith("https://"):
                continue
            inspect_source(src, base_dir, coverage=coverage)
        except (OSError, ValueError, UnicodeError) as exc:
            errors.append(f"[{sid}] {exc}")
    return errors


def fetch_license_text(src: dict[str, Any], base_dir: Path | None = None) -> str | None:
    license_bytes, _ = inspect_source(src, base_dir or Path.cwd())
    return license_bytes.decode("utf-8-sig") if license_bytes is not None else None


def parse_capabilities(cap_dir: Path) -> list:
    return [parse_capability(p) for p in sorted(cap_dir.glob("*.md"))]
