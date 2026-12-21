"""Emit a native Antigravity CLI (`agy`) plugin; the host owns prompt assembly and permissions.

Every part was run live on agy 1.5.19 (docs/verification/2026-11-28-antigravity-cli-live-probe.md): a root
`plugin.json` whose unknown fields the loader drops, `skills/`, `rules/AGENTS.md`, and `hooks.json` and
`mcp_config.json` at the root (the loader reads neither from `hooks/`).
"""
from __future__ import annotations

import json
from pathlib import Path

from .core import plugin_description

# agy cuts a rule file past 24,000 bytes (`agy plugin validate`: "the content is cut ... to fit the 24000-byte
# limit"). A longer policy keeps its words and changes channel: a `SessionStart` hook, whose system message
# reached the model whole at 29 KB and stayed on the next turn.
RULES_LIMIT = 24000
POLICY_TIMEOUT = 30   # agy's own default, written so the hook does not depend on it

_POLICY_HOOK = '''"""Generated: print this plugin's policy for agy's SessionStart hook. Reads only ../policy.md."""
import json
import sys
from pathlib import Path

text = (Path(__file__).resolve().parent.parent / "policy.md").read_text(encoding="utf-8")
sys.stdout.buffer.write(json.dumps({"injectSteps": [{"systemMessage": {"systemMessage": text}}]},
                                   ensure_ascii=False).encode("utf-8"))
'''


def _write_json(path: Path, value: object) -> None:
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")


def write_antigravity_adapter(root: Path, plugin: dict, policy: str, mcp: dict | None,
                              hooks: dict | None) -> None:
    """The manifest, the policy in the channel that keeps it whole, the declared hooks and the declared servers.

    `policy` is the text the shared loop wrote to `policy.md`; `hooks` maps an Antigravity event to its handlers
    (`delivery.antigravity_hooks`); `mcp` is the `mcp_config.json` document (`delivery.antigravity_mcp`).
    """
    _write_json(root / "plugin.json", {
        "name": plugin["slug"], "displayName": plugin["name"], "version": plugin["version"],
        "description": plugin_description(plugin),
        "author": {"name": "Mukade contributors"},
    })
    events: dict[str, list] = {}
    if policy and len(policy.encode("utf-8")) <= RULES_LIMIT:
        (root / "rules").mkdir(exist_ok=True)
        (root / "rules" / "AGENTS.md").write_text(policy, encoding="utf-8", newline="")
    elif policy:
        (root / "hooks").mkdir(exist_ok=True)
        (root / "hooks" / "policy.py").write_text(_POLICY_HOOK, encoding="utf-8", newline="\n")
        # Hooks run in the plugin folder (live run), so a relative script path needs no root variable.
        events["SessionStart"] = [{"type": "command", "command": "python hooks/policy.py",
                                   "timeout": POLICY_TIMEOUT}]
    for event, handlers in (hooks or {}).items():
        events.setdefault(event, []).extend(handlers)
    if events:
        _write_json(root / "hooks.json", {plugin["slug"]: events})
    if mcp:
        _write_json(root / "mcp_config.json", mcp)
