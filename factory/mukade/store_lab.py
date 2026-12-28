"""Offline release checks for a project store (ADR-0034).

Run the launchers carried by the project, in the read-only job only. Decisions
come from the author. A successful replay says nothing about a model's accuracy.
"""
from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from contextlib import contextmanager
from pathlib import Path

from . import adapters, commands, evals, guide, project
from .adapters import HOSTS
from .entries import load_entries
from .mcp_client import ChildServer
from .routing import selection_step_id, step_capability, step_output_keys
from .runtime_bundle import RUNTIME_ARCHIVE

TIMEOUT = 40


def _check(condition, message):
    if not condition:
        raise ValueError(message)


def _json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def _fixtures(store):
    """Only data from this checkout. Copy regular files into flat, fresh projects."""
    root = store.resolve()
    path = root / ".github" / "store-lab.json"
    if not path.exists():
        return [], {}, []
    _check(path.resolve().is_relative_to(root), "Fixture manifest outside the store")
    data = _json(path)
    _check(isinstance(data, dict) and set(data) <= {"files", "outputs", "cases"}
           and isinstance(data.get("outputs", {}), dict) and isinstance(data.get("files", []), list),
           "Expected fixture files and outputs")
    if "cases" in data:
        _check(isinstance(data["cases"], list) and data["cases"], "Expected a nonempty array of store cases")
    files = []
    for name in data.get("files", []):
        _check(isinstance(name, str) and not Path(name).is_absolute(), "Expected a relative fixture path")
        source = (root / name).resolve()
        _check(source.is_relative_to(root) and source.is_file(), "Missing fixture or file outside the store")
        _check(source.name not in {f.name for f in files}, "Duplicate fixture filename")
        files.append(source)
    return files, data.get("outputs", {}), data.get("cases", [])


def _contents(root, *, runtime=False):
    if runtime:
        folders, names = ("mukade", "muro"), ("mukade.py", "muro.py", RUNTIME_ARCHIVE, "muro-runtime.zip")
    else:
        folders = ("scripts", "capabilities", "prompts", "custom-instructions")
        names = ("sources.json", "ROUTER.md", "delivery.json", "entries.json", "custom-instructions.lock.json")
    files = [root / name for name in names]
    for folder in folders:
        files.extend((root / folder).rglob("*"))
    return {f.relative_to(root): (project.digest(f), bool(f.stat().st_mode & 0o111)) for f in files if f.is_file()}


def _compare(expected, actual, label):
    for path in sorted(expected.keys() | actual.keys()):
        _check(expected.get(path) == actual.get(path), f"{label} differs at {path}")


def _ids(response):
    return {name for row in response["catalog"]
            for name in (row["capabilities"] if "capabilities" in row else [row["id"]])}


def _discovery(base, host, surface, declared, filename="mukade.py"):
    """Compare the exported inputs a host actually sees with the trigger suite's surface."""
    if surface.system_prompt:
        _check((base / "policy.md").read_text(encoding="utf-8") == surface.system_prompt, "Wrong system prompt")
        if host == "antigravity":
            from .antigravity_adapter import POLICY_TIMEOUT, RULES_LIMIT, _POLICY_HOOK
            policy = surface.system_prompt.encode("utf-8")
            rule = base / "rules" / "AGENTS.md"
            if len(policy) <= RULES_LIMIT:
                _check(rule.read_bytes() == policy, "Antigravity rule differs from session policy")
            else:
                handlers = _json(base / "hooks.json")[surface.plugin["slug"]]["SessionStart"]
                expected = dict(type="command", command="python hooks/policy.py", timeout=POLICY_TIMEOUT)
                _check(not rule.exists() and handlers[:1] == [expected] and
                       (base / "hooks/policy.py").read_bytes() == _POLICY_HOOK.encode("utf-8"),
                       "Antigravity SessionStart policy injection changed")
    for skill in surface.skills:
        text = (base / "skills" / skill["name"] / "SKILL.md").read_text(encoding="utf-8")
        front = f"---\nname: {skill['name']}\ndescription: {adapters._yaml_scalar(skill['description'])}\n"
        _check(text.startswith(front), "Wrong discovery skill or description")
    if not declared or host not in commands.TYPED:
        return
    if host == "opencode":
        expected = [dict(name=c["name"], description=c["description"], text=commands.body(surface.plugin, c, host))
                    for c in declared]
        _check(_json(base / "commands.json") == expected, "Wrong command registration")
        return
    if host == "pi":
        _check("./prompts" in _json(base / "package.json")["pi"]["prompts"], "Command templates disabled")
    for cmd in declared:
        folder = base / "skills" / cmd["name"]
        path = base / "prompts" / (cmd["name"] + ".md") if host == "pi" else folder / "SKILL.md"
        _check(path.read_text(encoding="utf-8") == adapters.command_file(surface.plugin, cmd, host, filename=filename),
               "Wrong command handoff")
        if host == "codex":
            policy = (folder / "agents" / "openai.yaml").read_text(encoding="utf-8")
            _check(policy == adapters._CODEX_EXPLICIT_ONLY, "Command is no longer explicit-only")


