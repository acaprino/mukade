"""Emit a VS Code Copilot adapter (`skills/`, `instructions/<slug>.instructions.md`, and `mcp.json`).

VS Code Copilot reads:
- Agent Skills (`SKILL.md` folders) from `~/.copilot/skills/` (user) or `.github/skills/` (workspace);
- Always-on custom instructions (`*.instructions.md` with `applyTo: "**"` frontmatter) from
  `%APPDATA%/Code/User/prompts/` (Windows), `~/Library/Application Support/Code/User/prompts/` (macOS),
  `~/.config/Code/User/prompts/` (Linux), or `.github/instructions/` (workspace);
- User MCP servers from `<VS Code User>/mcp.json` under the top-level `"servers"` key (verified on Windows 11).
"""
from __future__ import annotations

import json
from pathlib import Path


def _write_json(path: Path, value: object) -> None:
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")


def write_vscode_copilot_adapter(root: Path, plugin: dict, policy: str, mcp: dict | None) -> None:
    """Write VS Code Copilot's always-on instruction file and `mcp.json` beside `skills/`."""
    if policy:
        instructions_dir = root / "instructions"
        instructions_dir.mkdir(exist_ok=True)
        frontmatter = '---\napplyTo: "**"\n---\n\n'
        (instructions_dir / f"{plugin['slug']}.instructions.md").write_text(
            frontmatter + policy, encoding="utf-8", newline="\n"
        )
    if mcp:
        _write_json(root / "mcp.json", mcp)
