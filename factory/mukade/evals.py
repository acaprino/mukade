"""Routing eval: the host AI classifies authored cases; Python only validates and compares.

This is the outside-in check that fixtures cannot give: does a real model, reading the
real catalog and rules, route representative requests the way the package's authors
expect? Python never classifies a task here; it prepares the material and scores
explicit decisions with the runtime's own validation.
"""
from __future__ import annotations

import hashlib
import json
from pathlib import Path
import re
from typing import Any, NamedTuple

from . import invocation
from .adapters import _skill_description
from .core import catalog_source_ids, parse_router, validate_plugin_identity
from .delivery import load_delivery, session_text, unregistered_active_hooks, validate_delivery
from .entries import entry_description, load_entries, validate_entries
from .factory import _fresh_workbench, prompts_dir
from .fleet import DEFAULT_SKILL_BUDGET, FleetPackage, FleetSurface, compile_fleet_surface
from .routing import (catalog_digest, catalog_entries, resolve_selection, selection_step_id, validate_classification,
                      step_capability, validate_stack)
from .runtime import compact_catalog
from .sources import parse_capabilities
from .system_section import injected_text

CASES_FILE = "eval-cases.json"
TRIGGER_CASES_FILE = "trigger-eval-cases.json"
_STATUSES = {"selected", "no_match", "needs_clarification"}
_TRIGGER_ACTIONS = {"invoke", "abstain"}


def validate_cases(document: Any, capabilities: list) -> list[str]:
    by_id = {cap.id: cap for cap in capabilities}
    if not isinstance(document, dict) or set(document) != {"cases"} or not isinstance(document["cases"], list) or not document["cases"]:
        return ["eval-cases.json must be an object with a nonempty cases array"]
    errors, seen = [], set()
    for case in document["cases"]:
        if not isinstance(case, dict) or not {"id", "task", "stack_tokens", "expect"} <= set(case) <= {"id", "task", "stack_tokens", "expect", "why", "alternatives"}:
            errors.append("each case requires id, task, stack_tokens, expect and optional why and alternatives")
            continue
        identifier, expect = case["id"], case["expect"]
        if not isinstance(identifier, str) or not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", identifier) or identifier in seen:
            errors.append(f"case id must be unique kebab-case: {identifier}")
            continue
        seen.add(identifier)
        if not isinstance(case["task"], str) or not case["task"].strip():
            errors.append(f"case {identifier}: task must be nonempty")
        if not isinstance(case["stack_tokens"], list) or any(not isinstance(t, str) for t in case["stack_tokens"]):
            errors.append(f"case {identifier}: stack_tokens must be a list of strings")
        if (not isinstance(expect, dict) or not {"status", "capabilities"} <= set(expect) <= {"status", "capabilities", "selections"}
                or not isinstance(expect["status"], str) or expect["status"] not in _STATUSES
                or not isinstance(expect["capabilities"], list)):
            errors.append(f"case {identifier}: expect requires status and capabilities, with optional selections")
            continue
        if bool(expect["capabilities"]) != (expect["status"] == "selected"):
            errors.append(f"case {identifier}: only selected expects capabilities, {expect['status']} expects none")
        for name in expect["capabilities"]:
            if not isinstance(name, str) or name not in by_id:
                errors.append(f"case {identifier}: unknown capability {name}")
        if "selections" in expect:
            try:
                context = {"task": case["task"], "stack_tokens": case["stack_tokens"], "catalog_digest": "eval-validation"}
                _expected_route(case, context, by_id)
            except ValueError as exc:
                errors.append(f"case {identifier}: invalid expected selections: {exc}")
        if "alternatives" in case:
            if not isinstance(case["alternatives"], list) or not case["alternatives"]:
                errors.append(f"case {identifier}: alternatives must be a nonempty list of complete expectations")
            else:
                # Each alternative is one complete expectation, never a mixture
                # of fields from several routes or a nested alternatives tree.
                base = {key: value for key, value in case.items() if key != "alternatives"}
                for index, alternative in enumerate(case["alternatives"], 1):
                    errors.extend(f"alternative {index}: {error}" for error in
                                  validate_cases({"cases": [{**base, "expect": alternative}]}, capabilities))
    return errors


def _expectations(case: dict) -> list[dict]:
    return [case["expect"], *case.get("alternatives", [])]


def _expected_route(case: dict, context: dict, by_id: dict) -> dict:
    """Turn authored rich expectations into a route for the runtime's validators.

    Reasons are validation scaffolding, never classification or model input. Gold
    selections require the same intent, repeated-step and needs contract as a real
    decision; only explanatory prose is omitted from their shorter storage form.
    """
    expect = case["expect"]
    selections = expect["selections"]
    if not isinstance(selections, list):
        raise ValueError("selections must be a list")
    route_selections = []
    for selection in selections:
        if (not isinstance(selection, dict)
                or not {"capability", "intent"} <= set(selection) <= {"capability", "intent", "step_id", "needs"}):
            raise ValueError("each expected selection requires capability and intent, with optional step_id and needs")
        item = {**selection, "reason": "Authored evaluation expectation."}
        if "needs" in selection:
            needs = selection["needs"]
            if not isinstance(needs, list) or any(not isinstance(n, dict) or set(n) != {"requires", "applies"} for n in needs):
                raise ValueError("expected needs must list requires and applies judgments")
            item["needs"] = [{**n, "reason": "Authored evaluation prerequisite judgment."} for n in needs]
        route_selections.append(item)
    if [s["capability"] for s in selections] != expect["capabilities"]:
        raise ValueError("expected selections must match the ordered capabilities")
    return validate_classification({**context, "status": expect["status"], "selections": route_selections,
                                    "reason": "Authored evaluation expectation.",
                                    "questions": ["Authored clarification case."] if expect["status"] == "needs_clarification" else []},
                                   context, by_id)


