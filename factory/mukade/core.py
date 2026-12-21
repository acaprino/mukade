# mukade/core.py
"""Pure core logic: validation, parsing, plan resolution. No I/O side effects."""
from __future__ import annotations

import re
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any
import json

# ----------------------------------------------------------------------
# Constants
# ----------------------------------------------------------------------
RESERVED_COMMANDS = {
    "help", "clear", "compact", "init", "review", "plan", "model",
    "config", "status", "mcp", "agent", "login", "logout", "doctor", "bug",
}

SLUG_PATTERN = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$")
COMMIT_PATTERN = re.compile(r"^[a-f0-9]{40}$")
# A name Windows reads as a device, with or without an extension: `CON`, `aux.txt`, `COM1.tar.gz`. No file or folder
# can have one, so a plugin slug (it names the project file and the plugin's folders) and a member of a project file
# (mukade/project.py) cannot either.
_WINDOWS_DEVICE = re.compile(r"(?i)(con|prn|aux|nul|com[1-9]|lpt[1-9])")


def is_device_name(name: str) -> bool:
    """Whether Windows reads `name` as a device: its part before the first dot is one."""
    return bool(_WINDOWS_DEVICE.fullmatch(name.split(".", 1)[0]))


# .svg is text (XML), not binary media
BINARY_EXTS = {
    ".png", ".jpg", ".jpeg", ".webp", ".gif", ".mp4",
    ".woff", ".woff2", ".ttf", ".otf", ".ico"
}

MIT_MARKER = "Permission is hereby granted, free of charge"
APACHE_MARKER = "Apache License"
APACHE_VERSION_MARKER = "Version 2.0"

# ----------------------------------------------------------------------
# Data Classes
# ----------------------------------------------------------------------
@dataclass
class Capability:
    id: str
    role: str
    when: str
    after: list[str]
    outputs: list[str]
    checks: list[str]
    body: str
    path: Path
    intents: list[dict[str, Any]] = field(default_factory=list)
    tools: list[dict[str, Any]] = field(default_factory=list)
    hooks: list[dict[str, Any]] = field(default_factory=list)
    conflicts: list[str] = field(default_factory=list)
    # Output keys of other capabilities this one uses when they are recorded (optional data flow).
    # Its own outputs count as read without being listed (`receives`).
    reads: list[str] = field(default_factory=list)
    # Conditional prerequisites: {capability, label, when, reason}. The host AI judges `when` per task;
    # `label` is its AI-written summary for graph arrows, at most 5 words.
    needs: list[dict[str, str]] = field(default_factory=list)
    output_types: dict[str, str] = field(default_factory=dict)
    # AI-declared: a long or interactive step that gets a map even when it is the only step.
    resumable: bool = False
    # AI-declared check scope (ADR-0018): the checks a step serving each intent answers. Required with
    # more than one intent; without it a step would answer checks written for another intent.
    intent_checks: dict[str, list[str]] = field(default_factory=dict)
    # AI-declared: a check that applies only in some tasks, with that case in plain language. When the
    # host judges that it does not hold, it records the check as not-applicable with the reason.
    check_conditions: dict[str, str] = field(default_factory=dict)
    # Within a shared map only declared readers may receive this producer's outputs.
    restricted_handoff: bool = False

    def checks_for(self, intent: str | None) -> list[str]:
        """The checks a step serving `intent` answers; None is a step reached only through `after`."""
        if not self.intent_checks:
            return list(self.checks)
        if intent is None:
            scopes = {frozenset(names) for names in self.intent_checks.values()}
            if len(scopes) != 1:
                raise ValueError(f"Capability {self.id} scopes different checks per intent, and this step "
                                 "has no AI-chosen intent")
            scoped = next(iter(scopes))
        elif intent in self.intent_checks:
            scoped = frozenset(self.intent_checks[intent])
        else:
            raise ValueError(f"Capability {self.id} declares no checks for intent {intent}")
        return [name for name in self.checks if name in scoped]

    def receives(self, key: str) -> bool:
        """Whether a recorded output key reaches this capability: one it reads, or one of its own outputs.

        A producer revising its earlier result needs that result, so its own outputs are read implicitly
        (ADR-0043); `reads` lists only other capabilities' keys.
        """
        return key in self.reads or key in self.outputs

    @property
    def after_str(self) -> str:
        return ", ".join(self.after) if self.after else "—"

    @property
    def outputs_str(self) -> str:
        return ", ".join(self.outputs) if self.outputs else "—"


