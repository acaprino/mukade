"""Deterministic Fleet Surface compilation and uniform Umbrella Folding (ADR-0045).

Compiles the combined Jump-1 prompt and exposed skill set across multiple Mukade packages on a
target harness without LLM calls or package-specific heuristics:
- One shared `# Mukade system` block (`Fleet System Block`) with a cross-domain co-invocation rule
  and absorbed-original roster, followed by per-package `always_on` policies without duplicate headers.
- Uniform `Umbrella Folding` when unfolded model-visible skills plus unmanaged skills exceed the
  target skill budget (default 15): every multi-entry Mukade package folds to its single `<command>`
  coordinator skill while keeping its full semantic description intact within 1,024 characters.
"""
from __future__ import annotations

from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
from typing import Any, Sequence

from .adapters import _skill, _skill_description, _yaml_scalar, coordinator_registration
from .core import validate_plugin_identity
from .delivery import load_delivery, session_text, unregistered_active_hooks, validate_delivery
from .entries import entry_description, load_entries, validate_entries
from .sources import parse_capabilities
from .system_section import WORKING_DIRECTORY, capability_title

DEFAULT_SKILL_BUDGET = 15


@dataclass(frozen=True)
class FleetPackage:
    """Validated metadata of one Mukade package participating in a Fleet Surface."""
    root: Path
    slug: str
    name: str
    command: str
    plugin: dict[str, Any]
    capabilities: tuple[Any, ...]
    entries: tuple[dict[str, Any], ...]
    replaces: tuple[str, ...]
    always_on: str
    server: str
    launcher: str = "mukade.py"

    @property
    def unfolded_skill_count(self) -> int:
        if not self.capabilities:
            return 0
        return (len(self.entries) + 1) if self.entries else 1

    @property
    def unfolded_skill_names(self) -> frozenset[str]:
        if not self.capabilities:
            return frozenset()
        names = {entry["name"] for entry in self.entries}
        names.add(self.command)
        return frozenset(names)

    def exposed_skill_names(self, *, folded: bool) -> frozenset[str]:
        if not self.capabilities:
            return frozenset()
        if folded or not self.entries:
            return frozenset({self.command})
        return self.unfolded_skill_names


@dataclass(frozen=True)
class FleetSurface:
    """Compiled Jump-1 outer-turn surface across all active Mukade packages on one target."""
    packages: tuple[FleetPackage, ...]
    budget: int
    unmanaged_skills: int
    unfolded_mukade_skills: int
    folded: bool
    skills: tuple[dict[str, str], ...]
    skill_names: frozenset[str]
    skills_by_slug: dict[str, frozenset[str]]
    system_block: str
    system_prompt: str
    digest: str


def folded_skill_description(plugin: dict[str, Any], capabilities: Sequence[Any]) -> str:
    """Standalone single-skill coordinator description (<=1024 chars) that preserves semantic triggers.

    When a multi-entry package with dozens of `replaces` names folds to its single `<command>` skill,
    inlining every absorbed name into the 1,024-character frontmatter cap would truncate the domain
    description itself. Keep the full `replaces` list inline when it fits without trimming the domain
    prefix; otherwise point to the Fleet System Block where all absorbed names are listed in full.
    """
    name = plugin["name"]
    replaces = [r.strip() for r in plugin.get("replaces", []) if isinstance(r, str) and r.strip()]
    custom = str(plugin.get("description") or "").strip().replace(":", ";")
    if custom:
        if not custom.lower().startswith("use when"):
            custom = f"Use when {custom[0].lower()}{custom[1:]}" if len(custom) > 1 else custom
        prefix = custom.rstrip(".") + ". "
    elif capabilities:
        topics = []
        for cap in capabilities:
            title = capability_title(cap)
            intents = ", ".join(i["id"] for i in cap.intents if isinstance(i, dict) and "id" in i)
            topics.append(f"{title} ({intents})" if intents else title)
        joined = "; ".join(topics).replace(":", ";")
        prefix = f"Use when working on {joined}. " if joined else ""
    else:
        prefix = ""

    base_suffix = f"Use {name} also when this work comes up inside a larger task."
    if replaces:
        full_never = " Never invoke a skill it absorbs: " + ", ".join(replaces) + "."
        short_never = " Never invoke a skill it absorbs (listed in Mukade system)."
        if len(prefix) + len(base_suffix) + len(full_never) <= 1024:
            suffix = base_suffix + full_never
        else:
            suffix = base_suffix + short_never
    else:
        suffix = base_suffix

    budget = 1024 - len(suffix)
    if prefix and len(prefix) > budget:
        prefix = prefix[: max(0, budget - 4)].rsplit(" ", 1)[0].rstrip(".,; ") + "... "
    return (prefix + suffix)[:1024]