def _adapters(root, release, build, surface, material, work, report, filename):
    plugin = surface.plugin
    declared = commands.declared(material.delivery)
    entries = (load_entries(root) or {}).get("entries", [])
    expected = _contents(release)
    if build:
        # Publication still requires byte-for-byte agreement with the build.
        hint = "Rebuild the older project in Mukade before publishing. " if filename == "muro.py" else ""
        _compare(expected, _contents(build / plugin["slug"]), hint + "Rebuild")
        _compare(_contents(release, runtime=True), _contents(build / plugin["slug"], runtime=True),
                 hint + "Rebuilt coordinator")
    report.update(rebuild_compared=bool(build), files_per_adapter=len(expected), launchers=[], commands=len(declared))
    digest = None
    runtime = None
    consumer = work / "fresh project"
    consumer.mkdir()
    for host in (*HOSTS, "hermes-mcp"):
        if not material.by_id and host == "hermes-mcp":
            continue
        report["stage"] = f"adapter/{host}"
        base = release / "adapters" / host
        skill = base if host == "hermes-mcp" else base / "skills" / plugin["command"]
        _check(_json(skill / "sources.json")["plugin"] == plugin, "Wrong adapter identity")
        _compare(expected, _contents(skill), "Adapter")
        packaged = _contents(skill, runtime=True)
        if runtime is None:
            runtime = packaged
        else:
            _compare(runtime, packaged, "Packaged runtime")
        if host != "hermes-mcp":
            _discovery(base, host, surface, declared, filename)
        if not material.by_id:  # A delivery-only project exposes no coordinator.
            continue
        for entry in (entries if host == "codex" else entries[:1]) or [None]:
            args = ["plan", "--compact", "--task", "Store verification"]
            if entry:
                args.extend(["--focus", entry["name"]])
            proc = subprocess.run([sys.executable, "-I", str(skill / filename), *args], cwd=consumer,
                                  env={**os.environ, "MUKADE_STATE_HOME": str(work / "state"), "MURO_STATE_HOME": str(work / "state")},
                                  capture_output=True, timeout=TIMEOUT)
            _check(proc.returncode == 0, "Packaged launcher failed")
            response = json.loads(proc.stdout)
            _check(response["mode"] == "classification-required", "Launcher skipped classification")
            detailed = {row["id"] for row in response["catalog"] if not row.get("brief")}
            _check(detailed == set(entry["capabilities"] if entry else material.by_id), "Wrong entry catalog")
            digest = digest or response["context"]["catalog_digest"]
            _check(digest and response["context"]["catalog_digest"] == digest, "Different catalog across hosts")
            _check(not any(consumer.iterdir()), "Discovery wrote to a consumer project")
        report["launchers"].append(host)
    return digest


@contextmanager
def _coordinator(release, path, work):
    base = release / "adapters" / "codex"
    server = ChildServer("lab", {"command": sys.executable, "args": ["-I", str(base / path), "coordinator-server"],
                                 "env": {"MUKADE_STATE_HOME": str(work / "state"), "MURO_STATE_HOME": str(work / "state"), "PLUGIN_ROOT": str(base)}},
                         cwd=str(work))

    def call(consumer, action, *, reject=None, **args):
        reply = server.call("coordinate", dict(action=action, project=str(consumer), **args), timeout=TIMEOUT)
        text = "".join(part.get("text", "") for part in reply["content"])
        if reject:
            _check(reply.get("isError") and reject in text, f"Expected refusal for {reject}")
            return
        _check(not reply.get("isError"), f"Coordinator refused {action}")
        return json.loads(text)

    try:
        server.start(timeout=TIMEOUT)
        _check(any(tool["name"] == "coordinate" for tool in server.tools(timeout=TIMEOUT)), "No coordinator tool")
        yield call
    finally:
        server.close()


