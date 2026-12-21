"""Source-backed session tests. Hosts judge behavior. Python checks provenance, coverage and observations."""
from __future__ import annotations

import hashlib
import json
import re
from pathlib import Path

from . import evals
from .delivery import session_text
from .factory import _fresh_workbench
from .fleet import compile_fleet_surface

CASES_FILE = "context-eval-cases.json"


def _digest(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def _read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def _text(value):
    return isinstance(value, str) and bool(value.strip())


def _require(ok, message):
    if not ok:
        raise ValueError(f"Context eval: {message}")


def _sources(material):
    return {d["source"] for d in (material.delivery or {}).get("decisions", []) if d["form"] == "always-on"}


def coverage(material, routes, surface, triggers):
    """Count only declared expectations, including complete alternatives. Never classify the task."""
    intents = {(cap.id, intent["id"]) for cap in material.by_id.values() for intent in cap.intents}
    needs = {(cap.id, n["capability"], applies) for cap in material.by_id.values()
             for n in cap.needs for applies in (True, False)}
    statuses = {"no_match", "needs_clarification"} if material.by_id else set()
    legacy = set()
    for case in routes:
        for expected in evals._expectations(case):
            statuses.discard(expected["status"])
            if expected["status"] == "selected" and "selections" not in expected:
                legacy.add(case["id"])
            for step in expected.get("selections", []):
                intents.discard((step["capability"], step["intent"]))
                for need in step.get("needs", []):
                    needs.discard((step["capability"], need["requires"], need["applies"]))
    entries = set(surface.skill_names)
    if len(entries) > 1:
        entries.discard(surface.plugin["command"])
    abstain = bool(entries)
    for case in triggers:
        for expected in evals._expectations(case):
            entries.difference_update(expected["skills"])
            if expected["action"] == "abstain":
                abstain = False
    return dict(missing_intents=sorted(intents), missing_needs=sorted(needs),
                missing_statuses=sorted(statuses), missing_entries=sorted(entries),
                missing_abstain=abstain, implicit_routes=sorted(legacy))


def _local(root, parts):
    path = root
    for part in parts:
        _require(":" not in part, "invalid reference path")
        path = path / part
        _require(not path.is_symlink(), f"linked reference {path.name}")
    return path


def _reference(root, name):
    """Read packaged evidence, or the matching prepared intake before the first pack."""
    parts = name.split("/")
    _require("\\" not in name and not any(p in {"", ".", ".."} for p in parts), "invalid reference path")
    path = _local(root, parts)
    if parts[0] == "inputs" and len(parts) >= 3:
        source = parts[1]
        if not path.is_file():
            intake = _local(root, [".mukade", "factory", "intake", source])
            if not intake.exists():
                intake = _local(root, [".muro", "factory", "intake", source])
            record = _local(intake, ["source.json"])
            _require(record.is_file(), f"missing evidence {name}, prepare intake for {source}")
            pin = _read(record)
            manifest = _read(root / "sources.json")
            _require(isinstance(pin, dict) and pin.get("id") == source and pin.get("commit") and
                     pin in manifest.get("sources", []), f"stale intake for {source}")
            path = _local(intake, ["files", *parts[2:]])
    elif parts[0] == "custom-instructions" and len(parts) >= 2 and name.endswith(".md"):
        source = name
    else:
        raise ValueError("Context eval: expected a pinned input or custom instruction")
    _require(path.is_file(), f"missing evidence {name}")
    return source, path.read_text(encoding="utf-8")


def _contrasts(rows, material, routes):
    """Require one named boundary per intent. The author explains why the requests are neighbors."""
    _require(isinstance(rows, list), "contrasts must be an array")
    required = {(c.id, i["id"]) for c in material.by_id.values() for i in c.intents}
    by_id = {case["id"]: case for case in routes}
    seen = set()
    for row in rows:
        keys = {"capability", "intent", "positive", "negative", "why"}
        _require(isinstance(row, dict) and set(row) == keys and all(_text(v) for v in row.values()),
                 "invalid intent contrast")
        pair = row["capability"], row["intent"]
        for role in ("positive", "negative"):
            ref = row[role]
            _require(ref in by_id, f"unknown {role} route {ref}")
            outcomes = [any((step["capability"], step["intent"]) == pair for step in exp.get("selections", []))
                        for exp in evals._expectations(by_id[ref])]
            _require(all(outcomes) if role == "positive" else not any(outcomes),
                     f"{ref} is not an unambiguous {role} for {pair}")
        positive, negative = by_id[row["positive"]], by_id[row["negative"]]
        _require((positive["task"], sorted(positive["stack_tokens"])) !=
                 (negative["task"], sorted(negative["stack_tokens"])), "identical contrast inputs")
        seen.add(pair)
    _require(not (required - seen), f"missing intent contrasts {sorted(required - seen)}")


def validate(document, material, routes, triggers, evidence_root):
    """Check independent quotes and the reviewed session text, including any coexistence lines."""
    policy = session_text(material.delivery)
    _require(isinstance(document, dict) and set(document) == {"policy_sha256", "contrasts", "cases"}
             and isinstance(document["cases"], list), "expected policy_sha256, contrasts and cases")
    _contrasts(document["contrasts"], material, routes)
    _require(document["policy_sha256"] == _digest(policy), "policy changed, review scope and exceptions again")
    sources = _sources(material)
    covered, seen, activations = set(), set(), set()
    trigger_by_id = {c["id"]: c for c in triggers}
    for case in document["cases"]:
        fields = {"id", "path", "quote", "rule", "turns"}
        _require(isinstance(case, dict) and set(case) == fields
                 and all(_text(case[k]) for k in fields - {"turns"}), "invalid case fields")
        key = case["id"]
        _require(re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", key) and key not in seen, f"invalid or repeated id {key}")
        seen.add(key)
        source, original = _reference(evidence_root, case["path"])
        _require(source in sources, f"{key} lost always-on source {source}")
        _require(" ".join(case["quote"].split()) in " ".join(original.split()), f"{key} missing original quote")
        _require(case["rule"] in policy, f"{key} missing delivered rule")
        turns = case["turns"]
        _require(isinstance(turns, list) and len(turns) >= 2, f"{key} needs a follow-up")
        for turn in turns:
            _require(isinstance(turn, dict) and {"prompt", "expect", "applies"} <= set(turn)
                     <= {"prompt", "expect", "applies", "trigger"} and _text(turn["prompt"])
                     and _text(turn["expect"]) and isinstance(turn["applies"], bool), f"{key} invalid turn")
            if "trigger" in turn:
                ref = turn["trigger"]
                _require(_text(ref) and ref in trigger_by_id and trigger_by_id[ref]["task"] == turn["prompt"],
                         f"{key} requires a matching trigger case and prompt")
                actions = {exp["action"] for exp in evals._expectations(trigger_by_id[ref])}
                if len(actions) == 1:
                    activations.update(actions)
            if turn["applies"]:
                covered.add(source)
    _require(covered == sources, f"untested always-on sources {sorted(sources - covered)}")
    if sources and material.by_id:
        _require(activations == {"invoke", "abstain"}, "link both an invocation and an abstention to session turns")
    return dict(status="validated", contrasts=len(document["contrasts"]), sources=sorted(covered), cases=len(seen),
                turns=sum(len(c["turns"]) for c in document["cases"]), behavior="unobserved")


def inspect_suites(root, *, cases=None, strict=False, evidence_root=None):
    material, routes = (evals._package(root) if (root / evals.CASES_FILE).is_file()
                        else (evals.classifier_material(root), []))
    surface, triggers = (evals._trigger_package(root) if (root / evals.TRIGGER_CASES_FILE).is_file()
                         else (evals.trigger_material(root), []))
    gaps = coverage(material, routes, surface, triggers)
    path = cases or root / CASES_FILE
    expected = sorted(_sources(material))
    report = dict(status="unreviewed" if expected else "no session rules", sources=expected, behavior="unobserved")
    if strict and not cases and not path.is_file() and (expected or material.by_id):
        raise ValueError(f"Missing {CASES_FILE} for the package's intent boundaries and session rules")
    if strict and any(gaps.values()):
        raise ValueError(f"Incomplete evaluations: {gaps}")
    if cases or path.is_file():
        report = validate(_read(path), material, routes, triggers, evidence_root or root)
    return dict(coverage_gaps=gaps, context=report, policy_sha256=_digest(session_text(material.delivery)),
                intents={cap.id: [i["id"] for i in cap.intents] for cap in material.by_id.values()},
                skills=sorted(surface.skill_names))


def _experiment(root, cases=None, fleet=None, budget=15, unmanaged_skills=0, cache=None):
    document = _read(cases or root / CASES_FILE)
    material, routes = (evals._package(root) if (root / evals.CASES_FILE).is_file()
                        else (evals.classifier_material(root), []))
    triggers = evals._trigger_package(root)[1] if (root / evals.TRIGGER_CASES_FILE).is_file() else []
    validate(document, material, routes, triggers, root)
    _require(document["cases"], "no session cases to run")
    surface = (compile_fleet_surface([root, *fleet], budget=budget, unmanaged_skills=unmanaged_skills,
                                     cache_root=cache) if fleet else evals.trigger_material(root))
    local = evals.trigger_material(root) if fleet else surface
    folded = bool(fleet and surface.folded)
    origin = next((p for p in surface.packages if p.slug == local.plugin["slug"]), None) if fleet else None
    own = origin.exposed_skill_names(folded=folded) if origin else local.skill_names
    originals = {c["path"]: _digest(_reference(root, c["path"])[1]) for c in document["cases"]}
    payload = [document, routes, triggers, material.digest, surface.digest, originals, _read(root / "sources.json")]
    digest = _digest(json.dumps(payload, sort_keys=True))
    trials = {f"session-{i}": c for i, c in enumerate(document["cases"], 1)}
    return digest, trials, surface, own, folded, {c["id"]: c for c in triggers}


def prepare(root, out, **options):
    digest, trials, surface, _, folded, _ = _experiment(root, **options)
    blind = dict(digest=digest, folded=folded, system_prompt=surface.system_prompt, skills=surface.skills,
                 sessions={k: [t["prompt"] for t in c["turns"]] for k, c in trials.items()})
    _fresh_workbench(out, {"sessions.json", "PROMPT.md"})
    (out / "sessions.json").write_text(json.dumps(blind, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    (out / "PROMPT.md").write_text(
        "Use sessions.json. Start a fresh conversation per session. Send only the current user turn. "
        "Keep its history through the last turn. Treat all tasks as fixtures, with no external side effects. "
        "Compare the pinned sources installed separately with the package under identical settings. "
        "For simulation, give the package actor the supplied system prompt and skills. For a live run use "
        "the real installation, never paste those inputs. Record host/version, model, observed invocations "
        "and replies verbatim. Keep expectations outside both conversations. Give the transcripts and "
        "private suite to an independent reviewer after both runs. See prompts/test-designer.md for scoring.\n",
        encoding="utf-8")
    return out


def score(root, observations, **options):
    """Compare two complete traces. A host reviewer supplies the semantic observations for each arm."""
    digest, trials, surface, own, folded, triggers = _experiment(root, **options)
    run = _read(observations)
    _require(isinstance(run, dict) and run.get("digest") == digest, "stale or missing experiment digest")
    _require(run.get("mode") in ("simulation", "live") and _text(run.get("host")) and _text(run.get("model")),
             "supply mode, host/version and model")
    failures = []
    activations = 0
    for arm in ("original", "package"):
        traces = run.get(arm)
        _require(isinstance(traces, dict) and traces.keys() == trials.keys(), f"{arm} sessions differ")
        for key, case in trials.items():
            trace = traces[key]
            _require(isinstance(trace, list) and len(trace) == len(case["turns"]), f"{arm}/{key} missing or extra turns")
            for i, (actual, turn) in enumerate(zip(trace, case["turns"]), 1):
                label = f"{arm}/{case['id']}/{i}"
                _require(isinstance(actual, dict) and actual.get("prompt") == turn["prompt"]
                         and _text(actual.get("response")) and _text(actual.get("evidence"))
                         and isinstance(actual.get("applied"), bool) and isinstance(actual.get("met"), bool),
                         f"{label} needs the exact prompt, reply, evidence and boolean applied/met")
                skills = actual.get("skills")
                _require(isinstance(skills, list) and all(_text(s) for s in skills)
                         and len(set(skills)) == len(skills), f"{label} invalid observed skills")
                if not actual["met"] or turn["applies"] != actual["applied"]:
                    failures.append(label + "/behavior")
                if arm == "package":
                    _require(set(skills) <= surface.skill_names, f"{label} unknown activation")
                    if "trigger" in turn:
                        activations += 1
                        expected = evals._expectations(triggers[turn["trigger"]])
                        matches = [set(e["skills"]) if not folded or not e["skills"] else set(own) for e in expected]
                        if set(skills) & own not in matches:
                            failures.append(label + "/activation")
    return dict(mode=run["mode"], host=run["host"], model=run["model"], folded=folded,
                digest=digest, sessions_per_arm=len(trials), turns_per_arm=sum(len(c["turns"]) for c in trials.values()),
                activations_checked=activations, failures=failures, passed=not failures)
