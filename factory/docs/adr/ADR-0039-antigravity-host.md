---
adr_id: ADR-0039
version: 1
title: Antigravity CLI (agy) as a sixth host
status: Proposed
author: Claude Code
scope:
  paths: [crates/muro-registry/src/native.rs, crates/muro-registry/src/service.rs, crates/muro-registry/src/sources.rs, muro/antigravity_adapter.py, muro/adapters.py, muro/delivery.py, muro/installer.py, muro/cli.py, muro/mcp.py, tests/test_antigravity_adapter.py, tests/test_native_install.py, tests/test_agentic.py, README.md, AGENTS.md, docs/cli.md]
  modules: [muro.antigravity_adapter, muro.adapters, muro.delivery, muro.installer]
  domains: [adapters, delivery, install]
governs_symbols: [write_antigravity_adapter, RULES_LIMIT, antigravity_hooks, antigravity_mcp, ANTIGRAVITY_EVENTS, ANTIGRAVITY_MATCHED]
depends_on: [ADR-0016, ADR-0030, ADR-0037]
created_from_task: antigravity-cli-support
proposed_on: 2026-11-28
accepted_on: null
---

# ADR-0039: Antigravity CLI (`agy`) as a sixth host

- **Status:** Implemented (2026-11-28), owner request "Antigravity CLI (agy) support", design approved the same day;
  Sync added on 2026-11-29 (amendment below).
- **Context:** Antigravity CLI loads plugins: a folder with a root `plugin.json`, `skills/`, `rules/`, a root
  `hooks.json` and a root `mcp_config.json`. Before any code, a hand-written probe plugin was run live on agy
  1.5.19 (docs/verification/2026-11-28-antigravity-cli-live-probe.md): every part reached the model, a rule
  file was cut past 24,000 bytes, a `SessionStart` system message of 29 KB arrived whole and stayed on the next
  turn, `${PLUGIN_ROOT}` was expanded in a server's `args`, and `USERPROFILE` moved the whole home.

## Decision

Every build writes `adapters/antigravity/` (`muro/antigravity_adapter.py`):

- `plugin.json` with `name`, `displayName`, `version`, `description`, `author` only: agy drops unknown fields.
- The skills, as on every host.
- The policy (`policy.md`: the Muro system section, then the declared session text) in `rules/AGENTS.md` when it
  is at most 24,000 bytes of UTF-8; a longer one is never cut and goes whole through a `SessionStart` hook,
  `python hooks/policy.py`, which prints `policy.md` as `injectSteps[].systemMessage`.
- `hooks.json` at the root: that policy hook first, then the `delivery.json` wirings whose host is
  `antigravity`, through the same trampoline as Claude Code and Codex. A wiring's event must be one of
  Antigravity's six (`SessionStart`, `PreToolUse`, `PostToolUse`, `PreInvocation`, `PostInvocation`, `Stop`);
  only the two tool events take a matcher, and validation refuses one elsewhere.
- `mcp_config.json` at the root with the declared servers, their packaged files as `${PLUGIN_ROOT}/skills/<command>/...`.
- `INSTALL.md` ends with `agy plugin install <path of this folder>`; `muro install --harness antigravity --home H`
  runs it with `USERPROFILE` and `HOME` set to `H`.

The package server (ADR-0033) is not registered here: Antigravity registers the absorbed servers as they are,
as every host but Claude Code does.

## Not run

- The desktop app: Sync does not install on Antigravity, and the app's harness lists do not name it. A later
  change, with Sync's own install, list and removal through `agy`. (Done on 2026-11-29: amendment below.)
- The TUI, `/plugin` and `/hooks`; the permission prompt of a plugin's MCP tool outside `agy -p`.
- The hook events other than `SessionStart`, `PreInvocation` and `Stop` (the trampoline ran under `cmd /c` on
  `Stop`); the coordinator's two-step workflow on `agy`.
- Antigravity's 20,000-token budget for always-on rules, past which its guide says a rule reaches the model as a
  path: a policy in `rules/AGENTS.md` beside large rules of the user's or of other plugins. `INSTALL.md` says so.
- Whether a subagent's conversation or a compacted one keeps the `SessionStart` message (one `agy -c` turn kept it).
- `--home` on Linux and macOS, where agy is expected to read `HOME`.
- Linux and macOS; the Antigravity 2.0 app and the IDE.

## Amendment 2026-11-29: Sync installs on Antigravity

The desktop app's Sync lists, installs, updates and removes on Antigravity through `agy plugin list --json`,
`install` and `uninstall` (docs/verification/2026-11-29-antigravity-sync-live.md).

- The harness's configuration folder is `.gemini\config` of a user folder, where `agy` keeps its plugins; Muro points
  `agy` at the user folder above with `USERPROFILE` and `HOME`. Any other folder is refused. The user folder itself
  cannot be the target: target folders may not overlap, and it holds the other harnesses' folders.
- `agy` replaces a plugin of the same name without a word, so every plan protects a copy that is not the plugin's own
  (on other harnesses only a scoped plan does). Names are compared without case: `agy` makes the name a folder, and
  installing `demo` replaced a hand-installed `Demo` (probed on agy 1.5.20).
- A plugin renamed by its source is installed under the new name, then the old one is uninstalled.
- A plugin turned off stays off after an update, and the check after an install accepts it. A renamed plugin is a new
  one to `agy` and comes back on.
- A name that is no plain folder name (`.`, `..`) is refused on install and on removal: `agy` makes it a folder under
  `config/plugins`.
- A loose source's root `plugin.json` is Antigravity's only with a `version` and `skills/`, `rules/`, `hooks.json` or
  `mcp_config.json` beside it.
- One list of harness kinds, `muro_registry::HARNESSES`.
- Add harness finds `agy` through Mukade `98e9faa`, whose catalog states the configuration folder.