@dataclass
class RouterRow:
    id: str
    role: str
    when: str
    after: str  # stored as displayed string
    outputs: str
    intents: str = ""

    def after_list(self) -> list[str]:
        return [d.strip() for d in self.after.split(",") if d.strip() and d.strip() != "—"]

    def outputs_list(self) -> list[str]:
        return [o.strip() for o in self.outputs.split(",") if o.strip()]

    def intents_list(self) -> list[str]:
        return [i.strip() for i in self.intents.split(",") if i.strip()]


# ----------------------------------------------------------------------
# Plugin Identity Validation
# ----------------------------------------------------------------------
def read_json_object(path: Path) -> dict[str, Any]:
    """Read package metadata and report a malformed file by name."""
    try:
        raw = path.read_text(encoding="utf-8")
        value = json.loads(raw)
        # A JSON Unicode escape can decode to a lone surrogate even when the file is valid UTF-8.
        if "\\u" in raw:
            json.dumps(value, ensure_ascii=False).encode("utf-8")
    except UnicodeEncodeError as exc:
        raise ValueError(f"{path.name} contains an invalid Unicode escape") from exc
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise ValueError(f"{path.name} is not valid JSON: {exc}") from exc
    except RecursionError as exc:
        raise ValueError(f"{path.name} is nested too deeply") from exc
    if not isinstance(value, dict):
        raise ValueError(f"{path.name} must be an object")
    return value


def catalog_source_ids(sources: Any) -> set[str]:
    if not isinstance(sources, list) or any(
        not isinstance(source, dict) or not isinstance(source.get("id"), str) or not source["id"].strip()
        for source in sources
    ):
        raise ValueError("sources.json sources must be an array of objects with source ids")
    return {source["id"] for source in sources}


def plugin_description(plugin: dict[str, Any]) -> str:
    """Host manifests require text even when the optional description is absent or unusable."""
    text = plugin.get("description")
    return text.strip() if isinstance(text, str) and text.strip() else plugin["name"]


def validate_plugin_identity(plugin: dict[str, Any], installed_roots: list[Path] | None = None) -> list[str]:
    """Return identity errors, optionally checking caller-approved host roots."""
    if not isinstance(plugin, dict):
        return ["sources.json plugin must be an object"]
    errors: list[str] = []
    slug = plugin.get("slug", "")
    name = plugin.get("name", "")
    command = plugin.get("command", "")
    version = plugin.get("version", "")

    if not isinstance(slug, str) or not slug:
        errors.append("plugin.slug is required")
    elif not SLUG_PATTERN.fullmatch(slug):
        errors.append(f"plugin.slug must be kebab-case (lowercase, hyphens): {slug}")
    elif is_device_name(slug):
        errors.append(f"plugin.slug '{slug}' is a name Windows keeps for a device: no folder can have it")
    elif slug in RESERVED_COMMANDS:
        errors.append(f"plugin.slug '{slug}' is a reserved host command")
    elif slug.startswith(("claude-", "anthropic-", "anthropics-", "cc-plugin-")) or slug in {"claude", "anthropic", "anthropics", "claude-code", "claude-mods", "synced", "anthropic-skills"}:
        errors.append(f"plugin.slug '{slug}' is reserved by the host")

    if not isinstance(name, str) or not name.strip():
        errors.append("plugin.name is required")

    if not isinstance(command, str) or not command:
        errors.append("plugin.command is required")
    elif not SLUG_PATTERN.fullmatch(command):
        errors.append(f"plugin.command must be kebab-case: {command}")
    elif command in RESERVED_COMMANDS:
        errors.append(f"plugin.command '{command}' is a reserved host command")

    if not isinstance(version, str) or not version.strip():
        errors.append("plugin.version is required")

    install_policy = plugin.get("install_policy", "auto")
    if not isinstance(install_policy, str) or install_policy not in {"auto", "confirm"}:
        errors.append("plugin.install_policy must be auto or confirm")

    if "turn_reminder" in plugin and not isinstance(plugin["turn_reminder"], bool):
        errors.append("plugin.turn_reminder must be a boolean")

    language = plugin.get("language", "en")
    if not isinstance(language, str) or language not in {"en", "it"}:
        errors.append("plugin.language must be en or it")

    replaces = plugin.get("replaces", [])
    if not isinstance(replaces, list) or any(not isinstance(r, str) or not r.strip() for r in replaces):
        errors.append("plugin.replaces must be a list of skill or plugin names this package absorbs")

    if not errors and installed_roots:
        errors += installed_name_errors(plugin, installed_roots)
    return errors


