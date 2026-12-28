"""Host-neutral runtime coordinator. It loads one capability at a time.

The coordinator does not pretend to execute LLM instructions or verify code.
The host agent performs the work and records evidence-backed results.
"""
from __future__ import annotations

import copy
import json
from contextlib import contextmanager
import os
from pathlib import Path
import socket
import time
from typing import Any
import uuid

from .commands import declared as declared_commands
from .core import (CHECK_STATUSES, Capability, catalog_source_ids, parse_capability, parse_router, read_json_object,
                   validate_capabilities_and_router, validate_plugin_identity)
from .delivery import (PACKAGE_SERVER_ACTION, allows_empty_catalog, discovery_errors, load_delivery, validate_delivery,
                       unregistered_active_hooks)
from .entries import load_entries
from .state_location import import_legacy_state, legacy_directory, prepare_state_parent, state_directory
from .routing import (
    LEGACY_HANDOFF, STRUCTURED_HANDOFF,
    catalog_entries,
    catalog_digest,
    resolve_selection,
    resolve_needs_step,
    selection_step_id,
    step_capability,
    step_output_keys,
    validate_classification,
    validate_stack,
)

# Release generation reads this declaration without executing a package-supplied runtime.
COORDINATOR_PROTOCOL = 1

# What map.md shows for an output of a producer that declares restricted_handoff: state.json keeps the value,
# and the coordinator hands it only to the capabilities that receive it.
RESTRICTED_PLACEHOLDER = "(restricted: passed only to its declared readers)"
_WIN_REPLACE_DELAYS = (0.05, 0.1, 0.2, 0.4, 0.8) if os.name == "nt" else ()


def _write_atomic_text(path: Path, text: str) -> None:
    temp = path.parent / f".{path.name}.{uuid.uuid4().hex[:8]}.tmp"
    try:
        temp.write_text(text, encoding="utf-8")
        for delay in _WIN_REPLACE_DELAYS:
            try:
                os.replace(temp, path)
                return
            except PermissionError:
                time.sleep(delay)
        os.replace(temp, path)
    except BaseException:
        try:
            temp.unlink(missing_ok=True)
        except OSError:
            pass
        raise


def has_content(text: str) -> bool:
    """Whether a text output carries content. JSON that holds only empty values ({}, [[]], "", null) carries none.

    Text that is not JSON, numbers and booleans are content.
    """
    stripped = text.strip()
    if not stripped:
        return False
    try:
        pending = [json.loads(stripped)]
    except (ValueError, RecursionError):
        return True
    # Iterative, so a deeply nested value cannot exhaust the stack after json.loads accepted it.
    while pending:
        value = pending.pop()
        if isinstance(value, dict):
            pending.extend(value.values())
        elif isinstance(value, list):
            pending.extend(value)
        elif isinstance(value, str):
            if value.strip():
                return True
        elif value is not None:
            return True
    return False

_LEGACY_DEFAULT_DETECTORS: list[dict[str, Any]] = [
    {
        "file": "package.json",
        "json_keys": ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"],
        "contains": "gsap",
        "emits": "stack:gsap",
        "unless": ["stack:css-only"],
    }
]


def detect_stack(
    project: Path,
    extra: set[str] | None = None,
    rules: list[dict[str, Any]] | None = None,
    conflict_groups: list[list[str]] | None = None,
) -> set[str]:
    """Detect declared project stack from manifest rules; legacy fallback applies only when rules is None."""
    tokens = set(extra or ())
    validate_stack(tokens, conflict_groups=conflict_groups)
    active_rules = _LEGACY_DEFAULT_DETECTORS if rules is None else rules
    for rule in active_rules:
        if any(excl in tokens for excl in rule.get("unless", [])):
            continue
        manifest = project / rule["file"]
        if not manifest.is_file():
            continue
        if "json_keys" in rule:
            data = json.loads(manifest.read_text(encoding="utf-8"))
            if not isinstance(data, dict):
                raise ValueError(f"{rule['file']} must contain an object")
            deps: dict[str, Any] = {}
            for section in rule["json_keys"]:
                if isinstance(data.get(section), dict):
                    deps.update(data[section])
            if rule["contains"] in deps:
                tokens.add(rule["emits"])
        else:
            content = manifest.read_text(encoding="utf-8")
            if rule["contains"] in content:
                tokens.add(rule["emits"])
    return tokens


_EMPTY_CATALOG_VALUES = ([], {}, "—", None, False)


