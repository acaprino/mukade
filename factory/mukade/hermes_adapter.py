"""Emit a native Hermes plugin; the host owns prompt assembly and permissions."""
from __future__ import annotations

import hashlib
import json
from pathlib import Path
import shutil

from .core import plugin_description
from .runtime_bundle import RUNTIME_ARCHIVE


_REGISTER_SKILLS = '''"""Generated native Hermes registration. No work runs until the host loads it."""
from pathlib import Path


def register(ctx):
    root = Path(__file__).resolve().parent
    for skill in sorted((root / "skills").glob("*/SKILL.md")):
        ctx.register_skill(skill.parent.name, skill)
'''


# Hermes accepts at most 4,000 characters in one system prompt section and 8,000 in all of
# them, and skips what is over (hermes_cli/plugins_dispatch.py, read at upstream 34ecc0fa,
# 2026-11-12). A longer policy keeps its words and changes channel: `pre_llm_call`, whose
# return the host appends to the turn's user message and replays with it.
_SECTION_LIMIT = 4000
# The host spills one hook return over `hooks.output_spill.max_chars` (default 10,000) to disk.
_PIECE_LIMIT = 8000

_TURN_HOOK = '''
    pieces = []
    for paragraph in policy.strip().split("\\n\\n"):
        if pieces and len(pieces[-1]) + 2 + len(paragraph) <= %d:
            pieces[-1] += "\\n\\n" + paragraph
        else:
            pieces.append(paragraph)

    def sent(piece, history):
        for message in history or ():
            if not isinstance(message, dict):
                continue
            for value in (message.get("api_content"), message.get("content")):
                parts = value if isinstance(value, list) else [value]
                for part in parts:
                    text = part.get("text") if isinstance(part, dict) else part
                    if isinstance(text, str) and piece in text:
                        return True
        return False

    def deliver(piece):
        # Once per session, and again when compression dropped it; never the same text twice.
        def policy_context(conversation_history=None, **_):
            return None if sent(piece, conversation_history) else {"context": piece}
        return policy_context

    for piece in pieces:
        ctx.register_hook("pre_llm_call", deliver(piece))
''' % _PIECE_LIMIT