def installed_name_errors(plugin: dict[str, Any], roots: list[Path], shortcuts: tuple[str, ...] = ()) -> list[str]:
    """Check the package's names against skills and commands in caller-supplied host roots."""
    slug, command = plugin["slug"], plugin["command"]
    names = {name: f"command name {name}" for name in shortcuts}
    names[command] = "plugin.command"
    errors = []

    def collision(name: str, kind: str, path: Path) -> None:
        if label := names.get(name.casefold()):
            errors.append(f"{label} collides with installed {kind}: {path}")

    for root in roots:
        if not root.is_dir():
            errors.append(f"installed host root not found: {root}")
            continue
        for candidate in root.iterdir():
            if not candidate.is_dir():
                if shortcuts and candidate.suffix.lower() == ".md":
                    collision(candidate.stem, "command", candidate)
                continue
            manifest = candidate / ".claude-plugin" / "plugin.json"
            if manifest.is_file():
                try:
                    other = read_json_object(manifest)
                except (OSError, ValueError):
                    other = {}
                if other.get("name") == slug or candidate.name == slug:
                    errors.append(f"plugin.slug collides with installed plugin: {candidate}")
            for skill in candidate.glob("skills/*/SKILL.md"):
                collision(skill.parent.name, "skill", skill.parent)
            if (candidate / "SKILL.md").is_file():
                collision(candidate.name, "skill", candidate)
            if not shortcuts:
                continue
            for pattern in ("prompts/*.md", "commands/*.md", "command/*.md"):
                for prompt in candidate.glob(pattern):
                    collision(prompt.stem, "command", prompt)
            if candidate.name in {"prompts", "commands", "command"}:
                for prompt in candidate.glob("*.md"):
                    collision(prompt.stem, "command", prompt)
            registered = candidate / "commands.json"
            if registered.is_file():
                try:
                    declared = json.loads(registered.read_text(encoding="utf-8"))
                except (OSError, ValueError):
                    continue
                if isinstance(declared, list):
                    for entry in declared:
                        if isinstance(entry, dict) and isinstance(entry.get("name"), str):
                            collision(entry["name"], "command", registered)

    return errors


# ----------------------------------------------------------------------
# Capability Parsing
# ----------------------------------------------------------------------
CAP_FIELDS = ("id", "role", "when", "after", "outputs", "checks", "intents", "tools", "hooks", "conflicts")
ALLOWED_CAP_FIELDS = frozenset(CAP_FIELDS) | {"reads", "needs", "output_types", "resumable", "intent_checks",
                                              "check_conditions", "restricted_handoff"}
CHECK_STATUSES = frozenset({"pass", "fail", "not-tested", "not-applicable"})