def _selection_meaning(selections: list[dict]) -> list[dict]:
    """Compare ordered operations and needs, not prose or arbitrary step labels.

    Repeated occurrences retain their position. A true prerequisite reference is
    compared by the occurrence it names, allowing equivalent #n renumbering.
    Runtime validation has already checked the route and its judgments.
    """
    aliases, first, counts = {}, {}, {}
    for selection in selections:
        capability = selection["capability"]
        counts[capability] = counts.get(capability, 0) + 1
        occurrence = f"{capability}#{counts[capability]}"
        aliases[selection_step_id(selection)] = occurrence
        first.setdefault(capability, occurrence)
    result = []
    for selection in selections:
        item = {"capability": selection["capability"], "intent": selection["intent"]}
        if "needs" in selection:
            item["needs"] = sorted(
                ({"requires": aliases.get(n["requires"], first.get(n["requires"], n["requires"]))
                  if n["applies"] else step_capability(n["requires"]), "applies": n["applies"]}
                 for n in selection["needs"]), key=lambda n: n["requires"])
        result.append(item)
    return result


class ClassifierMaterial(NamedTuple):
    """What a classifier is given for any request of a package, and what validates its answer."""
    by_id: dict
    rows: list
    catalog: list
    prompt: str
    digest: str
    conflicts: Any
    delivery: dict | None


def classifier_material(project_root: Path) -> ClassifierMaterial:
    """The package's catalog, rules and permanent policy, and the digest that binds a decision to them.

    Eval cases are not part of it: a request needs no case (the simulator reads this too).
    """
    capabilities = parse_capabilities(project_root / "capabilities")
    by_id = {cap.id: cap for cap in capabilities}
    rows = parse_router(project_root / "ROUTER.md")
    catalog = catalog_entries(rows, by_id)
    prompt = (prompts_dir(project_root) / "classify.md").read_text(encoding="utf-8")
    manifest = json.loads((project_root / "sources.json").read_text(encoding="utf-8"))
    delivery = load_delivery(project_root)
    source_ids = catalog_source_ids(manifest.get("sources", []))
    errors = (unregistered_active_hooks(capabilities) if delivery is None else
              validate_delivery(delivery, capabilities, source_ids))
    if errors:
        raise ValueError("Invalid delivery: " + "; ".join(errors))
    stack = manifest.get("stack") if isinstance(manifest.get("stack"), dict) else {}
    return ClassifierMaterial(by_id, rows, catalog, prompt, catalog_digest(catalog, by_id, prompt, delivery),
                              stack.get("conflicts"), delivery)


def _package(project_root: Path) -> tuple[ClassifierMaterial, list[dict]]:
    material = classifier_material(project_root)
    document = json.loads((project_root / CASES_FILE).read_text(encoding="utf-8"))
    errors = validate_cases(document, list(material.by_id.values()))
    if errors:
        raise ValueError("Invalid eval cases: " + "; ".join(errors))
    # Every authored route's graph must be valid before classifier material is
    # written. Rich gold also supplies intents/needs for full decision validation;
    # legacy gold remains capability-only without inventing those judgments.
    for case in document["cases"]:
        for index, expect in enumerate(_expectations(case)):
            try:
                context = request_context(case["task"], case["stack_tokens"], material.digest, material.conflicts)
                route = (_expected_route({**case, "expect": expect}, context, material.by_id) if "selections" in expect else
                         {"status": expect["status"], "selections": [{"capability": name} for name in expect["capabilities"]]})
                if route["status"] == "selected":
                    route_steps(material, route, set(case["stack_tokens"]))
            except ValueError as exc:
                label = f" alternative {index}" if index else ""
                raise ValueError(f"Invalid eval cases: case {case['id']}{label}: {exc}") from exc
    return material, document["cases"]


def request_context(task: str, stack_tokens, digest: str, conflicts) -> dict:
    """The context one request is classified in: the task, its stack tokens and the catalog's digest."""
    if not isinstance(task, str) or not task.strip():
        raise ValueError("A nonempty task is required for AI classification")
    tokens = list(stack_tokens)
    validate_stack(set(tokens), conflict_groups=conflicts)
    return {"task": task, "stack_tokens": sorted(tokens), "catalog_digest": digest}


def _contexts(cases: list[dict], digest: str, conflicts, *, blind: bool = False) -> dict[str, dict]:
    # Underscores keep aliases disjoint from authored kebab-case IDs; hashing
    # keeps them stable across reordering without exposing the author's hint.
    contexts = {
        ("case_" + hashlib.sha256(case["id"].encode("utf-8")).hexdigest()[:16] if blind else case["id"]):
        request_context(case["task"], case["stack_tokens"], digest, conflicts)
        for case in cases
    }
    if len(contexts) != len(cases):
        raise ValueError("eval case identifiers collide")
    return contexts


def classifier_sections(material: ClassifierMaterial, context_title: str, contexts: dict) -> str:
    """The text every classification reads, in this order: permanent session policy, the context(s), compact catalog, rules."""
    policy = session_text(material.delivery)
    return (
        ("## Permanent session policy\n\n" + policy + "\n\n" if policy else "")
        + f"## {context_title}\n\n```json\n" + json.dumps(contexts, ensure_ascii=False, indent=1) + "\n```\n\n"
        "## Catalog\n\n```json\n" + json.dumps(compact_catalog(material.catalog), ensure_ascii=False, separators=(",", ":")) + "\n```\n\n"
        "## Rules\n\n" + material.prompt
    )


