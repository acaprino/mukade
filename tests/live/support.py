"""Publish the last passing version and the most recent attempt for each host after a live run."""

from pathlib import Path
import fcntl
import json
import os
import re
import tempfile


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


def update(records, harnesses, directory):
    directory.mkdir(parents=True, exist_ok=True)
    fd = os.open(directory, os.O_RDONLY)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX)
        _update_locked(records, harnesses, directory)
    finally:
        os.close(fd)


def _update_locked(records, harnesses, directory):
    state_file = directory / "harness-support.json"
    state = json.loads(state_file.read_text()) if state_file.exists() else {}
    for hid, record in records.items():
        row = state.setdefault(hid, {})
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
                r"/tmp/suite-live-[^/\s]+", "<temporary home>", record["error"].splitlines()[0]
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
        "Linux live tests of Vago and Mukade discovery, Sigrid plugin installation and removal, Muro Sync, and host startup and shutdown. A passing run includes every lifecycle stage. The last successful version is retained when a newer run fails.",
        "",
        "| Harness | Highest verified version | Verified on | Last attempt | Result |",
        "|---|---|---|---|---|",
    ]
    for hid, h in harnesses.items():
        row = state.get(hid, {})
        good, attempt = row.get("verified", {}), row.get("attempt", {})
        label = " ".join(filter(None, [attempt.get("date"), attempt.get("version")]))
        result = attempt.get("status", "pending")
        if attempt.get("failure"):
            result += " — " + attempt["failure"].replace("|", "/")
        lines.append(
            f"| {h['display']} | {good.get('version', '—')} | {good.get('date', '—')} | {label or '—'} | {result} |"
        )
    lines += [
        "",
        "The terminal or protocol test starts each host in an isolated home. Claude Code uses MCP and DeepSeek uses ACP. The other hosts run in a pseudoterminal. The suite checks for surviving processes after shutdown.",
        "",
        "See the [runner and checkout requirements](../live-tests.md#cross-application-lifecycle) and the [completed stages per version](harness-support.json). Windows desktop and credentialed model use have separate verification records.",
        "",
    ]
    atomic(state_file, json.dumps(state, indent=2, ensure_ascii=False) + "\n")
    atomic(directory / "harness-support.md", "\n".join(lines))