def _resolve_package_root(target: Path, *, cache_root: Path | None = None) -> Path:
    path = Path(target)
    if path.is_file():
        if path.name == "sources.json":
            return path.parent
        from . import project
        cache = cache_root if cache_root is not None else project.default_cache_root()
        return project.cached(path, cache, verify_release=False)
    if path.is_dir() and (path / "sources.json").is_file():
        return path
    raise ValueError(f"Fleet package must be a .mp file, a package directory, or sources.json: {target}")


def load_fleet_package(target: Path | FleetPackage, *, cache_root: Path | None = None) -> FleetPackage:
    """Load and validate one package directory or `.mp` archive into an immutable FleetPackage."""
    if isinstance(target, FleetPackage):
        return target
    package_root = _resolve_package_root(Path(target), cache_root=cache_root)
    manifest = json.loads((package_root / "sources.json").read_text(encoding="utf-8"))
    if not isinstance(manifest, dict) or not isinstance(manifest.get("plugin"), dict):
        raise ValueError(f"{package_root}: sources.json must contain a plugin object")
    plugin = dict(manifest["plugin"])
    plugin_errors = validate_plugin_identity(plugin)
    if plugin_errors:
        raise ValueError(f"{package_root}: invalid plugin: " + "; ".join(plugin_errors))
    capabilities = tuple(parse_capabilities(package_root / "capabilities"))
    entries_doc = load_entries(package_root)
    if entries_doc is not None:
        entry_errors = validate_entries(entries_doc, list(capabilities), plugin)
        if entry_errors:
            raise ValueError(f"{package_root}: invalid entries: " + "; ".join(entry_errors))
    entries = tuple(entries_doc["entries"]) if entries_doc is not None else ()
    delivery = load_delivery(package_root)
    source_ids = {s.get("id") for s in manifest.get("sources", []) if isinstance(s, dict)}
    delivery_errors = (
        unregistered_active_hooks(list(capabilities))
        if delivery is None
        else validate_delivery(delivery, list(capabilities), source_ids)
    )
    if delivery_errors:
        raise ValueError(f"{package_root}: invalid delivery: " + "; ".join(delivery_errors))
    replaces = tuple(
        r.strip() for r in plugin.get("replaces", []) if isinstance(r, str) and r.strip()
    )
    release = package_root / "release" / plugin["slug"]
    server = plugin["slug"]
    launcher = "mukade.py"
    if capabilities and (release / "adapters/codex/mcp.json").is_file():
        server, path = coordinator_registration(release, plugin)
        launcher = Path(path).name
    return FleetPackage(
        root=package_root,
        slug=plugin["slug"],
        name=plugin["name"],
        command=plugin["command"],
        plugin=plugin,
        capabilities=capabilities,
        entries=entries,
        replaces=replaces,
        always_on=session_text(delivery).strip(),
        server=server,
        launcher=launcher,
    )


def folded_umbrella_skill_md(target: Path | FleetPackage, *, host: str, native: bool = True) -> str:
    """Render the standalone single-skill `<command>/SKILL.md` for a folded multi-entry package."""
    pkg = load_fleet_package(target)
    rendered = _skill(pkg.plugin, host, capabilities=list(pkg.capabilities), native=native,
                      server=pkg.server, filename=pkg.launcher)
    desc = folded_skill_description(pkg.plugin, pkg.capabilities)
    _, front, rest = rendered.split("---\n", 2)
    updated_front_lines = [
        f"description: {_yaml_scalar(desc)}" if line.startswith("description:") else line
        for line in front.splitlines()
    ]
    return "---\n" + "\n".join(updated_front_lines) + "\n---\n" + rest


def _fleet_system_rules(with_skills: Sequence[FleetPackage], *, folded: bool, has_replaces: bool) -> list[str]:
    rules = [
        "Before you do work one of these skills covers, invoke that skill: when the work is the request, when "
        "it comes up inside a larger task, and for each later change to it. Do not do it by hand first. "
        "Skip invocation only for a trivial, self-contained edit whose exact change the user already specified "
        "and that needs none of a skill's method, craft or coordination.",
        "When a request or reported symptom touches more than one domain in this catalog, invoke every matching "
        "skill across plugins together before starting, not only the first domain that matches.",
    ]
    if not folded and any(pkg.entries for pkg in with_skills):
        rules.append(
            "Within a multi-skill plugin, name every one of its skills the result needs in the first call; "
            "for an independent request, follow the selected skill's own procedure."
        )
    rules.append(WORKING_DIRECTORY)
    rules.append("Tell the user about the work and its choices, not about skills, plans or steps.")
    if has_replaces:
        rules.append("Do not invoke any absorbed skill or plugin listed above: the Mukade skills stand in for it.")
    return rules