def route_steps(material: ClassifierMaterial, route: dict, stack: set[str]) -> list[str]:
    """The ordered steps (prerequisites added) the runtime plans for a validated `selected` decision."""
    return resolve_selection(material.rows, [selection_step_id(s) for s in route["selections"]], stack, set(),
                             {key: cap.conflicts for key, cap in material.by_id.items()},
                             conflict_groups=material.conflicts)


def prepare_eval(project_root: Path, output_dir: Path) -> Path:
    """Write classifier material with opaque case IDs and no expectations or authored ID mapping."""
    material, cases = _package(project_root)
    contexts = _contexts(cases, material.digest, material.conflicts, blind=True)
    _fresh_workbench(output_dir, {"PROMPT.md", "contexts.json"})
    text = (
        "# Routing eval\n\nClassify each request below independently, exactly as you would at runtime, with the rules and\n"
        "catalog that follow. There is no project to inspect: decide from the request and its stack tokens.\n"
        "Write one JSON file `decisions.json` of the form `{\"decisions\": {\"<case id>\": <classification>}}`, where each\n"
        "classification copies that case's context (task, stack_tokens, catalog_digest) exactly.\n\n"
        + classifier_sections(material, "Cases (context per case id)", contexts)
    )
    (output_dir / "PROMPT.md").write_text(text, encoding="utf-8")
    (output_dir / "contexts.json").write_text(json.dumps(contexts, ensure_ascii=False, indent=1), encoding="utf-8")
    return output_dir


def score_eval(project_root: Path, decisions_path: Path) -> dict[str, Any]:
    """Match a whole authored route: status/capabilities and any declared intents/needs."""
    material, cases = _package(project_root)
    contexts = _contexts(cases, material.digest, material.conflicts)
    document = json.loads(decisions_path.read_text(encoding="utf-8"))
    decisions = document.get("decisions") if isinstance(document, dict) else None
    if not isinstance(decisions, dict):
        raise ValueError("decisions file must be an object with a decisions map")
    blind_contexts = _contexts(cases, material.digest, material.conflicts, blind=True)
    if decisions and set(decisions) <= set(blind_contexts):
        decision_ids = dict(zip(contexts, blind_contexts))
    elif set(decisions) <= set(contexts):
        decision_ids = {identifier: identifier for identifier in contexts}
    else:
        raise ValueError("decision IDs must use one known namespace: prepared opaque IDs or legacy authored IDs; mixed or unknown IDs are not allowed")
    failures = []
    for case in cases:
        identifier, expect = case["id"], case["expect"]
        try:
            decision_id = decision_ids[identifier]
            if decision_id not in decisions:
                raise ValueError("no decision for this case")
            route = validate_classification(decisions[decision_id], contexts[identifier], material.by_id)
            got = [selection["capability"] for selection in route["selections"]]
            if route["status"] == "selected":
                route_steps(material, route, set(case["stack_tokens"]))
            actual = {"status": route["status"], "capabilities": got}
            expectations = _expectations(case)
            if any("selections" in candidate for candidate in expectations):
                actual["selections"] = _selection_meaning(route["selections"])
            if not any(route["status"] == candidate["status"] and got == candidate["capabilities"]
                       and ("selections" not in candidate or actual["selections"] == _selection_meaning(candidate["selections"]))
                       for candidate in expectations):
                failures.append({"id": identifier, "expected": expect, "got": actual,
                                 "reason": route["reason"], **({"alternatives": case["alternatives"]} if "alternatives" in case else {})})
        except ValueError as exc:
            failures.append({"id": identifier, "expected": expect, "error": str(exc),
                             **({"alternatives": case["alternatives"]} if "alternatives" in case else {})})
    return {"total": len(cases), "passed": len(cases) - len(failures), "catalog_digest": material.digest, "failures": failures}


class TriggerMaterial(NamedTuple):
    """Outer-turn host surface (Jump 1): system prompt plus exposed skill names/descriptions, no internal catalog."""
    plugin: dict[str, Any]
    system_prompt: str
    skills: list[dict[str, str]]
    skill_names: frozenset[str]
    digest: str


def _exposed_skills(plugin: dict[str, Any], capabilities: list, entries: list[dict] | None) -> list[dict[str, str]]:
    if not capabilities:
        return []
    skills = [{"name": entry["name"], "description": entry_description(entry)} for entry in (entries or [])]
    skills.append({"name": plugin["command"], "description": _skill_description(plugin, capabilities, entries)})
    return skills


def trigger_material(project_root: Path) -> TriggerMaterial:
    """Build the exact outer-turn surface a host exposes before invoking any skill."""
    manifest = json.loads((project_root / "sources.json").read_text(encoding="utf-8"))
    if not isinstance(manifest, dict) or not isinstance(manifest.get("plugin"), dict):
        raise ValueError("sources.json must be an object with a plugin object")
    plugin = manifest["plugin"]
    plugin_errors = validate_plugin_identity(plugin)
    if plugin_errors:
        raise ValueError("Invalid plugin: " + "; ".join(plugin_errors))
    capabilities = parse_capabilities(project_root / "capabilities")
    entries_doc = load_entries(project_root)
    if entries_doc is not None:
        entry_errors = validate_entries(entries_doc, capabilities, plugin)
        if entry_errors:
            raise ValueError("Invalid entries: " + "; ".join(entry_errors))
    entries = entries_doc["entries"] if entries_doc is not None else None
    delivery = load_delivery(project_root)
    source_ids = {source.get("id") for source in manifest.get("sources", []) if isinstance(source, dict)}
    delivery_errors = (unregistered_active_hooks(capabilities) if delivery is None else
                       validate_delivery(delivery, capabilities, source_ids))
    if delivery_errors:
        raise ValueError("Invalid delivery: " + "; ".join(delivery_errors))
    system_prompt = injected_text(session_text(delivery), plugin, capabilities, entries)
    skills = _exposed_skills(plugin, capabilities, entries)
    return trigger_surface(plugin, system_prompt, skills)