def validate_intents(intents: Any) -> list[str]:
    """Validate the AI-authored catalog's shape, never its semantic classification."""
    if not isinstance(intents, list) or not intents:
        return ["intents must be a nonempty array of AI-authored records"]
    errors = []
    seen = set()
    for item in intents:
        if not isinstance(item, dict) or set(item) != {"id", "description", "excludes"}:
            errors.append("each intent requires exactly id, description and excludes")
            continue
        identifier = item["id"]
        if not isinstance(identifier, str) or not re.fullmatch(r"[a-z0-9]+(?:[.-][a-z0-9]+)*", identifier):
            errors.append("intent id must be a lowercase dotted or kebab-case identifier")
        elif identifier in seen:
            errors.append(f"duplicate intent id: {identifier}")
        else:
            seen.add(identifier)
        if not isinstance(item["description"], str) or not item["description"].strip():
            errors.append("intent description must be nonempty")
        if not isinstance(item["excludes"], list) or any(not isinstance(x, str) or not x.strip() for x in item["excludes"]):
            errors.append("intent excludes must be a list of nonempty strings")
    return errors


def validate_check_scope(intents: Any, checks: list[str], intent_checks: dict[str, list[str]],
                         check_conditions: dict[str, str]) -> list[str]:
    """Shape of the AI-declared check scope; which check fits which intent stays an AI judgment."""
    errors = []
    ids = [item["id"] for item in intents if isinstance(item, dict) and isinstance(item.get("id"), str)] \
        if isinstance(intents, list) else []
    if len(set(checks)) != len(checks):
        errors.append("duplicate check name")
    if intent_checks:
        missing = [identifier for identifier in ids if identifier not in intent_checks]
        unknown = sorted(set(intent_checks) - set(ids))
        if missing:
            errors.append("intent_checks declares no checks for intent(s) " + ", ".join(missing))
        if unknown:
            errors.append("intent_checks names unknown intent(s) " + ", ".join(unknown))
        for identifier, names in intent_checks.items():
            if not names:
                errors.append(f"intent_checks for {identifier} is empty")
            if len(set(names)) != len(names):
                errors.append(f"intent_checks for {identifier} repeats a check")
            undeclared = [name for name in names if name not in checks]
            if undeclared:
                errors.append(f"intent_checks for {identifier} names undeclared check(s) " + ", ".join(undeclared))
        uncovered = [name for name in checks if not any(name in names for names in intent_checks.values())]
        if uncovered:
            errors.append("check(s) " + ", ".join(uncovered) + " apply to no intent in intent_checks")
    elif len(ids) > 1:
        errors.append(f"{len(ids)} intents but no intent_checks: declare the checks a step serving each intent "
                      "answers, or every step answers checks written for its other intents")
    unknown_conditions = [name for name in check_conditions if name not in checks]
    if unknown_conditions:
        errors.append("check_conditions names undeclared check(s) " + ", ".join(unknown_conditions))
    return errors

def validate_operations(tools: Any, hooks: Any) -> list[str]:
    """Host-independent operational metadata, not executable tool/hook wiring."""
    errors = []
    if not isinstance(tools, list):
        return ["tools must be an array"]
    names = set()
    for tool in tools:
        if (not isinstance(tool, dict) or set(tool) != {"name", "purpose", "required"}
                or not isinstance(tool["name"], str) or not tool["name"].strip()
                or not isinstance(tool["purpose"], str) or not tool["purpose"].strip()
                or not isinstance(tool["required"], bool)):
            errors.append("each tool requires name, purpose and boolean required")
        elif tool["name"] in names:
            errors.append(f"duplicate tool: {tool['name']}")
        else:
            names.add(tool["name"])
    if not isinstance(hooks, list):
        return errors + ["hooks must be an array"]
    for hook in hooks:
        if (not isinstance(hook, dict) or set(hook) != {"event", "action", "tools", "policy"}
                or any(not isinstance(hook[k], str) or not hook[k].strip() for k in ("event", "action", "policy"))
                or hook["policy"] not in {"manual", "host-approved", "active"}
                or not isinstance(hook["tools"], list)
                or any(not isinstance(name, str) or name not in names for name in hook["tools"])):
            errors.append("each hook requires event, action, declared tools and policy manual|host-approved|active")
    return errors