def _decisions(root, material, cases, extra=()):
    if not cases:
        examples = guide._examples(root, material.rows, material.by_id, material.digest, material.conflicts)
        for i, example in enumerate(examples, 1):
            yield f"guide/{i}", example, {key: example[key] for key in ("status", "selections", "reason", "questions")}
    for case in (*cases, *extra):
        for i, expect in enumerate(evals._expectations(case)):
            label = case["id"] + (f"/alternative-{i}" if i else "")
            if "selections" not in expect:
                caps = [material.by_id[name] for name in expect["capabilities"]]
                if any(len(cap.intents) != 1 or cap.needs for cap in caps):
                    # Capability-only gold cannot decide an intent or a conditional prerequisite.
                    yield label, case, None
                    continue
                expect = dict(expect, selections=[dict(capability=cap.id, intent=cap.intents[0]["id"]) for cap in caps])
            context = evals.request_context(case["task"], case["stack_tokens"], material.digest, material.conflicts)
            route = evals._expected_route({"expect": expect}, context, material.by_id)
            yield label, case, {k: v for k, v in route.items() if k not in context}


def _values(keys, fixtures, value="current"):
    sample = json.dumps(dict(summary=value, artifacts=[], evidence_or_gaps=[], next_approval_needed=False))
    return {key: fixtures.get(key, sample) for key in keys}


def _recorded(consumer, expected, actual):
    """A runtime may serialize a structured value and resolve a fixture path."""
    if expected == actual:
        return True
    if isinstance(expected, (dict, list)) and isinstance(actual, str):
        actual = json.loads(actual)
    if isinstance(expected, dict) and isinstance(actual, dict):
        return all(k in actual and _recorded(consumer, v, actual[k]) for k, v in expected.items())
    if isinstance(expected, str) and isinstance(actual, str) and Path(expected).name == expected:
        return actual == str(consumer / expected) and (consumer / expected).is_file()
    return expected == actual


def _walk(call, consumer, task, decision, names, material, fixtures, probe=None):
    """Check bound steps, resume, prior outputs and optionally cross-turn replacement."""
    intents = {selection_step_id(s): s["intent"] for s in decision["selections"]}
    if probe:
        src, dst, handoff_key, status = probe

        def record(value):
            outputs = _values(material.by_id[src].outputs, fixtures, value)
            call(consumer, "record", direct=True, capability=src, payload=outputs)
            _check(inputs().get(handoff_key) == outputs[handoff_key], "Direct output missing")

        def inputs():
            return call(consumer, "inputs", capability=dst)["recorded_outputs"]

        record("before")
    plan = call(consumer, "plan", **task, payload=decision)
    if not names:
        _check(plan["mode"] == decision["status"], "Unexpected activation")
        return plan["mode"]
    direct = plan["mode"] == "direct"
    if direct:
        _check(len(names) == 1, "Chain collapsed to one operation")
        step = plan
    else:
        _check(plan["mode"] == "confirm" and plan["plan"] == names, "Unexpected plan")
        step = call(consumer, "plan", **task, payload=decision, confirm=True)
        mid = step["map_id"]
    prior = {}
    restricted = {}
    for i, name in enumerate(names):
        cap = material.by_id[step_capability(name)]
        _check(step["step_id"] == name and step["capability"] == cap.id and step.get("intent") == intents.get(name),
               "Step or intent changed")
        _check(step["instructions"] and step["required_outputs"] == cap.outputs
               and step["checks"] == cap.checks_for(intents.get(name)), "Step contract changed")
        values = _values(cap.outputs, fixtures)
        if direct:
            saved = call(consumer, "record", direct=True, capability=cap.id, payload=values)
            _check(saved["mode"] == "direct-recorded", "Direct output lost")
            return "direct"
        _check(step["mode"] == "step" and step["map_id"] == mid and step["remaining_steps"] == names[i + 1:],
               "Map binding or step order changed")
        for key, value in prior.items():
            if key in restricted and not cap.receives(restricted[key]):
                _check(key not in step["recorded_outputs"], "Restricted output reached an undeclared reader")
            elif key in restricted and restricted[key] not in cap.reads and key not in step["recorded_outputs"]:
                # A later instance of a restricted producer: the carried runtime answers, and one from 0.0.12
                # withholds its own earlier results (self-read came later), so only a value it hands over is checked.
                continue
            else:
                _check(_recorded(consumer, value, step["recorded_outputs"].get(key)), "Prior output lost")
        if i:
            resumed = call(consumer, "resume")
            _check((resumed["map_id"], resumed["step_id"]) == (mid, name), "Resume changed position")
        if probe:
            _check(call(consumer, "inputs", capability=dst)["mode"] == "active-map", "Stale inputs leaked")
        checks = [dict(name=k, status=status if probe and not i else "pass", evidence="Replay fixture")
                  for k in step["checks"]]
        prior.update(zip(step_output_keys(name, cap.outputs), values.values()))
        if cap.restricted_handoff:
            restricted.update(zip(step_output_keys(name, cap.outputs), cap.outputs))
        step = call(consumer, "step", map_id=mid, capability=name, payload=dict(outputs=values, checks=checks))
    _check(step["mode"] == "completed", "Unfinished map")
    if probe:
        _check(inputs().get(handoff_key) == (prior[handoff_key] if status == "pass" else None), "Stale cross-turn output")
        record("after")
        call(consumer, "complete", map_id=mid)
        _check(inputs().get(handoff_key) == _values([handoff_key], fixtures, "after")[handoff_key], "Completion overwrote a newer record")
    return "chain" if len(names) > 1 else "single-map"