def trigger_surface(plugin: dict, system_prompt: str, skills: list[dict[str, str]]) -> TriggerMaterial:
    payload = json.dumps({"system_prompt": system_prompt, "skills": skills}, sort_keys=True, ensure_ascii=False)
    digest = hashlib.sha256(payload.encode("utf-8")).hexdigest()
    return TriggerMaterial(plugin, system_prompt, skills, frozenset(item["name"] for item in skills), digest)


def _validate_trigger_expect(expect: Any, known_skills: frozenset[str], label: str) -> list[str]:
    if not isinstance(expect, dict) or set(expect) != {"action", "skills"}:
        return [f"{label}: expect requires exactly action and skills"]
    action, skills = expect["action"], expect["skills"]
    if not isinstance(action, str) or action not in _TRIGGER_ACTIONS:
        return [f"{label}: action must be invoke or abstain"]
    if not isinstance(skills, list) or any(not isinstance(s, str) or not s.strip() for s in skills):
        return [f"{label}: skills must be a list of skill names"]
    if len(set(skills)) != len(skills):
        return [f"{label}: duplicate skill in skills"]
    if bool(skills) != (action == "invoke"):
        return [f"{label}: invoke requires nonempty skills and abstain requires empty skills"]
    unknown = sorted(set(skills) - known_skills)
    return [f"{label}: unknown skill {name}" for name in unknown]


def validate_trigger_cases(document: Any, known_skills: frozenset[str]) -> list[str]:
    """Check shape and skill references for Jump-1 trigger-eval-cases.json."""
    if not isinstance(document, dict) or set(document) != {"cases"} or not isinstance(document["cases"], list) or not document["cases"]:
        return ["trigger-eval-cases.json must be an object with a nonempty cases array"]
    errors: list[str] = []
    seen: set[str] = set()
    for case in document["cases"]:
        if not isinstance(case, dict) or not {"id", "task", "expect"} <= set(case) <= {"id", "task", "expect", "why", "alternatives"}:
            errors.append("each trigger case requires id, task, expect and optional why and alternatives")
            continue
        identifier = case["id"]
        if not isinstance(identifier, str) or not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", identifier) or identifier in seen:
            errors.append(f"trigger case id must be unique kebab-case: {identifier}")
            continue
        seen.add(identifier)
        if not isinstance(case["task"], str) or not case["task"].strip():
            errors.append(f"trigger case {identifier}: task must be nonempty")
        if "why" in case and (not isinstance(case["why"], str) or not case["why"].strip()):
            errors.append(f"trigger case {identifier}: why must be nonempty text")
        errors.extend(_validate_trigger_expect(case["expect"], known_skills, f"trigger case {identifier}"))
        if "alternatives" in case:
            alts = case["alternatives"]
            if not isinstance(alts, list) or not alts:
                errors.append(f"trigger case {identifier}: alternatives must be a nonempty list")
            else:
                for idx, alt in enumerate(alts, 1):
                    errors.extend(_validate_trigger_expect(alt, known_skills, f"trigger case {identifier} alternative {idx}"))
    return errors


def _trigger_package(project_root: Path) -> tuple[TriggerMaterial, list[dict]]:
    material = trigger_material(project_root)
    document = json.loads((project_root / TRIGGER_CASES_FILE).read_text(encoding="utf-8"))
    errors = validate_trigger_cases(document, material.skill_names)
    if errors:
        raise ValueError("Invalid trigger eval cases: " + "; ".join(errors))
    return material, document["cases"]


def validate_package_examples(project_root: Path) -> None:
    """Check optional eval suites and example decisions against the candidate catalog."""
    from .guide import _examples

    material = None
    if (project_root / CASES_FILE).is_file():
        material, _ = _package(project_root)
    if (project_root / TRIGGER_CASES_FILE).is_file():
        _trigger_package(project_root)
    if (project_root / "guide-examples.json").is_file():
        material = material or classifier_material(project_root)
        _examples(project_root, material.rows, material.by_id, material.digest, material.conflicts)


def _trigger_contexts(cases: list[dict], digest: str, *, blind: bool = False) -> dict[str, dict[str, str]]:
    contexts = {
        ("case_" + hashlib.sha256(case["id"].encode("utf-8")).hexdigest()[:16] if blind else case["id"]):
        {"task": case["task"], "surface_digest": digest}
        for case in cases
    }
    if len(contexts) != len(cases):
        raise ValueError("trigger eval case identifiers collide")
    return contexts