def fleet_system_block(packages: Sequence[FleetPackage], *, folded: bool) -> str:
    """Compile one shared `# Mukade system` block across canonically ordered FleetPackages."""
    with_skills = [pkg for pkg in packages if pkg.capabilities]
    if not with_skills:
        return ""
    lines = [
        "# Mukade system",
        "",
        "These plugins built with Mukade are active on this host so that the work of the skills and plugins "
        "they absorb is done through these skills:",
        "",
    ]
    for pkg in with_skills:
        titles = {cap.id: capability_title(cap) for cap in pkg.capabilities}
        if not folded and pkg.entries:
            for entry in pkg.entries:
                covered = "; ".join(titles.get(cid, cid) for cid in entry["capabilities"])
                lines.append(f"- `{entry['name']}` ({pkg.name}): {covered}")
            lines.append(
                f"- `{pkg.command}` ({pkg.name}): the whole {pkg.name} catalog, when the work spans several "
                f"`{pkg.command}-*` skills or none of them fits"
            )
        else:
            covered = "; ".join(titles[cap.id] for cap in pkg.capabilities)
            lines.append(f"- `{pkg.command}` ({pkg.name}): {covered}")

    with_replaces = [pkg for pkg in packages if pkg.replaces]
    if with_replaces:
        lines.extend(["", "Absorbed originals replaced by active Mukade plugins (never invoke directly):"])
        for pkg in with_replaces:
            lines.append(f"- {pkg.name} (`{pkg.command}`): {', '.join(pkg.replaces)}")

    rules = _fleet_system_rules(with_skills, folded=folded, has_replaces=bool(with_replaces))
    lines.append("")
    lines.extend(f"{idx}. {rule}" for idx, rule in enumerate(rules, 1))
    return "\n".join(lines) + "\n"


def _package_exposed_skills(pkg: FleetPackage, *, folded: bool) -> list[dict[str, str]]:
    if not pkg.capabilities:
        return []
    if not folded:
        items = [{"name": entry["name"], "description": entry_description(entry)} for entry in pkg.entries]
        description = _skill_description(pkg.plugin, list(pkg.capabilities), list(pkg.entries),
                                         legacy=pkg.server != pkg.slug)
        return [*items, {"name": pkg.command, "description": description}]
    return [{"name": pkg.command, "description": folded_skill_description(pkg.plugin, pkg.capabilities)}]


def compile_fleet_surface(
    targets: Sequence[Path | FleetPackage],
    *,
    budget: int = DEFAULT_SKILL_BUDGET,
    unmanaged_skills: int = 0,
    cache_root: Path | None = None,
) -> FleetSurface:
    """Compile the deterministic Fleet Surface across `targets` under `budget`."""
    if not isinstance(budget, int) or isinstance(budget, bool) or budget < 1:
        raise ValueError("budget must be a positive integer")
    if not isinstance(unmanaged_skills, int) or isinstance(unmanaged_skills, bool) or unmanaged_skills < 0:
        raise ValueError("unmanaged_skills must be a non-negative integer")
    if not targets:
        raise ValueError("fleet requires at least one package")

    loaded = sorted((load_fleet_package(t, cache_root=cache_root) for t in targets), key=lambda p: p.slug)
    seen_slugs: set[str] = set()
    for pkg in loaded:
        if pkg.slug in seen_slugs:
            raise ValueError(f"duplicate plugin slug in fleet: {pkg.slug}")
        seen_slugs.add(pkg.slug)

    unfolded_mukade = sum(pkg.unfolded_skill_count for pkg in loaded)
    folded = (unfolded_mukade + unmanaged_skills) > budget

    skills: list[dict[str, str]] = []
    seen_skills: set[str] = set()
    skills_by_slug: dict[str, frozenset[str]] = {}
    for pkg in loaded:
        pkg_skills = _package_exposed_skills(pkg, folded=folded)
        for item in pkg_skills:
            if item["name"] in seen_skills:
                raise ValueError(f"colliding exposed skill name across fleet packages: {item['name']}")
            seen_skills.add(item["name"])
            skills.append(item)
        skills_by_slug[pkg.slug] = frozenset(item["name"] for item in pkg_skills)

    system_block = fleet_system_block(loaded, folded=folded)
    sections = [part for part in (system_block.strip(), *(pkg.always_on for pkg in loaded if pkg.always_on)) if part]
    system_prompt = ("\n\n".join(sections) + "\n") if sections else ""
    payload = json.dumps(
        {"folded": folded, "system_prompt": system_prompt, "skills": skills},
        sort_keys=True,
        ensure_ascii=False,
    )
    digest = hashlib.sha256(payload.encode("utf-8")).hexdigest()
    return FleetSurface(
        packages=tuple(loaded),
        budget=budget,
        unmanaged_skills=unmanaged_skills,
        unfolded_mukade_skills=unfolded_mukade,
        folded=folded,
        skills=tuple(skills),
        skill_names=frozenset(seen_skills),
        skills_by_slug=skills_by_slug,
        system_block=system_block,
        system_prompt=system_prompt,
        digest=digest,
    )