def compact_catalog(catalog: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Same entries, without keys whose value is empty or the '—' no-constraint marker."""
    return [{key: value for key, value in entry.items()
             if not any(value == empty and type(value) is type(empty) for empty in _EMPTY_CATALOG_VALUES)}
            for entry in catalog]


def area_view(entry: dict[str, Any]) -> dict[str, Any]:
    """One capability as an area shows it: every field, with each tool by name and whether it is required."""
    if not entry.get("tools"):
        return entry
    return {**entry, "tools": [{key: value for key, value in tool.items() if key != "purpose"} for tool in entry["tools"]]}


def focused_catalog(catalog: list[dict[str, Any]], focus: set[str],
                    entries: list[dict[str, Any]] | None = None) -> list[dict[str, Any]]:
    """Compact catalog with full detail for `focus` and an index of every other capability.

    Nothing is hidden: every capability is either in full or named in the index, so the classifier
    can see that it exists and ask for it with --focus. With discovery entries the index has one
    group per entry (its AI-authored description, the names it absorbs, the ids of its capabilities
    outside the focus and any non-empty `outputs`/`reads` maps per capability), so it grows with
    the entries, not with the capabilities. A package without entries, and a capability no entry
    lists, keep one line per capability with its role, intent descriptions and non-empty
    `outputs`/`reads`. A capability that is in focus through its entry comes as `area_view` gives
    it; one named by its own id comes whole.
    """
    known = {entry["id"] for entry in catalog}
    # A discovery entry's name stands for its capabilities: the host names the areas the result needs
    # from its own skill list in the first call, without a second call to read them (ADR-0037).
    areas = {item["name"]: item["capabilities"] for item in entries or []}
    by_name = focus & known
    focus = {cap for name in focus for cap in (areas.get(name, [name]) if name not in known else [name])}
    unknown = sorted(focus - known)
    if unknown:
        raise ValueError("--focus names unknown capability or entry: " + ", ".join(unknown))

    def line(entry: dict[str, Any]) -> dict[str, Any]:
        item: dict[str, Any] = {
            "id": entry["id"], "role": entry["role"], "brief": True,
            "intents": [{"id": i["id"], "description": i["description"]} for i in entry["intents"]],
        }
        if entry.get("outputs"):
            item["outputs"] = entry["outputs"]
        if entry.get("reads"):
            item["reads"] = entry["reads"]
        return item

    compact = compact_catalog(catalog)
    if not entries:
        return [entry if entry["id"] in focus else line(entry) for entry in compact]
    by_id = {entry["id"]: entry for entry in compact}
    read_keys = {key for entry in compact for key in entry.get("reads", [])}
    focused_outputs = {key for cid in focus for key in by_id[cid].get("outputs", [])}
    # A whole area is read to choose among its capabilities: what each one uses a tool for is not needed
    # for that and was most of an answer too long for a host to keep inline (live runs, 2026-12-03). A
    # capability the host names by id comes with it, and so does every step.
    result = [entry if entry["id"] in by_name else area_view(entry) for entry in compact if entry["id"] in focus]
    indexed: set[str] = set()
    for item in entries:
        outside = [cap for cap in item["capabilities"] if cap in known and cap not in focus]
        if not outside:
            continue
        # No skill name here: a group is part of this catalog, not another skill's work (live run, 2026-11-14).
        group: dict[str, Any] = {"brief": True, "description": item["description"], "capabilities": outside}
        if item.get("absorbs"):
            group["absorbs"] = item["absorbs"]
        outputs = {
            cap: used
            for cap in outside
            if (used := [key for key in by_id[cap].get("outputs", []) if key in read_keys])
        }
        reads = (
            {
                cap: matched
                for cap in outside
                if (matched := [key for key in by_id[cap].get("reads", []) if key in focused_outputs])
            }
            if focus else {}
        )
        if outputs:
            group["outputs"] = outputs
        if reads:
            group["reads"] = reads
        result.append(group)
        indexed.update(outside)
    return result + [line(entry) for entry in compact if entry["id"] not in focus and entry["id"] not in indexed]


class Coordinator:
    def __init__(self, package_root: Path, project_root: Path, *, migrate_legacy: bool = True):
        self.package_root = package_root.resolve()
        self.project_root = project_root.resolve()
        self.rows = parse_router(self.package_root / "ROUTER.md")
        self.capabilities = {
            c.id: c
            for c in (parse_capability(p) for p in sorted((self.package_root / "capabilities").glob("*.md")))
        }
        manifest_path = self.package_root / "sources.json"
        manifest = read_json_object(manifest_path) if manifest_path.exists() else {}
        delivery = load_delivery(self.package_root, packaged=True)
        plugin_meta = manifest.get("plugin", {})
        if "plugin" in manifest or declared_commands(delivery):
            errors = validate_plugin_identity(plugin_meta)
            if errors:
                raise ValueError("Invalid plugin: " + "; ".join(errors))
        slug = plugin_meta.get("slug", "mukade")
        self.plugin_slug = slug
        self.plugin_name = plugin_meta.get("name", "Mukade")
        stack_cfg = manifest.get("stack") if isinstance(manifest.get("stack"), dict) else None
        self.stack_rules: list[dict[str, Any]] | None = stack_cfg.get("detectors") if stack_cfg is not None else None
        self.stack_conflicts: list[list[str]] | None = stack_cfg.get("conflicts") if stack_cfg is not None else None
        capabilities = list(self.capabilities.values())
        source_ids = catalog_source_ids(manifest.get("sources", []))
        delivery_errors = (unregistered_active_hooks(capabilities) if delivery is None
                           else validate_delivery(delivery, capabilities, source_ids))
        if delivery_errors:
            raise ValueError("Invalid delivery: " + "; ".join(delivery_errors))
        entries_doc = load_entries(self.package_root)
        errors = discovery_errors(delivery, entries_doc, capabilities, plugin_meta or None)
        if errors:
            raise ValueError("; ".join(errors))
        errors = validate_capabilities_and_router(
            list(self.capabilities.values()),
            self.rows,
            plugin_slug=slug if plugin_meta else None,
            allow_empty=allows_empty_catalog(delivery, capabilities, source_ids),
        )
        if errors:
            raise ValueError("Invalid AI catalog: " + "; ".join(errors))
        self.routing_prompt = (self.package_root / "prompts" / "classify.md").read_text(encoding="utf-8")
        if not self.routing_prompt.strip():
            raise ValueError("Missing AI classification prompt")
        self.catalog = catalog_entries(self.rows, self.capabilities)
        # Discovery entries, when the package has them, index the capabilities outside a focused view.
        self.entries = (entries_doc or {}).get("entries", [])
        self.conflicts = {key: cap.conflicts for key, cap in self.capabilities.items()}
        self.digest = catalog_digest(self.catalog, self.capabilities, self.routing_prompt, delivery)
        self.state_dir = state_directory(self.project_root, slug)
        self._migrate_legacy = migrate_legacy
        self._last_stack: set[str] | None = None
        self._last_classification: dict | None = None
        self._new_map = False

    @property
    def state_path(self) -> Path:
        return self.state_dir / "state.json"

    @property
    def context_outputs_path(self) -> Path:
        return self.state_dir / "context-outputs.json"

    def _saved_path(self, path: Path) -> Path:
        if self.state_dir.exists() or not self._migrate_legacy:
            return path
        previous = legacy_directory(self.project_root, self.plugin_slug) / path.name
        if previous.is_symlink():
            raise ValueError(f"Legacy workflow state must be a regular file: {previous}")
        return previous if previous.is_file() else path

    def _saved_outputs(self) -> dict[str, str]:
        """Every saved direct output as stored. The writers keep these keys, so a map can still refresh one."""
        path = self._saved_path(self.context_outputs_path)
        if not path.is_file():
            return {}
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            return {}
        return {k: v for k, v in data.items() if isinstance(k, str) and isinstance(v, str) and v.strip()} if isinstance(data, dict) else {}

    def _direct_outputs(self) -> dict[str, str]:
        """The saved direct outputs that may be handed out."""
        # A contentless value saved before has_content guarded record --direct must not reach readers either.
        return {key: value for key, value in self._saved_outputs().items() if has_content(value)}

    def _raw_state_or_none(self) -> dict[str, Any] | None:
        path = self._saved_path(self.state_path)
        if not path.is_file():
            return None
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            return {}
        return data if isinstance(data, dict) else {}

    def _has_active_map(self) -> bool:
        raw = self._raw_state_or_none()
        if raw is None:
            return False
        if raw.get("map_status") == "completed":
            return False
        return True

    def _state(self) -> dict[str, Any]:
        path = self._saved_path(self.state_path)
        if not path.is_file():
            raise ValueError("No active map. Run plan first or work directly on a one-step task.")
        state = json.loads(path.read_text(encoding="utf-8"))
        return self._validate_state(state)

    def _validate_state(self, state: Any) -> dict[str, Any]:
        """Validate a saved or candidate map without changing the saved state."""
        if not isinstance(state, dict) or state.get("schema_version") != 2 or "classification" not in state:
            raise ValueError("Legacy state lacks AI classification; run plan --new and classify again")
        if not isinstance(state.get("map_id"), str) or not state["map_id"].strip():
            raise ValueError("Legacy state has no map identity; run plan --new and classify again")
        if "map_status" in state and state["map_status"] not in {"active", "completed"}:
            raise ValueError("Invalid state map_status")
        for key in ("task", "plan", "stack_tokens", "outputs", "results"):
            if key not in state:
                raise ValueError(f"Invalid state: missing {key}")
        if (
            not isinstance(state["task"], str)
            or not state["task"].strip()
            or not isinstance(state["stack_tokens"], list)
            or any(not isinstance(x, str) for x in state["stack_tokens"])
            or not isinstance(state["outputs"], dict)
            or not isinstance(state["results"], list)
        ):
            raise ValueError("Invalid state types")
        stack = set(state["stack_tokens"])
        saved_cls = state["classification"]
        if isinstance(saved_cls, dict) and saved_cls.get("catalog_digest") != self.digest:
            raise ValueError(
                "Saved state in state.json has an outdated catalog_digest; "
                "request a new classification and rerun plan with --new to replace it"
            )
        route = validate_classification(saved_cls, self._context(state["task"], stack), self.capabilities)
        if route["status"] != "selected":
            raise ValueError("Active state requires a selected AI classification")
        expected = resolve_selection(
            self.rows,
            [selection_step_id(s) for s in route["selections"]],
            stack,
            set(),
            self.conflicts,
            conflict_groups=self.stack_conflicts,
        )
        if state["plan"] != expected:
            raise ValueError("State plan differs from saved AI classification")
        allowed = {
            key
            for step_ref in expected
            for key in step_output_keys(step_ref, self.capabilities[step_capability(step_ref)].outputs)
        }
        if set(state["outputs"]) - allowed or any(not isinstance(v, str) or not v.strip() for v in state["outputs"].values()):
            raise ValueError("Invalid state outputs")
        for item in state["results"]:
            if (
                not isinstance(item, dict)
                or set(item) != {"name", "status", "evidence", "capability"}
                or item["capability"] not in expected
                or item["name"] not in self._step_checks(saved_cls, item["capability"])
                or item["status"] not in CHECK_STATUSES
                or (item["status"] == "not-applicable"
                    and item["name"] not in self.capabilities[step_capability(item["capability"])].check_conditions)
            ):
                raise ValueError("Invalid state check results")
        return state

    @staticmethod
    def _step_intent(classification: dict[str, Any] | None, step_ref: str) -> str | None:
        """The intent the AI chose for this step; None for a step added only as an `after` prerequisite."""
        for selection in (classification or {}).get("selections", []):
            if isinstance(selection, dict) and selection_step_id(selection) == step_ref:
                return selection["intent"]
        return None

    def _step_checks(self, classification: dict[str, Any] | None, step_ref: str) -> list[str]:
        """The checks this step answers: its capability's checks for the intent of its selection."""
        return self.capabilities[step_capability(step_ref)].checks_for(self._step_intent(classification, step_ref))

    def _step_conditions(self, classification: dict[str, Any] | None, step_ref: str) -> dict[str, str]:
        conditions = self.capabilities[step_capability(step_ref)].check_conditions
        return {name: conditions[name] for name in self._step_checks(classification, step_ref) if name in conditions}

    def _write_state(self, state: dict[str, Any]) -> None:
        _write_atomic_text(self.state_path, json.dumps(state, ensure_ascii=False, indent=2) + "\n")
        plan = "\n".join(f"- {cap}" for cap in state["plan"])
        # map.md is the progress record every step can open: a restricted value stays in state.json only.
        restricted = {stored for ref in state["plan"] if self.capabilities[step_capability(ref)].restricted_handoff
                      for stored in step_output_keys(ref, self.capabilities[step_capability(ref)].outputs)}
        outputs = "\n".join(f"- {key}: {RESTRICTED_PLACEHOLDER if key in restricted else value}"
                             for key, value in state["outputs"].items())
        results = "\n".join(f"- {r['name']} ({r['capability']}): {r['status']} — {r['evidence']}" for r in state["results"])
        classification = json.dumps(state.get("classification"), ensure_ascii=False, indent=2)
        status_line = f"Status: {state.get('map_status', 'active')}\n\n" if "map_status" in state else "\n"
        text = (
            f"# {self.plugin_name} work map\n\nMap: {state['map_id']}\n{status_line}"
            f"## Task\n{state['task']}\n\n## AI classification\n```json\n{classification}\n```\n\n"
            f"## Plan\n{plan}\n\n## Outputs\n{outputs}\n\n## Checks\n{results}\n"
        )
        _write_atomic_text(self.state_dir / "map.md", text)

    @contextmanager
    def _transaction(self):
        """Serialize the whole read/modify/write operation across host processes."""
        if self._migrate_legacy:
            import_legacy_state(self.project_root, self.plugin_slug, self.state_dir)
        prepare_state_parent(self.state_dir)
        self.state_dir.mkdir(mode=0o700, exist_ok=True)
        lock = self.state_dir / ".write-lock"
        token = uuid.uuid4().hex
        try:
            handle = lock.open("x", encoding="utf-8")
        except FileExistsError as exc:
            detail = ""
            try:
                info = json.loads(lock.read_text(encoding="utf-8"))
                if isinstance(info, dict) and "token" in info:
                    age = max(0.0, time.time() - float(info.get("created_at", 0.0)))
                    detail = f" (token={info['token']}, pid={info.get('pid')}, age={age:.1f}s; after verifying writer exited, run unlock --token {info['token']})"
            except (OSError, ValueError, TypeError):
                pass
            raise ValueError(f"State is busy: another writer holds {lock}{detail}; do not remove an active lock") from exc
        try:
            with handle:
                handle.write(
                    json.dumps(
                        {"pid": os.getpid(), "token": token, "host": socket.gethostname(), "created_at": time.time()}
                    )
                    + "\n"
                )
            yield
        finally:
            try:
                lock.unlink()
            except FileNotFoundError:
                pass

    def unlock(self, token: str) -> dict[str, Any]:
        """Explicit operator/host lock recovery bound to the exact lock token."""
        if not isinstance(token, str) or not token.strip():
            raise ValueError("unlock requires a nonempty --token")
        lock = self.state_dir / ".write-lock"
        if not self.state_dir.exists():
            lock = legacy_directory(self.project_root, self.plugin_slug) / ".write-lock"
        if lock.is_symlink() or lock.resolve() != lock.parent.resolve() / lock.name:
            raise ValueError(f"Refusing to recover a linked write lock: {lock}")
        if not lock.is_file():
            raise ValueError("No active write lock found")
        try:
            info = json.loads(lock.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            raise ValueError("State is busy: lock has no recovery token and cannot be unlocked by token") from exc
        if not isinstance(info, dict) or "token" not in info:
            raise ValueError("State is busy: lock has no recovery token and cannot be unlocked by token")
        if info["token"] != token:
            raise ValueError("Lock token mismatch; refusing to remove active lock")
        reclaimed = lock.with_name(f".write-lock.reclaim.{uuid.uuid4().hex}")
        lock.replace(reclaimed)
        reclaimed.unlink()
        return {"mode": "unlocked", "unlocked": True, "token": token}

    def _context(self, task: str, stack: set[str]) -> dict:
        if not isinstance(task, str) or not task.strip():
            raise ValueError("A nonempty task is required for AI classification")
        validate_stack(stack, conflict_groups=self.stack_conflicts)
        return {"task": task, "stack_tokens": sorted(stack), "catalog_digest": self.digest}

    def _plan(self, task: str, stack: set[str], classification: dict, outputs_override: set[str] | None = None) -> list[str]:
        outputs: set[str] = set() if outputs_override is None else set(outputs_override)
        raw = self._raw_state_or_none() if outputs_override is None and not self._new_map else None
        if raw is not None:
            if (
                raw.get("schema_version") != 2
                or "classification" not in raw
                or not isinstance(raw.get("map_id"), str)
                or not raw["map_id"].strip()
            ):
                self._state()
            elif raw.get("map_status") != "completed" and raw.get("task") == task:
                state = self._state()
                if state["classification"] != classification:
                    raise ValueError("Classification changed for an active task; use --new to replace the saved map")
                outputs = set(state["outputs"])
        return resolve_selection(
            self.rows,
            [selection_step_id(s) for s in classification["selections"]],
            stack,
            outputs,
            self.conflicts,
            conflict_groups=self.stack_conflicts,
        )

    def _call(self, action: str, **arguments: Any) -> dict[str, Any]:
        """The arguments of the coordinator tool call that hands the next thing over (ADR-0043).

        A host can call the tool before it has read its schema; every answer therefore carries the
        call that follows it, with the values the runtime knows filled in and the host's own marked.
        """
        return {"action": action, "project": str(self.project_root), **arguments}

    @staticmethod
    def _outputs_shape(cap: Capability) -> dict[str, str]:
        return {key: "<text>" for key in cap.outputs}

    _CHECK_SHAPE = {"name": "<one of checks>", "status": "pass|fail|not-tested", "evidence": "<what was run or observed>"}

    def _inputs_for(self, cap: Capability, state: dict[str, Any] | None = None) -> dict[str, str]:
        """Saved outputs cross tasks only to a capability that receives them: its reads and its own outputs.

        Map-local outputs are shared unless the producer declares restricted_handoff.
        """
        inputs = {key: value for key, value in self._direct_outputs().items() if cap.receives(key)}
        if state is not None:
            for ref in state["plan"]:
                producer = self.capabilities[step_capability(ref)]
                for key, stored in zip(producer.outputs, step_output_keys(ref, producer.outputs)):
                    if stored in state["outputs"] and (not producer.restricted_handoff or cap.receives(key)):
                        inputs[stored] = state["outputs"][stored]
        return inputs

    def _step(self, plan: list[str], state: dict[str, Any]) -> dict[str, Any]:
        if not plan:
            return self._checks_result(state)
        merged_outputs = self._inputs_for(self.capabilities[step_capability(plan[0])], state)
        result = self._instruction(plan[0], state["task"], "step", state["map_id"], recorded_outputs=merged_outputs,
                                   classification=state["classification"])
        remaining = list(plan[1:])
        full_plan = list(state.get("plan", []))
        completed_steps = [step for step in full_plan if step not in plan]
        result["remaining_steps"] = remaining
        result["state_anchor"] = {
            "map_id": state["map_id"],
            "task": state["task"],
            "current_step": plan[0],
            "completed_steps": completed_steps,
            "remaining_steps": remaining,
        }
        later = ", ".join(remaining) if remaining else "none"
        result["scope"] = (f"This step is {plan[0]} only. Later steps: {later}. Do not start their work now: submit this "
                           "step first; the result is the next step.")
        result["submit"] = (f'step --project "{self.project_root}" --map-id {state["map_id"]} --capability {plan[0]} '
                            f'--step-json <json>')
        payload: dict[str, Any] = {"outputs": self._outputs_shape(self.capabilities[step_capability(plan[0])])}
        if result["checks"]:
            payload["checks"] = [dict(self._CHECK_SHAPE)]
        result["submit_arguments"] = self._call("step", map_id=state["map_id"], capability=plan[0], payload=payload)
        return result

    def _instruction(
        self,
        step_ref: str,
        task: str,
        mode: str,
        map_id: str | None = None,
        recorded_outputs: dict[str, str] | None = None,
        classification: dict[str, Any] | None = None,
    ) -> dict[str, Any]:
        cap_id = step_capability(step_ref)
        cap = self.capabilities[cap_id]
        intent = self._step_intent(classification, step_ref)
        result: dict[str, Any] = {
            "mode": mode,
            "task": task,
            "capability": cap_id,
            "step_id": step_ref,
            "package_root": str(self.package_root),
            "state_dir": str(self.state_dir),
            "map_path": str(self.state_dir / "map.md"),
            "recorded_outputs": dict(recorded_outputs or {}),
            "instructions": cap.body,
            "required_outputs": cap.outputs,
            "checks": self._step_checks(classification, step_ref),
            "tools": cap.tools,
            "hooks": cap.hooks,
        }
        if intent is not None:
            result["intent"] = intent
        conditions = self._step_conditions(classification, step_ref)
        if conditions:
            result["check_conditions"] = conditions
        if map_id is not None:
            result["map_id"] = map_id
        if mode == "direct":
            # One-line handoff for an unmapped step; without it a live host left
            # required_outputs unrecorded (live run, 2026-11-14).
            result["submit"] = (f'record --project "{self.project_root}" --direct --capability {cap_id} '
                                f'--outputs-json <json>')
            result["submit_arguments"] = self._call("record", direct=True, capability=cap_id,
                                                    payload=self._outputs_shape(cap))
        return result

    def _effective_checks(self, state: dict[str, Any]) -> dict[str, dict[str, str]]:
        effective: dict[str, dict[str, str]] = {step_ref: {} for step_ref in state["plan"]}
        for item in state["results"]:
            owner = item["capability"]
            if owner in effective:
                effective[owner][item["name"]] = item["status"]
        return effective

    def _is_verified_local_file(self, value: str) -> bool:
        if not value or len(value) > 512 or "\n" in value or "\r" in value or value.startswith("not requested"):
            return False
        try:
            candidate = Path(value)
            resolved = candidate if candidate.is_absolute() else (self.project_root / candidate)
            return resolved.is_file() and resolved.stat().st_size > 0
        except (OSError, ValueError):
            return False

    def _output_attestation(self, state: dict[str, Any]) -> dict[str, str]:
        return {
            key: ("verified-file" if self._is_verified_local_file(val) else "self-attested")
            for key, val in state["outputs"].items()
        }

    def _checks_result(self, state: dict[str, Any]) -> dict[str, Any]:
        owners = {step_ref: self._step_checks(state["classification"], step_ref) for step_ref in state["plan"]}
        conditions = {step_ref: found for step_ref in state["plan"]
                      if (found := self._step_conditions(state["classification"], step_ref))}
        result = {
            "mode": "checks",
            "map_id": state["map_id"],
            "results": state["results"],
            "effective_checks": self._effective_checks(state),
            "output_attestation": self._output_attestation(state),
            "checks": list(dict.fromkeys(check for checks in owners.values() for check in checks)),
            "checks_by_capability": owners,
            "submit_check": (f'check --project "{self.project_root}" --map-id {state["map_id"]} --capability <owner> '
                             f'--result-json <json>'),
            "submit_complete": f'complete --project "{self.project_root}" --map-id {state["map_id"]}',
            "submit_check_arguments": self._call("check", map_id=state["map_id"], capability="<owner>",
                                                 payload=[dict(self._CHECK_SHAPE)]),
            "submit_complete_arguments": self._call("complete", map_id=state["map_id"]),
        }
        if conditions:
            result["check_conditions"] = conditions
        return result

    def _all_checks_passing_or_not_tested(self, state: dict[str, Any]) -> tuple[list[str], list[str]]:
        effective = self._effective_checks(state)
        missing: list[str] = []
        failing: list[str] = []
        for step_ref in state["plan"]:
            for chk in self._step_checks(state["classification"], step_ref):
                verdict = effective.get(step_ref, {}).get(chk)
                if verdict is None:
                    missing.append(f"{step_ref}.{chk}")
                elif verdict == "fail":
                    failing.append(f"{step_ref}.{chk}")
        return missing, failing

    @staticmethod
    def _binding(map_id: Any, capability: Any) -> None:
        if not isinstance(map_id, str) or not map_id.strip() or not isinstance(capability, str) or not capability.strip():
            raise ValueError("Evidence requires the map_id and capability returned with the step")

    @staticmethod
    def _bound(state: dict[str, Any], map_id: str) -> None:
        if state["map_id"] != map_id:
            raise ValueError(
                f"Stale map binding: evidence was produced for map {map_id}, "
                f"but the active map is {state['map_id']}; nothing was recorded"
            )

    def propose(
        self,
        task: str,
        stack: set[str] | None = None,
        new: bool = False,
        classification: dict | None = None,
        compact: bool = False,
        amend: bool = False,
        focus: set[str] | None = None,
    ) -> dict[str, Any]:
        # A refined request is planned afresh; only the host may explicitly choose work to preserve.
        self._new_map = new or amend
        self._last_classification = None
        stack = (
            detect_stack(self.project_root, rules=self.stack_rules, conflict_groups=self.stack_conflicts)
            if stack is None
            else set(stack)
        )
        context = self._context(task, stack)
        if classification is None:
            if compact:
                catalog = (compact_catalog(self.catalog) if focus is None
                           else focused_catalog(self.catalog, focus, self.entries))
                # The rule is in the classification rules; the names are here, where the host decides (ADR-0019):
                # a selection whose prerequisite did not apply came without its judgment (live runs, 2026-12-03).
                judged = {entry["id"]: [need["capability"] for need in entry["needs"]]
                          for entry in catalog if entry.get("needs")}
                decision = {**context, "status": "selected|no_match|needs_clarification",
                            "selections": [{"capability": "<catalog id>", "intent": "<one of its intent ids>",
                                            "reason": "<why its outcome is required>"}],
                            "reason": "<overall justification>", "questions": []}
                again = {"stack": context["stack_tokens"]} if context["stack_tokens"] else {}
                # The generated skill points to the package's one copy of the classification rules.
                return {
                    "mode": "classification-required",
                    "context": context,
                    "classification_rules": str(self.package_root / "prompts" / "classify.md"),
                    "active_map": self._has_active_map(),
                    "instructions": ("Read prompts/classify.md at the returned classification_rules path. "
                                     "Pass the decision directly to "
                                     "plan as its payload (CLI: --classification-json)."
                                     + ("" if focus is None else
                                        " Entries marked brief index the capabilities outside the focus; they belong "
                                        "to this same catalog. When any part of the task needs one, rerun plan --compact "
                                        "with --focus <ids> (capability ids or entry names, comma-separated, together with "
                                        "the ones already in focus) to "
                                        "read its intents, exclusions, tools and constraints, then select it: the plan "
                                        "covers the whole request, not only the capabilities in focus.")
                                     + ("" if focus is None or not self.entries else
                                        " Tools come by name; each step says what it uses them for, and so does "
                                        "--focus <capability id>.")),
                    "state_dir": str(self.state_dir),
                    **({"needs_to_judge": judged} if judged else {}),
                    "submit_arguments": self._call("plan", task=task, **again, payload=decision),
                    "catalog": catalog,
                }
            return {
                "mode": "classification-required",
                "context": context,
                "instructions": self.routing_prompt.replace(LEGACY_HANDOFF, STRUCTURED_HANDOFF),
                "catalog": self.catalog,
            }
        route = validate_classification(classification, context, self.capabilities)
        if route["status"] != "selected":
            return {"mode": route["status"], "task": task, "reason": route["reason"], "questions": route["questions"]}
        plan = self._plan(task, stack, route)
        self._last_stack = stack
        self._last_classification = route
        if len(plan) == 1 and not new and not amend and not self._has_active_map():
            if self.capabilities[step_capability(plan[0])].resumable:
                # Declared by the catalog, not inferred: this step is long enough to need a resumable map.
                return {"mode": "confirm", "task": task, "plan": plan, "approval": "not-needed"}
            cap = self.capabilities[step_capability(plan[0])]
            return self._instruction(plan[0], task, "direct", recorded_outputs=self._inputs_for(cap), classification=route)
        return {"mode": "confirm", "task": task, "plan": plan}

    def confirm(
        self,
        task: str,
        plan: list[str],
        stack: set[str] | None = None,
        classification: dict | None = None,
        preserve_completed: list[str] | None = None,
        amend: bool = False,
    ) -> dict[str, Any]:
        if amend:
            self._new_map = True
        stack = (
            stack
            if stack is not None
            else (
                self._last_stack
                if self._last_stack is not None
                else detect_stack(self.project_root, rules=self.stack_rules, conflict_groups=self.stack_conflicts)
            )
        )
        route = validate_classification(
            classification if classification is not None else self._last_classification,
            self._context(task, stack),
            self.capabilities,
        )
        if route["status"] != "selected":
            raise ValueError("Confirmation requires a selected AI classification")
        if plan != self._plan(task, stack, route):
            raise ValueError("Plan differs from current routing")
        with self._transaction():
            return self._confirm(task, plan, stack, route, preserve_completed=preserve_completed, amend=amend)

    def _preservation_dependencies(self, step_ref: str, plan: list[str], route: dict[str, Any]) -> dict[str, list[str]]:
        """Declared inputs available before this step, including exact repeated-step bindings."""
        cap = self.capabilities[step_capability(step_ref)]
        selection = next((s for s in route["selections"] if selection_step_id(s) == step_ref), {})
        dependencies = {
            "after": list(cap.after),
            "needs": [resolve_needs_step(n["requires"], plan)
                      for n in selection.get("needs", []) if n["applies"]],
            "reads": [],
        }
        for prior in plan[:plan.index(step_ref)]:
            if set(cap.reads) & set(self.capabilities[step_capability(prior)].outputs):
                dependencies["reads"].append(prior)
        return dependencies

    def _preserved_evidence(
        self,
        preserve_steps: list[str],
        raw_prev: dict[str, Any] | None,
        full_plan: list[str],
        route: dict[str, Any],
    ) -> tuple[dict[str, str], list[dict[str, str]]]:
        if not raw_prev or not isinstance(raw_prev.get("outputs"), dict) or not isinstance(raw_prev.get("plan"), list):
            raise ValueError("Cannot preserve completed steps: no previous valid map state exists")
        # Old evidence must still belong to this catalog, not merely share output names.
        self._validate_state(raw_prev)
        if (not isinstance(preserve_steps, list) or any(not isinstance(step, str) for step in preserve_steps)
                or len(set(preserve_steps)) != len(preserve_steps)):
            raise ValueError("Preserved steps must be a list of distinct step IDs")
        prev_plan = set(raw_prev["plan"])
        prev_outputs: dict[str, str] = raw_prev["outputs"]
        keep_set = set(preserve_steps)
        old_route = raw_prev["classification"]
        # Old state and the proposed plan both pass resolve_selection, including
        # each capability's stack constraints; unrelated stack changes may coexist.
        old_checks = self._effective_checks(raw_prev)
        kept_outputs: dict[str, str] = {}
        for step_ref in preserve_steps:
            if step_ref not in prev_plan:
                raise ValueError(f"Cannot preserve step '{step_ref}': not present in previous plan")
            cap = self.capabilities[step_capability(step_ref)]
            expected_keys = step_output_keys(step_ref, cap.outputs)
            missing = [k for k in expected_keys if not isinstance(prev_outputs.get(k), str) or not prev_outputs[k].strip()]
            if missing:
                raise ValueError(f"Cannot preserve incomplete step '{step_ref}': missing outputs {missing}")
            if step_ref not in full_plan:
                raise ValueError(f"Cannot preserve step '{step_ref}': not present in new plan "
                                 f"({', '.join(full_plan)}); preserve only steps the new plan has")
            if self._step_intent(old_route, step_ref) != self._step_intent(route, step_ref):
                raise ValueError(f"Cannot preserve step '{step_ref}': its selected intent changed")
            if "fail" in old_checks[step_ref].values():
                raise ValueError(f"Cannot preserve step '{step_ref}': it has failing checks")
            previous_inputs = self._preservation_dependencies(step_ref, raw_prev["plan"], old_route)
            current_inputs = self._preservation_dependencies(step_ref, full_plan, route)
            if previous_inputs != current_inputs:
                raise ValueError(f"Cannot preserve {step_ref}: its prerequisite or read dependencies changed")
            if missing_inputs := {step for group in current_inputs.values() for step in group} - keep_set:
                raise ValueError(f"Cannot preserve {step_ref} without its prerequisite/read steps: {', '.join(sorted(missing_inputs))}")
            for k in expected_keys:
                kept_outputs[k] = prev_outputs[k]
        prev_results = raw_prev.get("results", [])
        kept_results = [
            copy.deepcopy(r)
            for r in prev_results
            if isinstance(r, dict) and r.get("capability") in keep_set
        ]
        return kept_outputs, kept_results

    def _confirm(
        self,
        task: str,
        plan: list[str],
        stack: set[str],
        route: dict,
        preserve_completed: list[str] | None = None,
        amend: bool = False,
    ) -> dict[str, Any]:
        expected = self._plan(task, stack, route)
        if plan != expected:
            raise ValueError(f"Plan differs from current routing: expected {expected}")
        raw = self._raw_state_or_none()
        full_plan = resolve_selection(
            self.rows,
            [selection_step_id(s) for s in route["selections"]],
            stack,
            set(),
            self.conflicts,
            conflict_groups=self.stack_conflicts,
        )
        initial_outputs: dict[str, str] = {}
        initial_results: list[dict[str, str]] = []
        if amend:
            if raw is None or raw.get("map_status") == "completed":
                if raw is not None:
                    raise ValueError("--amend needs an active map and the last one is completed: repeat this plan call "
                                     "without --amend to start a new map; add --preserve-completed <step ids> for the "
                                     "completed steps whose outputs still hold")
                raise ValueError("--amend needs an active map; plan without --amend to start one")
            self._validate_state(raw)
        # The host judges semantic validity and explicitly names reusable steps.
        # An omitted or empty preservation list always redoes the amended work.
        if preserve_completed:
            initial_outputs, initial_results = self._preserved_evidence(preserve_completed, raw, full_plan, route)
        replace = (
            bool(preserve_completed)
            or self._new_map
            or (raw is not None and (raw.get("map_status") == "completed" or raw.get("task") != task))
        )
        if replace or not self.state_path.exists():
            candidate = {
                "schema_version": 2,
                "map_id": uuid.uuid4().hex,
                "map_status": "active",
                "task": task,
                "plan": full_plan,
                "classification": route,
                "stack_tokens": sorted(stack),
                "outputs": initial_outputs,
                "results": initial_results,
            }
            self._validate_state(candidate)
            self._write_state(candidate)
        self._new_map = False
        current_state = self._state()
        remaining = self._plan(task, stack, route, outputs_override=set(current_state["outputs"]))
        return self._step(remaining, current_state)

    def resume(self) -> dict[str, Any]:
        state = self._state()
        if self._migrate_legacy and not self.state_path.is_file():
            import_legacy_state(self.project_root, self.plugin_slug, self.state_dir)
            state = self._state()
        plan = self._plan(state["task"], set(state["stack_tokens"]), state["classification"], outputs_override=set(state["outputs"]))
        return self._step(plan, state)

    @staticmethod
    def _output_texts(cap: Capability, outputs: dict[str, Any]) -> dict[str, str]:
        """The declared outputs of one capability, each as nonempty text.

        Outputs are recorded as text. A host that hands over an object or a list meant that
        data: it is recorded as its JSON, the same text the host would have had to write.
        """
        required = set(cap.outputs)
        missing = sorted(required - set(outputs))
        if missing:
            raise ValueError(f"Missing outputs for {cap.id}: {', '.join(missing)}")
        if set(outputs) != required:
            raise ValueError(f"Unexpected outputs for {cap.id}: {', '.join(sorted(set(outputs) - required))}")
        texts = {key: json.dumps(value, ensure_ascii=False) if isinstance(value, (dict, list)) else value
                 for key, value in outputs.items()}
        # One rule for both transports: an object handed over and its JSON text carry the same content.
        bad = sorted(key for key, value in texts.items() if not isinstance(value, str) or not has_content(value))
        if bad:
            raise ValueError(f"Output values must be nonempty strings: {', '.join(bad)} "
                             f"{'is' if len(bad) == 1 else 'are'} not. Nothing was recorded")
        return texts

    def _validate_and_stage_outputs(
        self,
        state: dict[str, Any],
        outputs: dict[str, str],
        capability: str,
        verify_files: bool = False,
    ) -> dict[str, str]:
        if not isinstance(outputs, dict):
            raise ValueError("Outputs must be a JSON object")
        plan = self._plan(state["task"], set(state["stack_tokens"]), state["classification"], outputs_override=set(state["outputs"]))
        if not plan:
            raise ValueError("No step is waiting for outputs")
        active_step = plan[0]
        if active_step != capability:
            raise ValueError(f"Outputs are bound to capability {capability}, but the active step is {active_step}; nothing was recorded")
        cap = self.capabilities[step_capability(active_step)]
        if any(key in state["outputs"] for key in step_output_keys(active_step, list(outputs))):
            raise ValueError("Outputs already recorded; start a new map instead of overwriting evidence")
        outputs = self._output_texts(cap, outputs)
        stored = dict(zip(step_output_keys(active_step, list(outputs)), outputs.values()))
        if verify_files:
            for key, val in outputs.items():
                if cap.output_types.get(key) == "path" and not val.startswith("not requested"):
                    if not self._is_verified_local_file(val):
                        raise ValueError(f"Output '{key}' for {cap.id} was not found as a nonempty file on disk: {val}")
        return stored

    def _validate_check_item(self, state: dict[str, Any], item: Any, capability: str) -> dict[str, str]:
        required = {"name", "status", "evidence"}
        if not isinstance(item, dict) or set(item) != required or not all(isinstance(item.get(k), str) and item[k].strip() for k in required):
            raise ValueError("Check requires name, status and evidence")
        if item["status"] not in CHECK_STATUSES:
            raise ValueError("status must be pass, fail, not-tested or not-applicable")
        if capability not in state["plan"]:
            raise ValueError(f"Check is bound to capability {capability}, which is not a step of this map")
        cap = self.capabilities[step_capability(capability)]
        scoped = self._step_checks(state["classification"], capability)
        if item["name"] not in cap.checks:
            raise ValueError(f"Unknown check for capability {capability}: {item['name']}")
        if item["name"] not in scoped:
            raise ValueError(
                f"Check {item['name']} does not apply to step {capability} "
                f"(intent {self._step_intent(state['classification'], capability)}): its checks are "
                f"{', '.join(scoped)}. Nothing was recorded; record a check only on the step it verifies")
        if item["status"] == "not-applicable" and item["name"] not in cap.check_conditions:
            raise ValueError(f"Check {item['name']} declares no condition, so it applies to every {capability} step: "
                             "record pass, fail or not-tested, and where what it examines was absent in this task, "
                             "say so in the evidence")
        return {**item, "capability": capability}

    def record(self, outputs: dict[str, str], map_id: str, capability: str, verify_files: bool = False) -> dict[str, Any]:
        if not isinstance(outputs, dict):
            raise ValueError("Outputs must be a JSON object")
        self._binding(map_id, capability)
        if not self._saved_path(self.state_path).is_file():
            raise ValueError("No active map. Run plan first or work directly on a one-step task.")
        with self._transaction():
            state = self._state()
            self._bound(state, map_id)
            stored = self._validate_and_stage_outputs(state, outputs, capability, verify_files=verify_files)
            state["outputs"].update(stored)
            self._write_state(state)
            return self.resume()

    def step_atomic(
        self,
        payload: dict[str, Any],
        map_id: str,
        capability: str,
        verify_files: bool = False,
    ) -> dict[str, Any]:
        """Atomically validate and record a step's outputs and checks in one transaction."""
        if not isinstance(payload, dict) or "outputs" not in payload or set(payload) - {"outputs", "checks"}:
            raise ValueError("Step payload must be a JSON object with 'outputs' and optional 'checks'")
        checks_in = payload.get("checks", [])
        if not isinstance(checks_in, list):
            raise ValueError("Step 'checks' must be a JSON array")
        self._binding(map_id, capability)
        if not self._saved_path(self.state_path).is_file():
            raise ValueError("No active map. Run plan first or work directly on a one-step task.")
        with self._transaction():
            candidate = copy.deepcopy(self._state())
            self._bound(candidate, map_id)
            stored = self._validate_and_stage_outputs(candidate, payload["outputs"], capability, verify_files=verify_files)
            staged_checks = [self._validate_check_item(candidate, item, capability) for item in checks_in]
            candidate["outputs"].update(stored)
            candidate["results"].extend(staged_checks)
            remaining = self._plan(
                candidate["task"],
                set(candidate["stack_tokens"]),
                candidate["classification"],
                outputs_override=set(candidate["outputs"]),
            )
            missing_chk, failing_chk = self._all_checks_passing_or_not_tested(candidate)
            if not remaining and not missing_chk and not failing_chk:
                return self._finish(candidate)
            self._write_state(candidate)
            return self._step(remaining, candidate)

    def native_inputs(self, capability: str) -> dict[str, Any]:
        """Return the saved outputs the host's chosen capability receives (`_inputs_for`), without starting work."""
        if not isinstance(capability, str) or capability not in self.capabilities:
            raise ValueError(f"Unknown capability: {capability}")
        if self._has_active_map():
            return {"mode": "active-map", "instructions": "Resume the active work or classify a new or amended task."}
        return {"mode": "inputs", "state_dir": str(self.state_dir), "package_root": str(self.package_root),
                "recorded_outputs": self._inputs_for(self.capabilities[capability])}

    def record_direct(self, outputs: dict[str, str], capability: str) -> dict[str, Any]:
        if not isinstance(outputs, dict):
            raise ValueError("Outputs must be a JSON object")
        if not isinstance(capability, str) or capability not in self.capabilities:
            raise ValueError(f"Unknown capability for direct output handoff: {capability}")
        outputs = self._output_texts(self.capabilities[capability], outputs)
        with self._transaction():
            if self._has_active_map():
                raise ValueError("An active map owns the handoff. Resume it or classify the separate task.")
            current = self._saved_outputs()
            current.update(outputs)
            self._save_direct_outputs(current)
        return {"mode": "direct-recorded", "capability": capability, "recorded_outputs": outputs}

    def _save_direct_outputs(self, outputs: dict[str, str]) -> None:
        _write_atomic_text(self.context_outputs_path, json.dumps(outputs, ensure_ascii=False, indent=2) + "\n")

    def _refreshed_handoffs(self, state: dict[str, Any], saved: dict[str, str]) -> dict[str, str]:
        """Refresh existing direct keys with checked, unambiguous outputs; remove the other superseded ones.

        Every producer receives its own outputs, so a reusable output always has a reader.
        """
        updated = saved.copy()
        checks = self._effective_checks(state)
        for step in state["plan"]:
            statuses = set(checks[step].values())
            reusable = "#" not in step and "pass" in statuses and statuses <= {"pass", "not-applicable"}
            for key in self.capabilities[step_capability(step)].outputs:
                if key in saved:
                    if reusable:
                        updated[key] = state["outputs"][key]
                    else:
                        updated.pop(key, None)
        return updated

    def _finish(self, state: dict[str, Any]) -> dict[str, Any]:
        """Retire superseded direct outputs before unlocking the native path, under the map lock."""
        if state.get("map_status") != "completed":
            # Stored keys, not the handed-out ones: a contentless value an earlier runtime accepted is still
            # replaced by this map's checked result.
            saved = self._saved_outputs()
            updated = self._refreshed_handoffs(state, saved) if saved else saved
            if updated != saved:
                self._save_direct_outputs(updated)
            state["map_status"] = "completed"
            try:
                self._write_state(state)
            except OSError:
                # A failed map.md render may follow a successful state.json commit.
                if updated != saved and (self._raw_state_or_none() or {}).get("map_status") != "completed":
                    self._save_direct_outputs(saved)
                raise
        result = self._checks_result(state)
        result["mode"] = "completed"
        return result

    def complete(self, map_id: str) -> dict[str, Any]:
        if not isinstance(map_id, str) or not map_id.strip():
            raise ValueError("complete requires --map-id")
        if not self._saved_path(self.state_path).is_file():
            raise ValueError("No active map. Run plan first or work directly on a one-step task.")
        with self._transaction():
            state = self._state()
            self._bound(state, map_id)
            remaining = self._plan(
                state["task"],
                set(state["stack_tokens"]),
                state["classification"],
                outputs_override=set(state["outputs"]),
            )
            if remaining:
                raise ValueError(f"Cannot complete map: pending step(s): {', '.join(remaining)}")
            missing, failing = self._all_checks_passing_or_not_tested(state)
            if missing:
                raise ValueError(f"Cannot complete map: missing check results for {', '.join(missing)}")
            if failing:
                raise ValueError(f"Cannot complete map: failing checks: {', '.join(failing)}")
            return self._finish(state)

    def record_check(self, result: dict[str, str] | list[dict[str, str]], map_id: str, capability: str) -> dict[str, Any]:
        items = result if isinstance(result, list) else [result]
        if not items:
            raise ValueError("Check requires at least one result object")
        # Validate shape up-front before touching lock
        for item in items:
            required = {"name", "status", "evidence"}
            if not isinstance(item, dict) or set(item) != required or not all(isinstance(item.get(k), str) and item[k].strip() for k in required):
                raise ValueError("Check requires name, status and evidence")
            if item["status"] not in CHECK_STATUSES:
                raise ValueError("status must be pass, fail, not-tested or not-applicable")
        self._binding(map_id, capability)
        if not self._saved_path(self.state_path).is_file():
            raise ValueError("No active map. Run plan first or work directly on a one-step task.")
        with self._transaction():
            candidate = copy.deepcopy(self._state())
            self._bound(candidate, map_id)
            staged = [self._validate_check_item(candidate, item, capability) for item in items]
            candidate["results"].extend(staged)
            self._write_state(candidate)
            return self._checks_result(candidate)


def _load_cli_json(file_arg: str | None, inline_arg: str | None, label: str, stdin_text: str | None) -> Any:
    if file_arg is not None and inline_arg is not None:
        raise ValueError(f"Pass either --{label} or --{label}-json, not both")
    if inline_arg is not None:
        return json.loads(inline_arg)
    if file_arg is None:
        return None
    if file_arg == "-":
        assert stdin_text is not None
        return json.loads(stdin_text)
    return json.loads(Path(file_arg).read_text(encoding="utf-8"))


def _read_stdin() -> str:
    """All of standard input, as UTF-8. The stream is configured only here: the coordinator server calls
    `runtime_main` while it reads its own requests, and Python refuses to reconfigure a stream already read."""
    import sys

    if hasattr(sys.stdin, "reconfigure"):
        sys.stdin.reconfigure(encoding="utf-8", errors="replace")
    return sys.stdin.read()


def _read_hook_payload(hook_event: str | None) -> dict[str, Any]:
    import sys

    if hook_event not in ("PreInvocation", "UserPromptSubmit") or sys.stdin.isatty():
        return {}
    try:
        payload = json.loads(_read_stdin() or "{}")
    except (OSError, ValueError):
        return {}
    return payload if isinstance(payload, dict) else {}


def _resolve_hook_project(project_arg: Path | None, payload: dict[str, Any]) -> Path:
    if project_arg is not None:
        return project_arg
    cwd = payload.get("cwd")
    if isinstance(cwd, str) and cwd.strip():
        candidate = Path(cwd)
        if candidate.is_dir():
            return candidate
    return Path.cwd()


def _should_emit_pre_invocation(payload: dict[str, Any], has_anchor: bool) -> bool:
    """Throttle PreInvocation injectSteps so repeated tool-call rounds do not bloat trajectory permanently."""
    invocation = payload.get("invocationNum")
    if type(invocation) is not int or invocation < 1:
        return True
    if invocation == 1:
        return has_anchor
    interval = 3 if has_anchor else 6
    return (invocation - 1) % interval == 0


def _run_turn_reminder(package_dir: Path, project_arg: Path | None, hook_event: str | None) -> int:
    import sys

    try:
        from .system_section import active_state_anchor, turn_reminder
        sources = package_dir / "sources.json"
        manifest = json.loads(sources.read_text(encoding="utf-8")) if sources.is_file() else {}
        raw_plugin = manifest.get("plugin") if isinstance(manifest, dict) else None
        if raw_plugin is not None and not isinstance(raw_plugin, dict):
            raise ValueError("sources.json plugin must be an object")
        plugin = {"name": "Mukade", "command": "mukade", "slug": "mukade", **(raw_plugin or {})}
        cap_dir = package_dir / "capabilities"
        has_caps = cap_dir.is_dir() and any(cap_dir.glob("*.md"))
        entries = (load_entries(package_dir) or {}).get("entries")
        if entries and package_dir.parent.name == "skills":
            if not any((package_dir.parent / entry["name"] / "SKILL.md").is_file() for entry in entries):
                entries = None
        payload = _read_hook_payload(hook_event)
        project_dir = _resolve_hook_project(project_arg, payload)
        slug = str(plugin.get("slug") or plugin["command"])
        anchor = active_state_anchor(state_directory(project_dir, slug), str(plugin["name"]))
        if hook_event == "PreInvocation" and not _should_emit_pre_invocation(payload, bool(anchor)):
            return 0
        parts = [turn_reminder(plugin, [True] if has_caps else [], entries)]
        if anchor:
            parts.append(anchor)
        text = "\n".join(part for part in parts if part)
    except (OSError, ValueError) as exc:
        print(f"Invalid turn reminder: {exc}", file=sys.stderr)
        return 1
    if text.strip():
        if hook_event == "UserPromptSubmit":
            print(json.dumps({"hookSpecificOutput": {
                "hookEventName": "UserPromptSubmit", "additionalContext": text,
            }}, ensure_ascii=False))
        elif hook_event == "PreInvocation":
            print(json.dumps({"injectSteps": [{"systemMessage": {"systemMessage": text}}]}, ensure_ascii=False))
        else:
            print(text)
    return 0


def runtime_main(argv: list[str] | None = None) -> int:
    import argparse
    import sys

    parser = argparse.ArgumentParser(prog="mukade-runtime")
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
        sys.stderr.reconfigure(encoding="utf-8")
    parser.add_argument("action", choices=("plan", "resume", "inputs", "record", "check", "complete", "step", "unlock",
                                           "session-context", "turn-reminder", "coordinator-server", PACKAGE_SERVER_ACTION))
    parser.add_argument("--package", type=Path, required=True)
    parser.add_argument("--project", type=Path, default=None)
    parser.add_argument("--task", default="")
    parser.add_argument("--confirm", action="store_true")
    parser.add_argument("--compact", action="store_true",
                        help="plan without a decision: return context and a compact catalog (see prompts/classify.md)")
    parser.add_argument("--focus", metavar="IDS",
                        help="with --compact: comma-separated capabilities, or discovery entries standing for theirs, returned in full; the others as a brief index")
    parser.add_argument("--brief", action="store_true",
                        help="with --compact: return every capability as a brief index (role and intents)")
    parser.add_argument("--new", action="store_true", help="Start a fresh map, replacing the previous map on confirmation")
    parser.add_argument("--amend", action="store_true",
                        help="Replan an active refined request; redo work unless explicitly selected with --preserve-completed")
    parser.add_argument("--direct", action="store_true", help="Persist outputs from a direct one-step task for follow-up turns")
    parser.add_argument("--verify-files", action="store_true", help="Verify path-typed outputs exist on disk")
    parser.add_argument("--preserve-completed", default="", help="Comma-separated completed step IDs explicitly judged reusable on --new or --amend")
    parser.add_argument("--stack", action="append", default=[])
    parser.add_argument("--outputs")
    parser.add_argument("--outputs-json")
    parser.add_argument("--result")
    parser.add_argument("--result-json")
    parser.add_argument("--step-data")
    parser.add_argument("--step-json")
    parser.add_argument("--map-id", help="map_id returned with the step")
    parser.add_argument("--capability", help="capability or step_id the evidence belongs to")
    parser.add_argument("--classification", help="JSON classification file or '-' for stdin")
    parser.add_argument("--classification-json", help="Inline JSON classification string")
    parser.add_argument("--token", help="Lock recovery token for unlock")
    parser.add_argument("--hook-event", choices=("SessionStart", "SubagentStart", "UserPromptSubmit", "PreInvocation"),
                        help="session-context or turn-reminder: emit the host's JSON envelope for this hook event")
    args = parser.parse_args(argv)
    if args.action == "coordinator-server":
        from .coordinator_server import serve
        return serve(args.package)
    if args.action == PACKAGE_SERVER_ACTION:
        from .package_server import serve
        return serve(args.package)  # before any catalog is loaded: the server reads only its own file
    if args.hook_event in ("SessionStart", "SubagentStart") and args.action != "session-context":
        parser.error(f"--hook-event {args.hook_event} requires session-context")
    if args.hook_event in ("UserPromptSubmit", "PreInvocation") and args.action != "turn-reminder":
        parser.error(f"--hook-event {args.hook_event} requires turn-reminder")
    if args.action == "turn-reminder":
        return _run_turn_reminder(args.package, args.project, args.hook_event)
    if args.action == "session-context":
        # Explicit JSON keeps policy starting with { or [ from becoming hook controls.
        # Invalid declared text must be visible
        # as a hook failure instead of a successful session silently missing its policy.
        try:
            from .delivery import always_on_limit
            document = load_delivery(args.package, packaged=True)
            if document is not None and not isinstance(document, dict):
                raise ValueError("delivery.json must be an object")
            text = (document or {}).get("always_on", "")
            limit = always_on_limit(document)
            if not isinstance(text, str) or len(text) > limit:
                raise ValueError(f"always_on must be text of at most {limit} characters "
                                 "(one allowance for each source with an always-on decision)")
            # The Mukade system section goes first, as on every other host's policy file (ADR-0037).
            from .system_section import injected_text
            sources = args.package / "sources.json"
            manifest = json.loads(sources.read_text(encoding="utf-8")) if sources.is_file() else {}
            raw_plugin = manifest.get("plugin") if isinstance(manifest, dict) else None
            if raw_plugin is not None and not isinstance(raw_plugin, dict):
                raise ValueError("sources.json plugin must be an object")
            plugin = {"name": "Mukade", "command": "mukade", **(raw_plugin or {})}
            capabilities = [parse_capability(path) for path in sorted((args.package / "capabilities").glob("*.md"))]
            text = injected_text(text, plugin, capabilities, (load_entries(args.package) or {}).get("entries"))
        except (OSError, ValueError) as exc:
            print(f"Invalid delivery session policy: {exc}", file=sys.stderr)
            return 1
        if text.strip():
            if args.hook_event:
                print(json.dumps({"hookSpecificOutput": {
                    "hookEventName": args.hook_event, "additionalContext": text,
                }}, ensure_ascii=False))
            else:
                print(text)
        return 0
    try:
        stdin_consumers = sum(
            1 for val in (args.classification, args.outputs, args.result, args.step_data) if val == "-"
        )
        if stdin_consumers > 1:
            raise ValueError("At most one CLI option may read from '-' (stdin) per invocation")
        stdin_text = _read_stdin() if stdin_consumers == 1 else None

        project_dir = args.project if args.project is not None else Path.cwd()
        coordinator = Coordinator(args.package, project_dir, migrate_legacy=args.action != "unlock")
        if args.action == "plan":
            stack = detect_stack(
                project_dir,
                set(args.stack),
                rules=coordinator.stack_rules,
                conflict_groups=coordinator.stack_conflicts,
            )
            classification = _load_cli_json(args.classification, args.classification_json, "classification", stdin_text)
            preserved = [s.strip() for s in args.preserve_completed.split(",") if s.strip()] or None
            focus = None
            if args.focus is not None or args.brief:
                if not args.compact:
                    raise ValueError("--focus and --brief need --compact")
                focus = {s.strip() for s in (args.focus or "").split(",") if s.strip()}
            result = coordinator.propose(args.task, stack, new=args.new or bool(preserved),
                                         classification=classification, compact=args.compact, amend=args.amend,
                                         focus=focus)
            if args.confirm:
                if result["mode"] == "classification-required":
                    raise ValueError("AI classification is required before confirmation; run plan without --confirm first")
                if result["mode"] not in {"confirm", "direct"}:
                    raise ValueError("This task needs no map or confirmation")
                if result["mode"] == "confirm":
                    result = coordinator.confirm(
                        args.task,
                        result["plan"],
                        stack,
                        classification=classification,
                        preserve_completed=preserved,
                        amend=args.amend,
                    )
        elif args.action == "resume":
            result = coordinator.resume()
        elif args.action == "inputs":
            result = coordinator.native_inputs(args.capability)
        elif args.action == "record":
            payload = _load_cli_json(args.outputs, args.outputs_json, "outputs", stdin_text)
            if payload is None:
                raise ValueError("--outputs or --outputs-json is required")
            if args.direct:
                result = coordinator.record_direct(payload, args.capability)
            else:
                result = coordinator.record(payload, args.map_id, args.capability, verify_files=args.verify_files)
        elif args.action == "step":
            payload = _load_cli_json(args.step_data, args.step_json, "step", stdin_text)
            if payload is None:
                raise ValueError("--step-data or --step-json is required")
            result = coordinator.step_atomic(payload, args.map_id, args.capability, verify_files=args.verify_files)
        elif args.action == "complete":
            result = coordinator.complete(args.map_id)
        elif args.action == "unlock":
            result = coordinator.unlock(args.token)
        else:
            payload = _load_cli_json(args.result, args.result_json, "result", stdin_text)
            if payload is None:
                raise ValueError("--result or --result-json is required")
            result = coordinator.record_check(payload, args.map_id, args.capability)
    except (OSError, ValueError, KeyError, json.JSONDecodeError) as exc:
        print(f"Mukade: {exc}", file=sys.stderr)
        return 1
    if args.compact:
        print(json.dumps(result, ensure_ascii=False, separators=(",", ":")))
    else:
        print(json.dumps(result, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(runtime_main())