def prepare_trigger_eval(project_root: Path, output_dir: Path, *, runs: int = 1) -> Path:
    """Write Jump-1 outer-turn trigger eval material: system prompt + exposed skill descriptions only."""
    if type(runs) is not int or runs < 1:
        raise ValueError("runs must be a positive integer")
    material, cases = _trigger_package(project_root)
    contexts = _trigger_contexts(cases, material.digest, blind=True)
    _fresh_workbench(output_dir, {"PROMPT.md", "contexts.json"})
    shape = (
        '`{"decisions": {"<case id>": {"task": "...", "surface_digest": "...", "action": "invoke|abstain", '
        '"skills": ["<skill name>"], "reason": "..."}}}`'
    )
    run_guidance = (
        f"Run this prompt in {runs} SEPARATE, FRESH sessions with zero shared history between trials "
        f"(never generate multiple runs inside one response — autoregressive self-conditioning invalidates variance). "
        f"Save each independent run as `run-1.json` .. `run-{runs}.json` in one directory (each using {shape}) and pass "
        f"that directory to `{invocation.command()} eval score --trigger`, or assemble those separate outputs into `{{\"runs\": [...]}}`.\n"
        if runs > 1 else
        f"Write `decisions.json` in the shape {shape}, copying each case's `task` and `surface_digest` exactly.\n"
    )
    prompt = (
        "# Trigger eval (Jump 1 — outer-turn activation)\n\n"
        "Decide independently for each request whether the host should invoke one or more "
        "listed skills or abstain (handle directly without invoking any skill). You see only the host system prompt "
        "and skill descriptions — do not inspect internal capability bodies.\n"
        f"{run_guidance}\n"
        + (f"## System prompt\n\n{material.system_prompt}\n\n" if material.system_prompt else "")
        + "## Exposed skills\n\n```json\n"
        + json.dumps(material.skills, ensure_ascii=False, indent=2)
        + "\n```\n\n## Cases\n\n```json\n"
        + json.dumps(contexts, ensure_ascii=False, indent=1)
        + "\n```\n"
    )
    (output_dir / "PROMPT.md").write_text(prompt, encoding="utf-8")
    (output_dir / "contexts.json").write_text(
        json.dumps(
            {"runs": runs, "independent_runs_required": runs > 1, "surface_digest": material.digest, "cases": contexts},
            ensure_ascii=False, indent=1,
        ),
        encoding="utf-8",
    )
    return output_dir


def _extract_trigger_runs(document: Any) -> list[dict]:
    if not isinstance(document, dict):
        raise ValueError("trigger decisions file must be a JSON object")
    if "runs" in document:
        runs = document["runs"]
        if not isinstance(runs, list) or not runs or any(not isinstance(item, dict) for item in runs):
            raise ValueError("runs must be a nonempty array of decision maps")
        return runs
    if "decisions" in document and isinstance(document["decisions"], dict):
        return [document["decisions"]]
    raise ValueError("trigger decisions file must contain either runs (array of maps) or decisions (map)")


def _load_trigger_runs(decisions_path: Path) -> list[dict]:
    """Load either a single JSON file (`decisions` or `runs`) or a directory of independent `run-*.json` files."""
    if decisions_path.is_dir():
        def sort_key(path: Path) -> tuple[int, str]:
            match = re.search(r"(\d+)", path.stem)
            return (int(match.group(1)) if match else 0, path.name)

        files = sorted(decisions_path.glob("run-*.json"), key=sort_key)
        if not files:
            raise ValueError(f"trigger decisions directory contains no run-*.json files: {decisions_path}")
        runs: list[dict] = []
        for path in files:
            runs.extend(_extract_trigger_runs(json.loads(path.read_text(encoding="utf-8"))))
        return runs
    return _extract_trigger_runs(json.loads(decisions_path.read_text(encoding="utf-8")))


def _validate_trigger_decision(decision: Any, context: dict[str, str], known_skills: frozenset[str]) -> tuple[str, list[str], str]:
    if not isinstance(decision, dict) or set(decision) != {"task", "surface_digest", "action", "skills", "reason"}:
        raise ValueError("decision requires exactly task, surface_digest, action, skills and reason")
    if decision["task"] != context["task"]:
        raise ValueError("decision task does not match case task")
    if decision["surface_digest"] != context["surface_digest"]:
        raise ValueError("decision surface_digest does not match current exposed surface")
    action, skills, reason = decision["action"], decision["skills"], decision["reason"]
    if not isinstance(action, str) or action not in _TRIGGER_ACTIONS:
        raise ValueError("decision action must be invoke or abstain")
    if not isinstance(skills, list) or any(not isinstance(s, str) or not s.strip() for s in skills):
        raise ValueError("decision skills must be a list of skill names")
    if len(set(skills)) != len(skills):
        raise ValueError("decision skills must not repeat a skill")
    if bool(skills) != (action == "invoke"):
        raise ValueError("invoke requires nonempty skills and abstain requires empty skills")
    unknown = sorted(set(skills) - known_skills)
    if unknown:
        raise ValueError("decision names unknown skill(s): " + ", ".join(unknown))
    if not isinstance(reason, str) or not reason.strip():
        raise ValueError("decision reason must be nonempty text")
    return action, skills, reason


_COUNTERS = ("passed", "triggered", "unscored", "zero_load", "wrong_skill", "umbrella_hijack", "over_trigger",
             "sibling_capture")


def _tally() -> dict[str, int]:
    return dict.fromkeys(_COUNTERS, 0)


def _score_trigger_case(
    case: dict[str, Any],
    runs: list[dict],
    decision_id: str,
    context: dict[str, str],
    known_skills: frozenset[str],
    umbrella: str,
) -> tuple[dict[str, int], list[dict[str, Any]]]:
    expected_options = _expectations(case)
    is_in_scope = case["expect"]["action"] == "invoke"
    allows_umbrella = any(umbrella in cand["skills"] for cand in expected_options)
    tally = _tally()
    run_errors: list[dict[str, Any]] = []
    for run_index, run in enumerate(runs, 1):
        if decision_id not in run:
            tally["unscored"] += 1
            run_errors.append({"run": run_index, "error": "no decision for this case"})
            continue
        try:
            action, skills, reason = _validate_trigger_decision(run[decision_id], context, known_skills)
        except ValueError as exc:
            tally["unscored"] += 1
            run_errors.append({"run": run_index, "error": str(exc)})
            continue
        tally["triggered"] += int(is_in_scope and action == "invoke")
        if any(action == cand["action"] and set(skills) == set(cand["skills"]) for cand in expected_options):
            tally["passed"] += 1
        else:
            tally["zero_load"] += int(is_in_scope and action == "abstain")
            is_wrong_skill = is_in_scope and action == "invoke"
            tally["wrong_skill"] += int(is_wrong_skill)
            tally["umbrella_hijack"] += int(is_wrong_skill and (not allows_umbrella) and (umbrella in skills))
            tally["over_trigger"] += int((not is_in_scope) and action == "invoke")
            run_errors.append({"run": run_index, "got": {"action": action, "skills": skills}, "reason": reason})
    return tally, run_errors