def parse_capability(path: Path) -> Capability:
    """Parse a capabilities/<id>.md file, return Capability dataclass."""
    text = path.read_text(encoding="utf-8")
    lines = text.splitlines()
    if not lines or lines[0].strip() != "---":
        raise ValueError(f"{path}: missing YAML front matter (---)")
    try:
        end = next(i for i in range(1, len(lines)) if lines[i].strip() == "---")
    except StopIteration:
        raise ValueError(f"{path}: malformed front matter")
    fm_text = "\n".join(lines[1:end]).strip()
    body = "\n".join(lines[end + 1:]).strip()

    front: dict[str, Any] = {}
    for line_num, line in enumerate(fm_text.splitlines(), 1):
        line = line.strip()
        if not line:
            continue
        if line == "-" or line.startswith("- "):
            raise ValueError(f"{path}:{line_num}: multiline YAML block lists are not supported in capability frontmatter; use single-line JSON arrays")
        if ":" not in line:
            raise ValueError(f"{path}:{line_num}: frontmatter line must contain ':': {line}")
        k, raw_v = line.split(":", 1)
        k = k.strip()
        raw_v = raw_v.strip()

        # Try to parse as JSON first (handles arrays, objects, strings, numbers, booleans)
        try:
            v = json.loads(raw_v)
        except json.JSONDecodeError:
            if raw_v.startswith(("[", "{", '"')):
                raise ValueError(f"{path}:{line_num}: invalid frontmatter value: {raw_v}")
            # Fall back to raw string (strip surrounding quotes if present)
            if (raw_v.startswith('"') and raw_v.endswith('"')) or \
               (raw_v.startswith("'") and raw_v.endswith("'")):
                v = raw_v[1:-1]
            else:
                v = raw_v

        if k in front:
            raise ValueError(f"{path}:{line_num}: duplicate frontmatter key: {k}")
        front[k] = v

    unknown_fields = sorted(set(front) - ALLOWED_CAP_FIELDS)
    if unknown_fields:
        raise ValueError(f"{path}: unknown frontmatter fields: {unknown_fields}")
    missing = [f for f in CAP_FIELDS if f not in front]
    if missing:
        raise ValueError(f"{path}: missing frontmatter fields: {missing}")

    for key in ("id", "role", "when"):
        if not isinstance(front[key], str) or not front[key].strip():
            raise ValueError(f"{path}: {key} must be a nonempty string")
    front.setdefault("reads", [])  # optional eleventh field
    front.setdefault("needs", [])  # optional twelfth field: AI-judged conditional prerequisites
    front.setdefault("resumable", False)  # optional: declared step weight, never inferred from step count
    if not isinstance(front["resumable"], bool):
        raise ValueError(f"{path}: resumable must be true or false")
    front.setdefault("restricted_handoff", False)
    if not isinstance(front["restricted_handoff"], bool):
        raise ValueError(f"{path}: restricted_handoff must be true or false")
    front.setdefault("output_types", {})  # optional thirteenth field: output verification hints
    if not isinstance(front["output_types"], dict) or any(
        not isinstance(k, str) or k not in front.get("outputs", []) or v not in {"path", "text", "external"}
        for k, v in front["output_types"].items()
    ):
        raise ValueError(f"{path}: output_types must map declared output keys to path, text or external")
    front.setdefault("intent_checks", {})  # optional: AI-declared check scope per intent (ADR-0018)
    if not isinstance(front["intent_checks"], dict) or any(
            not isinstance(names, list) or any(not isinstance(name, str) or not name.strip() for name in names)
            for names in front["intent_checks"].values()):
        raise ValueError(f"{path}: intent_checks must map each intent id to a list of check names")
    front.setdefault("check_conditions", {})  # optional: when a check applies, judged per task by the host AI
    if not isinstance(front["check_conditions"], dict) or any(
            not isinstance(when, str) or not when.strip() for when in front["check_conditions"].values()):
        raise ValueError(f"{path}: check_conditions must map check names to plain-language conditions")
    for need in front["needs"] if isinstance(front["needs"], list) else [None]:
        if (not isinstance(need, dict) or set(need) != {"capability", "label", "when", "reason"}
                or any(not isinstance(v, str) or not v.strip() for v in need.values())):
            raise ValueError(f"{path}: each needs entry requires nonempty capability, label, when and reason strings")
        if len(need["label"].split()) > 5:
            raise ValueError(f"{path}: needs label must be at most 5 words: {need['label']}")
    for key in ("after", "outputs", "checks", "conflicts", "reads"):
        if not isinstance(front[key], list) or any(not isinstance(x, str) or not x for x in front[key]):
            raise ValueError(f"{path}: {key} must be a list of nonempty strings")

    intent_errors = validate_intents(front["intents"])
    if intent_errors:
        raise ValueError(f"{path}: {'; '.join(intent_errors)}")
    operation_errors = validate_operations(front["tools"], front["hooks"])
    if operation_errors:
        raise ValueError(f"{path}: {'; '.join(operation_errors)}")

    if front["id"] != path.stem:
        raise ValueError(f"{path}: capability id '{front['id']}' does not match filename '{path.stem}'")

    # Parse after/outputs as lists
    after_val = front["after"]
    if isinstance(after_val, list):
        after_list = [str(d).strip() for d in after_val if str(d).strip()]
    else:
        after_list = [d.strip() for d in str(after_val).split(",") if d.strip() and d.strip() != "—"]

    outputs_val = front["outputs"]
    if isinstance(outputs_val, list):
        outputs_list = [str(o).strip() for o in outputs_val if str(o).strip()]
    else:
        outputs_list = [o.strip() for o in str(outputs_val).split(",") if o.strip()]

    checks_val = front["checks"]
    if isinstance(checks_val, list):
        checks_list = [str(c).strip() for c in checks_val if str(c).strip()]
    else:
        checks_list = [c.strip() for c in str(checks_val).split(",") if c.strip()]

    if "## Sources" not in body:
        raise ValueError(f"{path}: missing ## Sources provenance section")

    return Capability(
        id=front["id"],
        role=front["role"],
        when=front["when"],
        after=after_list,
        outputs=outputs_list,
        checks=checks_list,
        body=body,
        path=path,
        intents=front["intents"],
        tools=front["tools"],
        hooks=front["hooks"],
        conflicts=front["conflicts"],
        reads=[key.strip() for key in front["reads"]],
        needs=front["needs"],
        output_types=dict(front["output_types"]),
        resumable=front["resumable"],
        restricted_handoff=front["restricted_handoff"],
        intent_checks={key: list(names) for key, names in front["intent_checks"].items()},
        check_conditions=dict(front["check_conditions"]),
    )