def _handoff(names, route, material, fixtures):
    if len(names) < 2 or any("#" in name for name in names):
        return None
    src = material.by_id[names[0]]
    first = next((s for s in route["selections"] if s["capability"] == src.id), {})
    if not src.checks_for(first.get("intent")) or set(src.outputs) & fixtures.keys():
        return None
    for dst in names[1:]:
        for key in src.outputs:
            if key in material.by_id[dst].reads:
                return src.id, dst, key
    return None


def _replay(call, root, material, cases, work, samples, report):
    files, fixtures, extra = samples
    tested = set()
    report.update(graph_only=[], replays=0, outcomes={}, refusals=0, handoffs=0, catalog_bytes={"focus": 0, "full": 0})
    for cmd in commands.declared(material.delivery):
        report["stage"] = "command/" + cmd["name"]
        response = call(work / "fresh project", "plan", task=cmd["task"], focus=cmd["capabilities"])
        detailed = {row["id"] for row in response["catalog"] if not row.get("brief")}
        _check(response["mode"] == "classification-required" and detailed == set(cmd["capabilities"]),
               "Wrong command focus")
    for i, (label, case, route) in enumerate(_decisions(root, material, cases, extra)):
        if route is None:
            report["graph_only"].append(label)
            continue
        task = dict(task=case["task"], stack=case["stack_tokens"])
        names = evals.route_steps(material, route, set(task["stack"])) if route["selections"] else []
        focus = list(dict.fromkeys(s["capability"] for s in route["selections"]))
        context = evals.request_context(task["task"], task["stack"], report["catalog_digest"], material.conflicts)
        decision = {**context, **route}
        outcome = None
        for view in ("focus", "full"):
            report["stage"] = f"{label}/{view}"
            consumer = work / f"consumer {i} {view}"
            consumer.mkdir()
            kwargs = {"brief": False} if view == "full" else ({"focus": focus} if focus else {})
            response = call(consumer, "plan", **task, **kwargs)
            _check(response["mode"] == "classification-required" and response["context"] == context,
                   "Different request context")
            catalog = response["catalog"]
            report["catalog_bytes"][view] += len(json.dumps(catalog, ensure_ascii=False, separators=(",", ":")).encode())
            _check(_ids(response) == material.by_id.keys(), "Discovery omitted capabilities")
            rows = {r["id"]: r for r in catalog if "id" in r}
            for choice in route["selections"]:
                _check(choice["intent"] in {v["id"] for v in rows[choice["capability"]]["intents"]},
                       "Selected intent missing from catalog")
                tested.add((choice["capability"], choice["intent"]))
            if focus and not report["refusals"]:
                brief = call(consumer, "plan", **task)
                _check(brief["context"] == context and _ids(brief) == material.by_id.keys(), "Wrong default index")
                call(consumer, "plan", **task, payload=dict(decision, catalog_digest="obsolete"), reject="catalog_digest")
                first, *rest = route["selections"]
                invalid = [dict(first, intent="invalid store lab intent"), *rest]
                call(consumer, "plan", **task, payload=dict(decision, selections=invalid), reject="intent")
                _check(not any(consumer.iterdir()), "Rejected decision wrote to the project")
                report["refusals"] = 2
            for source in files:
                shutil.copyfile(source, consumer / source.name)
            result = _walk(call, consumer, task, decision, names, material, fixtures)
            _check(outcome in (None, result), "Different outcomes between views")
            outcome = result
            report["replays"] += 1
        report["outcomes"][label] = outcome
        if not report["handoffs"] and (link := _handoff(names, route, material, fixtures)):
            for status in ("pass", "not-tested"):
                report["stage"] = f"{label}/handoff/{status}"
                consumer = work / status
                consumer.mkdir()
                for source in files:
                    shutil.copyfile(source, consumer / source.name)
                _walk(call, consumer, task, decision, names, material, fixtures, probe=(*link, status))
                report["handoffs"] += 1
    report["intents_replayed"] = len(tested)
    report["uncovered_intents"] = sorted(f"{cap.id}/{item['id']}" for cap in material.by_id.values()
                                         for item in cap.intents if (cap.id, item["id"]) not in tested)