def _decision_ids(runs: list[dict], contexts: dict, blind_contexts: dict) -> dict[str, str]:
    """Which key each case has in the decisions: the prepared opaque ids, or the authored ones."""
    all_keys = {key for run in runs for key in run}
    if all_keys and all_keys <= set(blind_contexts):
        return dict(zip(contexts, blind_contexts))
    if all_keys <= set(contexts):
        return {identifier: identifier for identifier in contexts}
    raise ValueError(
        "decision IDs must use one known namespace: prepared opaque IDs or legacy authored IDs; mixed or unknown IDs "
        "are not allowed"
    )


def _trigger_summary(
    outcomes: list[tuple[str, bool, dict[str, int], dict[str, Any] | None]], runs: int,
) -> dict[str, Any]:
    """The counts and rates of a scored trigger suite, from one `(id, in scope, tally, failure)` per case.

    A decision that is missing or invalid is unscored: it is neither a load nor an abstention, so it counts in
    no rate's numerator. `in_scope_any_trigger_rate` counts the runs in which a skill of the case's scope loaded.
    """
    totals = _tally()
    in_scope_total = out_of_scope_total = in_scope_passed = out_of_scope_passed = 0
    unstable_cases: list[str] = []
    failures: list[dict[str, Any]] = []
    for identifier, is_in_scope, tally, failure in outcomes:
        in_scope_total += int(is_in_scope)
        out_of_scope_total += int(not is_in_scope)
        in_scope_passed += tally["passed"] if is_in_scope else 0
        out_of_scope_passed += 0 if is_in_scope else tally["passed"]
        for key in _COUNTERS:
            totals[key] += tally[key]
        if 0 < tally["passed"] < runs:
            unstable_cases.append(identifier)
        if failure is not None:
            failures.append(failure)
    in_scope_denom, out_of_scope_denom = in_scope_total * runs, out_of_scope_total * runs
    return {
        "passed": len(outcomes) - len(failures),
        "in_scope_total": in_scope_total,
        "in_scope_trigger_rate": round(in_scope_passed / in_scope_denom, 4) if in_scope_denom else None,
        "in_scope_any_trigger_rate": round(totals["triggered"] / in_scope_denom, 4) if in_scope_denom else None,
        "zero_load_count": totals["zero_load"],
        "wrong_skill_count": totals["wrong_skill"],
        "umbrella_hijack_count": totals["umbrella_hijack"],
        "sibling_capture_count": totals["sibling_capture"],
        "out_of_scope_total": out_of_scope_total,
        "out_of_scope_avoidance_rate": round(out_of_scope_passed / out_of_scope_denom, 4) if out_of_scope_denom else None,
        "over_trigger_count": totals["over_trigger"],
        "unscored_decision_count": totals["unscored"],
        "unstable_cases": unstable_cases, "failures": failures,
    }


def score_trigger_eval(project_root: Path, decisions_path: Path) -> dict[str, Any]:
    """Score single-run or multi-run Jump-1 trigger decisions, separating zero-load, wrong-skill/hijack and over-triggering."""
    material, cases = _trigger_package(project_root)
    contexts = _trigger_contexts(cases, material.digest)
    runs = _load_trigger_runs(decisions_path)
    decision_ids = _decision_ids(runs, contexts, _trigger_contexts(cases, material.digest, blind=True))
    umbrella = material.plugin["command"]
    outcomes = []
    for case in cases:
        identifier = case["id"]
        tally, run_errors = _score_trigger_case(
            case, runs, decision_ids[identifier], contexts[identifier], material.skill_names, umbrella,
        )
        failure = None if tally["passed"] == len(runs) else {
            "id": identifier, "expected": case["expect"], "pass_count": tally["passed"], "runs": len(runs),
            "run_failures": run_errors,
            **({"alternatives": case["alternatives"]} if "alternatives" in case else {}),
        }
        outcomes.append((identifier, case["expect"]["action"] == "invoke", tally, failure))
    summary = _trigger_summary(outcomes, len(runs))
    del summary["sibling_capture_count"]  # one package has no sibling
    return {"runs": len(runs), "total": len(cases), "surface_digest": material.digest, **summary}


def _fleet_trigger_cases(
    surface: FleetSurface,
    cases_path: Path | None,
) -> list[tuple[FleetPackage | None, dict[str, Any]]]:
    if cases_path is not None:
        document = json.loads(Path(cases_path).read_text(encoding="utf-8"))
        errors = validate_trigger_cases(document, surface.skill_names)
        if errors:
            raise ValueError("Invalid fleet trigger eval cases: " + "; ".join(errors))
        return [(None, dict(case)) for case in document["cases"]]

    combined: list[tuple[FleetPackage | None, dict[str, Any]]] = []
    for pkg in surface.packages:
        suite_path = pkg.root / TRIGGER_CASES_FILE
        if not suite_path.is_file():
            continue
        document = json.loads(suite_path.read_text(encoding="utf-8"))
        errors = validate_trigger_cases(document, pkg.unfolded_skill_names)
        if errors:
            raise ValueError(f"Invalid trigger eval cases in {pkg.slug}: " + "; ".join(errors))
        for case in document["cases"]:
            combined.append((pkg, {**case, "id": f"{pkg.slug}:{case['id']}"}))
    if not combined:
        raise ValueError(
            "fleet has no trigger-eval-cases.json files; pass --cases or add per-package trigger-eval-cases.json"
        )
    return combined