# ----------------------------------------------------------------------
# Capability & Router Validation
# ----------------------------------------------------------------------
def parse_router(path: Path) -> list[RouterRow]:
    raw_lines = path.read_text(encoding="utf-8").splitlines()
    # The cap keeps the router's text short. Catalog rows are one per capability and grow with
    # every absorbed source, so they do not count (ADR-0015).
    if sum(1 for line in raw_lines if not line.lstrip().startswith("|")) > 80:
        raise ValueError(f"{path}: router exceeds 80 lines of text (catalog rows are not counted)")
    # Harmonizer merge audits are documentation, never router rows.
    lines = []
    in_comment = False
    for line in raw_lines:
        stripped = line.strip()
        if in_comment:
            if "-->" in stripped:
                in_comment = False
            continue
        if stripped.startswith("<!--"):
            if "-->" not in stripped:
                in_comment = True
            continue
        lines.append(line)
    table = [line.strip() for line in lines if line.strip().startswith("|")]
    if len(table) < 2:
        raise ValueError(f"{path}: missing router table")
    def cells(line: str) -> list[str]:
        if not line.endswith("|"):
            raise ValueError(f"{path}: malformed router row: {line}")
        return [part.strip() for part in line.split("|")[1:-1]]
    if cells(table[0]) != ["id", "role", "when", "after", "outputs", "intents"]:
        raise ValueError(f"{path}: invalid router header; regenerate with the AI harmonizer (six columns including intents)")
    if len(cells(table[1])) != 6 or any(not re.fullmatch(r":?-{3,}:?", x) for x in cells(table[1])):
        raise ValueError(f"{path}: invalid table separator")
    rows = []
    for line in table[2:]:
        parts = cells(line)
        if len(parts) != 6 or any(not p for p in parts):
            raise ValueError(f"{path}: expected six nonempty columns: {line}")
        rows.append(RouterRow(*parts))
    return rows


