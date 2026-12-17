"""The Muro system section: what every built plugin adds to the host's system prompt by itself (ADR-0037).

Owner, 2026-11-27: "ogni plugin o muro comunque dovrebbero iniettare automaticamente anche una parte di system
prompt per guidare bene l'uso. Chiamato muro system". Session text acts before any skill is chosen; a skill's
description acts only when the host thinks of looking for one, and live runs of the same day found the package
unused in half the requests and its follow-ups done by hand.

The section is written from the package's data alone: its skills, the titles of the capabilities each one covers
and the names it absorbs. Python adds no meaning of its own. It goes before the session text the package's
delivery document declares, through the same channel on every host.
"""
from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

_MAP_ID_RE = re.compile(r"^[0-9a-f]{32}$")
_STEP_REF_RE = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*(?:#[1-9][0-9]*)?$")
_MAX_PLAN_STEPS = 25
_REMINDER_ENTRY_CAP = 8
_REMINDER_SHOWN = 6

WORKING_DIRECTORY = (
    "Work in the current checkout. Reuse its dependencies and valid build outputs, and run checks scoped to the task. "
    "If the user explicitly requests an isolated checkout, use a Git worktree. "
    "For that request, reuse the worktree already assigned to this task. If a new worktree is needed, use the host's native "
    "Git worktree tool when available, or run `git worktree add` if the host has no such tool. "
    "Use one directory in system temp only when a tool needs scratch files. When the task ends or fails, remove only "
    "the scratch files you created in that directory. The coordinator's state directory is reserved for its own metadata."
)


def capability_title(capability: Any) -> str:
    """The capability's own first heading, as its body names it; its id when it has none."""
    return next((line[2:].strip() for line in capability.body.splitlines() if line.startswith("# ")), capability.id)


def system_section(plugin: dict[str, Any], capabilities: list, entries: list | None) -> str:
    """The Muro system text of one package; empty for a package with no skill to invoke."""
    if not capabilities:
        return ""
    name, command = plugin["name"], plugin["command"]
    titles = {cap.id: capability_title(cap) for cap in capabilities}
    lines = [f"# Muro system: {name}", "",
             f"{name} is a plugin built with Muro. It is installed so that the work of the skills and plugins it "
             "absorbs is done with them, through these skills:", ""]
    if entries:
        for entry in entries:
            covered = "; ".join(titles.get(identifier, identifier) for identifier in entry["capabilities"])
            lines.append(f"- `{entry['name']}`: {covered}")
        lines.append(f"- `{command}`: the whole catalog, when the work spans several of the skills above or none "
                     "of them fits")
    else:
        lines.append(f"- `{command}`: " + "; ".join(titles[cap.id] for cap in capabilities))
    rules = [
        "Before you do work one of these skills covers, invoke that skill: when the work is the request, when "
        "it comes up inside a larger task, and for each later change to it. Do not do it by hand first. "
        "Skip invocation only for a trivial, self-contained edit whose exact change the user already specified "
        "and that needs none of a skill's method, craft or coordination."
    ]
    if entries:
        rules.append("When the result needs coordination, name every one of these skills the result needs "
                     "in the first call. For an independent request, follow the selected skill's own procedure.")
    rules.append(WORKING_DIRECTORY)
    rules.append("Tell the user about the work and its choices, not about skills, plans or steps.")
    if any(isinstance(item, str) and item.strip() for item in plugin.get("replaces", [])):
        rules.append(f"Do not invoke a skill or plugin that {name} absorbs: the skills above stand in for it.")
    lines.append("")
    lines += [f"{number}. {rule}" for number, rule in enumerate(rules, 1)]
    return "\n".join(lines) + "\n"


def injected_text(session: str, plugin: dict[str, Any], capabilities: list, entries: list | None) -> str:
    """Everything a release adds to the host's system prompt: the Muro system, then the declared session text."""
    system = system_section(plugin, capabilities, entries)
    if system and session.strip():
        return system + "\n" + session
    return system or session


def turn_reminder(plugin: dict[str, Any], capabilities: list, entries: list | None) -> str:
    """Concise one-line turn-local reminder built purely from package metadata (empty without skills)."""
    if not capabilities:
        return ""
    name, command = plugin["name"], plugin["command"]
    if entries:
        names = [entry["name"] for entry in entries]
        if len(names) > _REMINDER_ENTRY_CAP:
            listed = ", ".join(names[:_REMINDER_SHOWN]) + f" (+{len(names) - _REMINDER_SHOWN} more)"
        else:
            listed = ", ".join(names)
        return (
            f"Muro reminder ({name}): invoke matching skill(s) before covered work "
            f"({listed}; multi-area: {command}); skip only for trivial user-specified edits."
        )
    return (
        f"Muro reminder ({name}): invoke `{command}` before covered work; "
        "skip only for trivial user-specified edits."
    )


def active_state_anchor(state_dir: Path, name: str, *, catalog_digest: str | None = None) -> str:
    """One-line anchor for an active coordinator map in state_dir/state.json, or empty if none is active.

    Validates strict schema v2 structural invariants and omits free-form workspace text so an untrusted
    repository cannot inject arbitrary prompt instructions through a crafted state.json file.
    """
    state_path = state_dir / "state.json"
    try:
        state = json.loads(state_path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return ""
    if not isinstance(state, dict) or state.get("schema_version") != 2 or state.get("map_status") != "active":
        return ""
    map_id, plan = state.get("map_id"), state.get("plan")
    if not isinstance(map_id, str) or not _MAP_ID_RE.fullmatch(map_id):
        return ""
    if catalog_digest is not None:
        classification = state.get("classification")
        if not isinstance(classification, dict) or classification.get("catalog_digest") != catalog_digest:
            return ""
    if (not isinstance(plan, list) or not (1 <= len(plan) <= _MAX_PLAN_STEPS)
            or any(not isinstance(step, str) or not _STEP_REF_RE.fullmatch(step) for step in plan)):
        return ""
    outputs = state.get("outputs", {})
    if not isinstance(outputs, dict):
        return ""
    steps = ", ".join(plan)
    return (
        f"Active {name} map {map_id}: plan {steps} "
        f"({len(outputs)} outputs recorded). Run resume or amend before changing plan."
    )
