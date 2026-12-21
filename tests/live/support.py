"""Publish the last passing version and the most recent attempt for each host after a live run."""

from contextlib import contextmanager
from pathlib import Path
import json
import os
import re
import tempfile
import time

try:
    import fcntl
except ImportError:  # Windows
    fcntl = None
    import msvcrt

# Linux rows stay at the top level of each host (the record's first shape); other platforms have a key of their own.
PLATFORMS = {"Linux": None, "Windows": "windows"}


def version_key(version):
    numbers, _, prerelease = version.partition("-")
    parts = tuple(map(int, numbers.split(".")))
    return (
        parts,
        not bool(prerelease),
        tuple((0, int(p)) if p.isdigit() else (1, p) for p in prerelease.split(".")),
    )


def atomic(path, content):
    with tempfile.NamedTemporaryFile(mode="w", dir=path.parent, encoding="utf-8", delete=False) as file:
        file.write(content)
    os.replace(file.name, path)


@contextmanager
def _locked(directory):
    if fcntl:
        fd = os.open(directory, os.O_RDONLY)
        try:
            fcntl.flock(fd, fcntl.LOCK_EX)
            yield
        finally:
            os.close(fd)
        return
    # Windows cannot lock a folder: a lock file in it, held for the whole update.
    with open(directory / ".harness-support.lock", "a+b") as file:
        while True:
            try:
                msvcrt.locking(file.fileno(), msvcrt.LK_NBLCK, 1)
                break
            except OSError:
                time.sleep(0.05)
        try:
            yield
        finally:
            file.seek(0)
            msvcrt.locking(file.fileno(), msvcrt.LK_UNLCK, 1)


def update(records, harnesses, directory, platform="Linux"):
    directory.mkdir(parents=True, exist_ok=True)
    with _locked(directory):
        _update_locked(records, harnesses, directory, platform)


def _row(state, hid, platform):
    row = state.setdefault(hid, {})
    key = PLATFORMS[platform]
    return row.setdefault(key, {}) if key else row


def _update_locked(records, harnesses, directory, platform):
    state_file = directory / "harness-support.json"
    state = json.loads(state_file.read_text(encoding="utf-8")) if state_file.exists() else {}
    for hid, record in records.items():
        row = _row(state, hid, platform)
        row["attempt"] = {
            "date": record["date"],
            "version": record.get("version"),
            "status": record["status"],
            "steps": record["steps"],
        }
        if record.get("archive"):
            row["attempt"]["archive"] = record["archive"]
        # Keep machine-local output and paths in the run report.
        if record.get("error"):
            row["attempt"]["failure"] = re.sub(
                r"(/tmp/|[A-Za-z]:\\[^\s]*\\)suite-live-[^/\\\s]+", "<temporary home>", record["error"].splitlines()[0]
            )[:200]
        old = row.get("verified")
        if (
            record["status"] == "passed"
            and "temporary installation" in record["steps"]
            and (old is None or version_key(old["version"]) <= version_key(record["version"]))
        ):
            row["verified"] = {"version": record["version"], "date": record["date"], "steps": record["steps"]}
            if "archive" in record:
                row["verified"]["archive"] = record["archive"]
    lines = [
        "# Harness compatibility",
        "",
        "Live tests of Vago and Mukade discovery, Sigrid plugin installation and removal, Mukade Sync, and host startup and shutdown, on Linux and on Windows. A passing run includes every lifecycle stage. The last successful version is retained when a newer run fails.",
        "",
        "| Harness | Platform | Highest verified version | Verified on | Last attempt | Result |",
        "|---|---|---|---|---|---|",
    ]
    for hid, h in harnesses.items():
        for name, key in PLATFORMS.items():
            row = state.get(hid, {})
            row = row.get(key, {}) if key else row
            if key and not row:
                continue
            good, attempt = row.get("verified", {}), row.get("attempt", {})
            label = " ".join(filter(None, [attempt.get("date"), attempt.get("version")]))
            result = attempt.get("status", "pending")
            if attempt.get("failure"):
                result += " — " + attempt["failure"].replace("|", "/")
            lines.append(
                f"| {h['display']} | {name} | {good.get('version', '—')} | {good.get('date', '—')} | {label or '—'} | {result} |"
            )
    lines += [
        "",
        "The terminal or protocol test starts each host in an isolated home. Claude Code uses MCP and DeepSeek uses ACP. The other hosts run in a pseudoterminal (a ConPTY on Windows, closed as a person closes the terminal). The suite checks for surviving processes after shutdown: on Windows every command runs in a Job Object of its own.",
        "",
        "See the [runner and checkout requirements](../live-tests.md#cross-application-lifecycle) and the [completed stages per version](harness-support.json). The packaged Windows applications and credentialed model use have separate verification records.",
        "",
    ]
    atomic(state_file, json.dumps(state, indent=2, ensure_ascii=False) + "\n")
    atomic(directory / "harness-support.md", "\n".join(lines))