def run(root, store, build, report):
    report["stage"] = "case validation"
    material, cases = (evals._package(root) if (root / evals.CASES_FILE).is_file()
                       else (evals.classifier_material(root), []))
    surface, triggers = (evals._trigger_package(root) if (root / evals.TRIGGER_CASES_FILE).is_file()
                         else (evals.trigger_material(root), []))
    from . import context_eval
    report["coverage_gaps"] = context_eval.coverage(material, cases, surface, triggers)
    portable = root / context_eval.CASES_FILE
    external = store / ".github/context-cases.json"
    report["context"] = dict(status="unreviewed", sources=sorted(context_eval._sources(material)),
                             behavior="unobserved", cases=0)
    for path in (portable, external):
        if path.is_file():
            _check(path.resolve().is_relative_to(root if path == portable else store), "Context suite outside project")
            report["context"] = context_eval.validate(_json(path), material, cases, triggers, root)
            _check(not any(report["coverage_gaps"].values()), "Incomplete intent or activation coverage")
    plugin = surface.plugin
    release = root / "release" / plugin["slug"]
    report["stage"] = "release"
    server, launcher = adapters.coordinator_registration(release, plugin) if material.by_id else (None, None)
    filename = Path(launcher).name if launcher else "mukade.py"
    if filename == "muro.py":
        # Reconstruct only the two generated lines. The owner's policy must still match exactly.
        prompt = surface.system_prompt.replace("# Mukade system:", "# Muro system:", 1)
        prompt = prompt.replace(" is a plugin built with Mukade.", " is a plugin built with Muro.", 1)
        surface = evals.trigger_surface(plugin, prompt, surface.skills)
    if server and server != plugin["slug"]:
        # Replay the discovery text carried by an older project, including its original truncation.
        entries = (load_entries(root) or {}).get("entries", [])
        description = adapters._skill_description(plugin, list(material.by_id.values()), entries, legacy=True)
        skills = [dict(s, description=description) if s["name"] == plugin["command"] else s for s in surface.skills]
        surface = evals.trigger_surface(plugin, surface.system_prompt, skills)
    samples = _fixtures(store)
    extra = samples[2]
    if extra:
        errors = evals.validate_cases({"cases": cases + extra}, list(material.by_id.values()))
        if errors:
            raise ValueError(errors[0])
        _check(all("selections" in ex for case in extra for ex in evals._expectations(case)
                   if ex["status"] == "selected"), "Store cases need explicit selections")
        _check(material.by_id, "A delivery-only project cannot replay store cases")
    report.update(slug=plugin["slug"], version=plugin["version"], model_calls=0,
                  store_cases=len(extra),
                  trigger_cases_validated=len(triggers), surface_digest=surface.digest, eval_cases=len(cases),
                  capabilities=len(material.by_id), intents=sum(len(c.intents) for c in material.by_id.values()))
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        report["stage"] = "release"
        report["catalog_digest"] = _adapters(root, release, build, surface, material, work, report, filename)
        if launcher:
            report["stage"] = "coordinator"
            with _coordinator(release, launcher, work) as call:
                _replay(call, root, material, cases, work, samples, report)
    report.update(stage="done", status="passed")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("unpacked", type=Path)
    parser.add_argument("--store", type=Path, default=Path.cwd())
    parser.add_argument("--build", type=Path)
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args(argv)
    report = {"schema": 1, "status": "failed", "project_sha256": os.getenv("STORE_PROJECT_SHA256")}
    try:
        run(args.unpacked.resolve(), args.store.resolve(), args.build.resolve() if args.build else None, report)
    except Exception as exc:
        report["error"] = f"{type(exc).__name__}: {exc}"[:400]
    args.report.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    summary = (f"Store lab **{report['status']}** · {len(report.get('launchers', []))} launchers · "
               f"{report.get('intents_replayed', 0)}/{report.get('intents', 0)} intents · "
               f"{report.get('replays', 0)} offline replays · {len(report.get('graph_only', []))} graph only · "
               f"{report.get('trigger_cases_validated', 0)} trigger cases validated · "
               f"{report.get('context', {}).get('cases', 0)} context cases · no model evaluation")
    print(summary)
    if path := os.getenv("GITHUB_STEP_SUMMARY"):
        with open(path, "a", encoding="utf-8") as handle:
            print(summary, file=handle)
    return int(report["status"] != "passed")


if __name__ == "__main__":
    raise SystemExit(main())