_PACKAGED_SKILL_MD = re.compile(r"<(?:package_root|[A-Z]{2})>[^\s`'\")]*SKILL\.md")


def validate_capabilities_and_router(
    capabilities: list[Capability],
    router_rows: list[RouterRow],
    registered_sources: set[str] | None = None,
    plugin_slug: str | None = None,
    *,
    allow_empty: bool = False,
) -> list[str]:
    """Validate capabilities and router rows; allow empty only after validating declared session delivery."""
    errors: list[str] = []
    if isinstance(capabilities, Path) and isinstance(router_rows, Path):
        try:
            capabilities = [parse_capability(p) for p in sorted(capabilities.glob("*.md"))]
            router_rows = parse_router(router_rows)
        except (OSError, ValueError) as exc:
            return [str(exc)]

    if not capabilities and not allow_empty:
        errors.append("no capabilities provided")
    if not router_rows and not allow_empty:
        errors.append("no router rows provided")

    # 1-to-1 correspondence
    cap_ids = {c.id for c in capabilities}
    router_ids = {r.id for r in router_rows}
    if cap_ids != router_ids:
        missing_in_router = cap_ids - router_ids
        missing_in_caps = router_ids - cap_ids
        if missing_in_router:
            errors.append(f"Capabilities missing from ROUTER.md: {sorted(missing_in_router)}")
        if missing_in_caps:
            errors.append(f"ROUTER.md references missing capabilities: {sorted(missing_in_caps)}")

    # Duplicate IDs
    if registered_sources is not None:
        for cap in capabilities:
            sources = set(re.findall(r"(?im)^\s*(?:-\s*)?Source:\s*([a-z0-9][a-z0-9-]*)", cap.body))
            if not sources:
                errors.append(f"Capability {cap.id}: no registered source provenance")
            unknown = sorted(sources - registered_sources)
            if unknown:
                errors.append(f"Capability {cap.id}: unregistered source(s): {', '.join(unknown)}")
    for cap in capabilities:
        packaged = _PACKAGED_SKILL_MD.search(cap.body)
        if packaged:
            errors.append(f"Capability {cap.id}: {packaged.group(0)} is a packaged helper; packaged source skills are "
                          "stored as SKILL.source.md, so refer to that name")
    if plugin_slug is not None:
        for cap in capabilities:
            for slug in ("mukade", "muro"):
                if plugin_slug != slug and f".{slug}/" in cap.body:
                    errors.append(
                        f"Capability {cap.id}: hardcodes .{slug}/ path for plugin slug '{plugin_slug}'; use <state_dir>/ or recorded_outputs"
                    )
    seen: set[str] = set()
    for c in capabilities:
        errors.extend(f"Capability {c.id}: {error}" for error in validate_intents(c.intents))
        errors.extend(f"Capability {c.id}: {error}" for error in validate_operations(c.tools, c.hooks))
        errors.extend(f"Capability {c.id}: {error}"
                      for error in validate_check_scope(c.intents, c.checks, c.intent_checks, c.check_conditions))
        if c.when != "—" and any(not re.fullmatch(r"stack:[a-z0-9]+(?:[.-][a-z0-9]+)*", token.strip()) for token in c.when.split(",")):
            errors.append(f"Capability {c.id}: when accepts only stack constraints or —; classify intents separately")
        if c.id in seen:
            errors.append(f"Duplicate capability id: {c.id}")
        seen.add(c.id)

    seen.clear()
    for r in router_rows:
        if r.id in seen:
            errors.append(f"Duplicate router row id: {r.id}")
        seen.add(r.id)

    # Cycle detection in `after`
    graph: dict[str, list[str]] = {c.id: c.after + [n["capability"] for n in c.needs] for c in capabilities}
    by_id = {c.id: c for c in capabilities}
    for c in capabilities:
        for conflict in c.conflicts:
            if conflict not in by_id or conflict == c.id:
                errors.append(f"Capability {c.id}: invalid conflict reference {conflict}")
        for dep in c.after:
            if dep not in graph:
                errors.append(f"Capability {c.id}: missing prerequisite {dep}")
            elif len({frozenset(names) for names in by_id[dep].intent_checks.values()}) > 1:
                errors.append(f"Capability {c.id}: prerequisite {dep} scopes different checks per intent, but a step "
                              "reached only through after has no AI-chosen intent; declare it in needs, or give "
                              "its intents one check scope")
        required = [need["capability"] for need in c.needs]
        if len(set(required)) != len(required):
            errors.append(f"Capability {c.id}: duplicate needs entry")
        for target in required:
            other = by_id.get(target)
            if other is None or target == c.id:
                errors.append(f"Capability {c.id}: needs unknown capability {target}")
            elif target in c.after:
                errors.append(f"Capability {c.id}: {target} is already an unconditional prerequisite (after)")
            elif other.role == c.role or target in c.conflicts or c.id in other.conflicts:
                errors.append(f"Capability {c.id}: needs {target}, which is an alternative or a conflict")
        if len(set(c.reads)) != len(c.reads):
            errors.append(f"Capability {c.id}: duplicate reads entry")
        for key in c.reads:
            if key in c.outputs:
                errors.append(f"Capability {c.id}: reads its own output {key}; a capability receives its own "
                              "outputs without listing them")
            elif not any(key in other.outputs for other in capabilities if other.id != c.id):
                errors.append(f"Capability {c.id}: reads {key}, which no other capability produces")
    for r in router_rows:
        cap = by_id.get(r.id)
        if cap and (r.role != cap.role or r.when != cap.when or r.after_list() != cap.after or r.outputs_list() != cap.outputs
                    or r.intents_list() != [i["id"] for i in cap.intents if isinstance(i, dict) and "id" in i]):
            errors.append(f"Router row {r.id} disagrees with capability frontmatter")

    def has_cycle(node: str, visited: set[str], stack: set[str], path: list[str]) -> list[str] | None:
        visited.add(node)
        stack.add(node)
        path.append(node)
        for dep in graph.get(node, []):
            if dep not in visited:
                result = has_cycle(dep, visited, stack, path)
                if result:
                    return result
            elif dep in stack:
                # Found cycle, return the cycle path
                cycle_start = path.index(dep)
                return path[cycle_start:] + [dep]
        stack.remove(node)
        path.pop()
        return None

    visited: set[str] = set()
    for n in graph:
        if n not in visited:
            cycle = has_cycle(n, visited, set(), [])
            if cycle:
                errors.append(f"Cycle detected in 'after'/'needs' dependencies: {' -> '.join(cycle)}")
                break

    return errors


# ----------------------------------------------------------------------
# Legacy API: fail closed instead of choosing capabilities by role.
# ----------------------------------------------------------------------
def resolve_plan(
    router_rows: list[RouterRow],
    roles_needed: list[str],
    stack_tokens: set[str],
    satisfied_outputs: set[str]
) -> list[str]:
    """Keep legacy imports usable, but never derive a selection from role names."""
    raise ValueError(
        "Role-based resolve_plan is disabled; request host AI classification through "
        "Coordinator.propose or plan, then submit the explicit decision with --classification. "
        "Roles, intent tokens and catalog order cannot select capabilities."
    )