def _projected_expectation(expect: dict[str, Any], pkg: FleetPackage, *, folded: bool) -> dict[str, Any]:
    if expect["action"] == "abstain" or not (folded and pkg.entries):
        return expect
    return {"action": "invoke", "skills": [pkg.command]}


def _fleet_eval_prompt(surface: FleetSurface, contexts: dict[str, dict[str, str]], runs: int) -> str:
    shape = (
        '`{"decisions": {"<case id>": {"task": "...", "surface_digest": "...", "action": "invoke|abstain", '
        '"skills": ["<skill name>"], "reason": "..."}}}`'
    )
    run_guidance = (
        f"Run this prompt in {runs} SEPARATE, FRESH sessions with zero shared history between trials "
        f"(never generate multiple runs inside one response — autoregressive self-conditioning invalidates variance). "
        f"Save each independent run as `run-1.json` .. `run-{runs}.json` in one directory (each using {shape}) and pass "
        f'that directory to `{invocation.command()} eval score --trigger --fleet`, or assemble those separate outputs into `{{"runs": [...]}}`.\n'
        if runs > 1
        else f"Write `decisions.json` in the shape {shape}, copying each case's `task` and `surface_digest` exactly.\n"
    )
    return (
        "# Fleet trigger eval (Jump 1 — multi-plugin outer-turn activation)\n\n"
        "Decide independently for each request whether the host should invoke one or more "
        "listed skills (including co-invoking multiple skills across domains when a request or symptom touches more "
        "than one domain) or abstain. You see only the host system prompt and skill descriptions — do not inspect "
        "internal capability bodies.\n"
        f"{run_guidance}\n"
        + (f"## System prompt\n\n{surface.system_prompt}\n\n" if surface.system_prompt else "")
        + "## Exposed skills\n\n```json\n"
        + json.dumps(list(surface.skills), ensure_ascii=False, indent=2)
        + "\n```\n\n## Cases\n\n```json\n"
        + json.dumps(contexts, ensure_ascii=False, indent=1)
        + "\n```\n"
    )


def prepare_fleet_trigger_eval(
    targets: list[Path | FleetPackage] | tuple[Path | FleetPackage, ...],
    output_dir: Path,
    *,
    runs: int = 1,
    budget: int = DEFAULT_SKILL_BUDGET,
    unmanaged_skills: int = 0,
    cases_path: Path | None = None,
    cache_root: Path | None = None,
) -> Path:
    """Write Jump-1 outer-turn trigger eval material for a multi-package Fleet Surface."""
    if not isinstance(runs, int) or isinstance(runs, bool) or runs < 1:
        raise ValueError("runs must be a positive integer")
    surface = compile_fleet_surface(
        targets, budget=budget, unmanaged_skills=unmanaged_skills, cache_root=cache_root
    )
    tagged_cases = _fleet_trigger_cases(surface, cases_path)
    contexts = _trigger_contexts([case for _, case in tagged_cases], surface.digest, blind=True)
    _fresh_workbench(output_dir, {"PROMPT.md", "contexts.json"})
    (output_dir / "PROMPT.md").write_text(_fleet_eval_prompt(surface, contexts, runs), encoding="utf-8")
    (output_dir / "contexts.json").write_text(
        json.dumps(
            {
                "runs": runs,
                "independent_runs_required": runs > 1,
                "folded": surface.folded,
                "budget": surface.budget,
                "unmanaged_skills": surface.unmanaged_skills,
                "unfolded_mukade_skills": surface.unfolded_mukade_skills,
                "packages": [pkg.slug for pkg in surface.packages],
                "surface_digest": surface.digest,
                "cases": contexts,
            },
            ensure_ascii=False,
            indent=1,
        ),
        encoding="utf-8",
    )
    return output_dir


def _score_exact_fleet_run(
    action: str,
    skills: list[str],
    expected_options: list[dict[str, Any]],
    *,
    is_in_scope: bool,
    folded: bool,
    umbrellas: set[str],
    allowed_umbrellas: set[str],
) -> dict[str, int]:
    tally = _tally()
    tally["triggered"] = int(is_in_scope and action == "invoke")
    if any(action == cand["action"] and set(skills) == set(cand["skills"]) for cand in expected_options):
        tally["passed"] = 1
        return tally
    tally["zero_load"] = int(is_in_scope and action == "abstain")
    is_wrong = is_in_scope and action == "invoke"
    tally["wrong_skill"] = int(is_wrong)
    tally["umbrella_hijack"] = int(is_wrong and (not folded) and bool((set(skills) & umbrellas) - allowed_umbrellas))
    tally["over_trigger"] = int((not is_in_scope) and action == "invoke")
    return tally


def _score_projected_fleet_run(
    action: str,
    got_pkg: set[str],
    origin_pkg: FleetPackage,
    expected_options: list[dict[str, Any]],
    *,
    is_in_scope: bool,
    folded: bool,
    allows_pkg_umbrella: bool,
) -> dict[str, int]:
    """One run of a package's own case, read on that package's skills alone.

    When the package's case is in scope and the host loads none of its skills, two things can have happened and
    they are counted apart: the host abstained (`zero_load`), or it invoked only skills of other packages
    (`sibling_capture`), which is the crowding-out a fleet is evaluated for.
    """
    tally = _tally()
    tally["triggered"] = int(is_in_scope and bool(got_pkg))
    matched = any(
        (not got_pkg)
        if cand["action"] == "abstain"
        else got_pkg == ({origin_pkg.command} if (folded and origin_pkg.entries) else set(cand["skills"]))
        for cand in expected_options
    )
    if matched:
        tally["passed"] = 1
    elif not is_in_scope:
        tally["over_trigger"] = 1
    elif not got_pkg:
        tally["sibling_capture" if action == "invoke" else "zero_load"] = 1
    else:
        tally["wrong_skill"] = 1
        tally["umbrella_hijack"] = int(
            (not folded) and bool(origin_pkg.entries) and (not allows_pkg_umbrella) and (origin_pkg.command in got_pkg)
        )
    return tally