def write_hermes_servers(root: Path, plugin: dict, mcp: dict, release: Path, source_ids: set[str]) -> None:
    """A portable Agent Plugins package that carries the declared MCP servers and the files they start from.

    Hermes reads `mcp.json` only from a package whose one manifest is `plugin.json`: beside a native
    `plugin.yaml` it is ignored (hermes_cli/plugin_validate.py, read at v0.23.1, 2026-11-21). The native
    plugin keeps the skills and the policy, which a portable package cannot register. An installed
    package is its own root, so it holds its own copy of each serving source's files, with the license
    of each and the release's notice.
    """
    root.mkdir()
    manifest = {"$schema": "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json",
                "name": plugin["slug"] + "-mcp", "version": plugin["version"],
                "description": f"{plugin['name']}: MCP servers of the unified plugin"}
    (root / "plugin.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
    (root / "mcp.json").write_text(json.dumps(mcp, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
    (root / "LICENSES").mkdir()
    shutil.copy2(release / "NOTICE.md", root / "NOTICE.md")
    for source in sorted(source_ids):
        license_file = release / "LICENSES" / f"{source}.txt"
        if license_file.is_file():
            shutil.copy2(license_file, root / "LICENSES" / license_file.name)
        if (release / "scripts" / source).is_dir():
            shutil.copytree(release / "scripts" / source, root / "scripts" / source)


_REMINDER_HOOK = '''
    reminder = (root / "reminder.md").read_text(encoding="utf-8").strip()
    _slug = %r
    _plugin_name = %r

    def active_anchor():
        import json as _json
        import re as _re
        try:
            skill = root / "skills" / %r
            bundle = skill / %r
            if bundle.is_file():
                from importlib.util import module_from_spec
                from zipimport import zipimporter
                loader = zipimporter(str(bundle / "mukade"))
                # Hermes may still be running when Sync replaces the archive at this path.
                loader.invalidate_caches()
                spec = loader.find_spec("state_location")
                if spec is None:
                    return ""
                location = module_from_spec(spec)
                loader.exec_module(location)
                state_directory = location.state_directory
            else:
                import runpy
                runtime_dir = "mukade" if (skill / "mukade").is_dir() else "muro"
                location = runpy.run_path(str(skill / runtime_dir / "state_location.py"))
                state_directory = location["state_directory"]
            state_dir = state_directory(Path.cwd(), _slug)
            state = _json.loads((state_dir / "state.json").read_text(encoding="utf-8"))
        except (OSError, ValueError, ImportError):
            return ""
        if not isinstance(state, dict) or state.get("schema_version") != 2 or state.get("map_status") != "active":
            return ""
        map_id, plan = state.get("map_id"), state.get("plan")
        if not isinstance(map_id, str) or not _re.fullmatch(r"[0-9a-f]{32}", map_id):
            return ""
        if (not isinstance(plan, list) or not (1 <= len(plan) <= 25)
                or any(not isinstance(s, str) or not _re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*(?:#[1-9][0-9]*)?", s) for s in plan)):
            return ""
        outputs = state.get("outputs", {})
        if not isinstance(outputs, dict):
            return ""
        steps = ", ".join(plan)
        return (f"Active {_plugin_name} map {map_id}: plan {steps} "
                f"({len(outputs)} outputs recorded). Run resume or amend before changing plan.")

    def _recent_has(needle, history, tail):
        if not history:
            return False
        for message in list(history)[-tail:]:
            if not isinstance(message, dict):
                continue
            for value in (message.get("api_content"), message.get("content")):
                parts = value if isinstance(value, list) else [value]
                for part in parts:
                    text = part.get("text") if isinstance(part, dict) else part
                    if isinstance(text, str) and needle in text:
                        return True
        return False

    def turn_reminder_hook(conversation_history=None, **_):
        anchor = active_anchor()
        if anchor:
            if _recent_has(anchor, conversation_history, 4):
                return None
            return {"context": f"{reminder}\\n{anchor}"}
        if not conversation_history or _recent_has(reminder, conversation_history, 6):
            return None
        return {"context": reminder}

    register_hook = getattr(ctx, "register_hook", None)
    if callable(register_hook):
        register_hook("pre_llm_call", turn_reminder_hook)
'''


def write_hermes_adapter(root: Path, plugin: dict, has_policy: bool, *, reminder: str = "") -> None:
    """Package existing skills, declared policy and optional in-process turn reminder without touching host state."""
    manifest = {
        "name": plugin["slug"],
        "version": plugin["version"],
        "description": plugin_description(plugin),
        "author": "Mukade contributors",
    }
    # JSON is a YAML subset; generation needs no YAML library or host dependencies.
    (root / "plugin.yaml").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
    registration = _REGISTER_SKILLS
    if reminder:
        (root / "reminder.md").write_text(reminder, encoding="utf-8", newline="")
    if has_policy:
        section_id = plugin["slug"] + ".always-on"
        if len(section_id) > 128:
            # Hermes bounds IDs; retain readable identity without merging long shared prefixes.
            suffix = "." + hashlib.sha256(plugin["slug"].encode("utf-8")).hexdigest() + ".always-on"
            section_id = plugin["slug"][:128 - len(suffix)] + suffix
        registration += f'''
    register_section = getattr(ctx, "register_system_prompt_section", None)
    if not callable(register_section):
        import warnings
        warnings.warn(
            {plugin["name"] + " always-on policy is not active: upgrade Hermes to a version with " + "register_system_prompt_section, then reload the plugin and start a new session. " + "The packaged skills remain available."!r},
            RuntimeWarning, stacklevel=2,
        )
    else:
        # The build already bounded the policy (one allowance per contributing source); never cut it here.
        policy = (root / "policy.md").read_text(encoding="utf-8")
        if len(policy) <= {_SECTION_LIMIT}:
            register_section({section_id!r}, policy, position="after_memory", max_chars={_SECTION_LIMIT})
        else:
''' + "\n".join(("        " + line if line else "") for line in _TURN_HOOK.splitlines()) + "\n"
    if reminder:
        registration += _REMINDER_HOOK % (plugin["slug"], plugin["name"], plugin["command"], RUNTIME_ARCHIVE)
    (root / "__init__.py").write_text(registration, encoding="utf-8", newline="\n")