def _score_fleet_case(
    origin_pkg: FleetPackage | None,
    case: dict[str, Any],
    runs: list[dict],
    decision_id: str,
    context: dict[str, str],
    surface: FleetSurface,
) -> tuple[dict[str, int], list[dict[str, Any]]]:
    expected_options = _expectations(case)
    is_in_scope = case["expect"]["action"] == "invoke"
    totals = _tally()
    run_errors: list[dict[str, Any]] = []
    umbrellas = {pkg.command for pkg in surface.packages if pkg.entries}
    allowed_umbrellas = {u for cand in expected_options for u in cand["skills"] if u in umbrellas}
    pkg_exposed = origin_pkg.exposed_skill_names(folded=surface.folded) if origin_pkg is not None else frozenset()
    allows_pkg_umbrella = (
        any(origin_pkg.command in cand["skills"] for cand in expected_options) if origin_pkg is not None else False
    )

    for run_index, run in enumerate(runs, 1):
        if decision_id not in run:
            totals["unscored"] += 1
            run_errors.append({"run": run_index, "error": "no decision for this case"})
            continue
        try:
            action, skills, reason = _validate_trigger_decision(run[decision_id], context, surface.skill_names)
        except ValueError as exc:
            totals["unscored"] += 1
            run_errors.append({"run": run_index, "error": str(exc)})
            continue
        if origin_pkg is None:
            tally = _score_exact_fleet_run(
                action,
                skills,
                expected_options,
                is_in_scope=is_in_scope,
                folded=surface.folded,
                umbrellas=umbrellas,
                allowed_umbrellas=allowed_umbrellas,
            )
            got_payload: dict[str, Any] = {"action": action, "skills": skills}
        else:
            got_pkg = set(skills) & pkg_exposed
            tally = _score_projected_fleet_run(
                action,
                got_pkg,
                origin_pkg,
                expected_options,
                is_in_scope=is_in_scope,
                folded=surface.folded,
                allows_pkg_umbrella=allows_pkg_umbrella,
            )
            got_payload = {"action": action, "skills": skills, "package_skills": sorted(got_pkg)}
        for key in _COUNTERS:
            totals[key] += tally[key]
        if not tally["passed"]:
            run_errors.append({"run": run_index, "got": got_payload, "reason": reason})
    return totals, run_errors


def _format_fleet_failure(
    case: dict[str, Any],
    origin_pkg: FleetPackage | None,
    *,
    folded: bool,
    pass_count: int,
    total_runs: int,
    run_errors: list[dict[str, Any]],
) -> dict[str, Any]:
    expect = case["expect"]
    shown_expect = _projected_expectation(expect, origin_pkg, folded=folded) if origin_pkg is not None else expect
    failure: dict[str, Any] = {
        "id": case["id"],
        "expected": shown_expect,
        "pass_count": pass_count,
        "runs": total_runs,
        "run_failures": run_errors,
    }
    if "alternatives" in case:
        failure["alternatives"] = [
            _projected_expectation(alt, origin_pkg, folded=folded) if origin_pkg is not None else alt
            for alt in case["alternatives"]
        ]
    return failure


def score_fleet_trigger_eval(
    targets: list[Path | FleetPackage] | tuple[Path | FleetPackage, ...],
    decisions_path: Path,
    *,
    budget: int = DEFAULT_SKILL_BUDGET,
    unmanaged_skills: int = 0,
    cases_path: Path | None = None,
    cache_root: Path | None = None,
) -> dict[str, Any]:
    """Score single-run or multi-run Jump-1 trigger decisions across a compiled Fleet Surface."""
    surface = compile_fleet_surface(
        targets, budget=budget, unmanaged_skills=unmanaged_skills, cache_root=cache_root
    )
    tagged_cases = _fleet_trigger_cases(surface, cases_path)
    cases = [case for _, case in tagged_cases]
    contexts = _trigger_contexts(cases, surface.digest)
    runs = _load_trigger_runs(decisions_path)
    decision_ids = _decision_ids(runs, contexts, _trigger_contexts(cases, surface.digest, blind=True))
    outcomes = []
    for origin_pkg, case in tagged_cases:
        identifier = case["id"]
        tally, run_errors = _score_fleet_case(
            origin_pkg, case, runs, decision_ids[identifier], contexts[identifier], surface
        )
        failure = None if tally["passed"] == len(runs) else _format_fleet_failure(
            case,
            origin_pkg,
            folded=surface.folded,
            pass_count=tally["passed"],
            total_runs=len(runs),
            run_errors=run_errors,
        )
        outcomes.append((identifier, case["expect"]["action"] == "invoke", tally, failure))
    return {
        "runs": len(runs),
        "total": len(cases),
        "folded": surface.folded,
        "budget": surface.budget,
        "unmanaged_skills": surface.unmanaged_skills,
        "unfolded_mukade_skills": surface.unfolded_mukade_skills,
        "packages": [pkg.slug for pkg in surface.packages],
        "surface_digest": surface.digest,
        **_trigger_summary(outcomes, len(runs)),
    }
