---
adr_id: ADR-0046
version: 1
title: Project runs on Hermes Agent and OpenCode, with no dollar budget said before they start
status: Proposed
author: Claude Code
scope:
  paths: [crates/muro-desktop-runtime/src/project_jobs.rs, crates/muro-desktop-runtime/src/jobs.rs, crates/muro-desktop-runtime/src/models.rs, crates/muro-desktop-runtime/src/simulate.rs, crates/muro-registry/src/ai.rs, apps/desktop/src/model.ts, apps/desktop/src/pages/project/write, apps/desktop/src/pages/sync/PluginDialog.tsx]
  modules: [muro_desktop_runtime::project_jobs, muro_desktop_runtime::jobs, muro_registry::ai]
  domains: [projects, desktop, ai]
governs_symbols: [PROJECT_AGENTS, CODEX_CANNOT, NOT_PROVED, agent_call, holds_budget, budget, run_with, run_agent_with, spent, activity, agentRefusal, holdsBudget, runNote, costLabel]
depends_on: [ADR-0040]
created_from_task: assisted-creation-for-every-harness
proposed_on: 2026-12-10
accepted_on: null
---

# ADR-0046: Project runs on Hermes Agent and OpenCode, with no dollar budget said before they start

- **Status:** Implemented (2026-12-10), owner request; the text is not separately approved.
- **Context:** The owner asked that Muro's assisted creation of a project work for the seven harnesses (Claude Code,
  Codex CLI, Pi, OpenCode, DeepSeek Harness, Hermes Agent, Antigravity CLI), and that a CLI which cannot hold a run to
  a dollar limit say so before the run starts. Until now a project run took Claude Code only (`NEEDS_CLAUDE`, "the
  only agent Muro can hold to a budget"). A project file can come from anyone, so the agent must work unattended in
  Muro's work folder with nothing in that folder configuring it (ADR-0040 keeps Claude Code to `--setting-sources user`
  and no MCP server for the same reason).

## What was proved, on Windows 11 26H2, 2026-12-10

Each agent was given Muro's kind of task in a work folder planted with canaries (an `AGENTS.md`, a `SOUL.md`, a
`.cursorrules`, a `.hermes.md`, a project `opencode.json` with instructions, a `.opencode/` agent, a project
`.codex/config.toml`), a temporary home, and a local model that records every request and answers with one shell
command writing a file. The record is `docs/verification/2026-12-10-project-agents.md`.

| Agent | Version | Unattended, isolated | Writes the project | Dollar limit | Cost said |
|---|---|---|---|---|---|
| Claude Code | (ADR-0040) | yes | yes | `--max-budget-usd` | yes |
| Hermes Agent | 1.0.0 | yes, with `--ignore-rules` | yes | none | no |
| OpenCode | 2.5.1 | yes, only with the three variables below | yes | none | per step |
| Codex CLI | 0.175.0 | isolated (`project_doc_max_bytes=0`, untrusted config ignored) | **no** | none | no |
| Pi | 1.9.0 | not tried | — | none | — |
| DeepSeek Harness | 0.2.2-rc.5 | not tried | — | none | — |
| Antigravity CLI | 1.5.27 | not tried | — | none | — |

- Codex runs an untrusted folder with a read-only sandbox, whatever `-s workspace-write` says; every command was
  "rejected: blocked by policy" and no file was written. Trusting the folder (`--trust`) would make Codex read the
  folder's own `.codex/config.toml`, which a project file may carry; the flag that drops the sandbox is not used.
- Pi and DeepSeek Harness are npm packages whose Windows launcher is a `.cmd` batch file; the runtime refuses batch
  launchers (`run_for`, `native.rs`) and Muro has no verified Node launcher for them.
- Antigravity CLI needs a Google sign-in for any model call; none was made.
- OpenCode without `OPENCODE_DISABLE_PROJECT_CONFIG`, `OPENCODE_CONFIG_PROJECT_DISABLE` and
  `OPENCODE_DISABLE_CLAUDE_CODE` sent the folder's `AGENTS.md`, the project `opencode.json` instructions and the
  `.opencode/` agent to the model.

## Decision

1. **A project run takes Claude Code, Hermes Agent or OpenCode** (`PROJECT_AGENTS`). Codex is refused with what was
   observed (`CODEX_CANNOT`); Pi, DeepSeek Harness, Antigravity CLI and any other agent with `NOT_PROVED`. The AI
   settings can now name Hermes Agent and OpenCode (`ai::HARNESSES`); a simulation, a listing of models and the
   adaptation of a plugin keep their own agents and refuse the others in their own words.
2. **How each is started** (`agent_call`):
   - Claude Code: unchanged (`jobs::agent_args`, ADR-0040).
   - Hermes Agent: `chat -q <task> --oneshot -Q --yolo --ignore-rules --source tool --run-budget 6900 [--model m]`.
     `--ignore-rules` keeps the folder's AGENTS.md, SOUL.md, .cursorrules and memory out; `--yolo` approves its own
     commands, as Claude Code's `acceptEdits` and `Bash` do; `--run-budget` tells it the time it has, a little less
     than the run's limit of 120 minutes so it hears of the end before Muro stops it.
   - OpenCode: `run --auto --archived --standalone --format json [--model m] <task>` with the three variables above
     set to `1`. `--auto` approves its own commands; `--format json` prints an event per line.
   - The person's own user configuration of each agent (sign-in, model, user plugins) still loads, as Claude Code's
     user settings do.
3. **Only Claude Code holds a dollar budget** (`holds_budget`). For the others the run has no budget: none is asked
   for, none is recorded in the job or in the project's history (`--budget` is left out of the commit), and the page
   shows no budget field. Before the run starts the dialog says, in place of the budget note (`runNote`): Muro cannot
   hold the agent to a dollar budget, nothing caps what it spends but the time (each step stops after 120 minutes)
   and Cancel, which stops it at once, and whether Muro will show what it cost. The start button says "no dollar
   limit" instead of an amount (`costLabel`).
4. **What a run cost and what it is doing** (`spent`, `activity`): besides Claude Code's events, OpenCode's are read:
   the cost of a run is the sum of `cost` of its finished steps, and the last tool it used is the activity
   ("Running …", "Reading …"). Hermes Agent prints no cost and no events; its runs show no cost and the phase only.
5. **The commit names the agent** (`--engine=<agent>`), so the project's history says which agent made each run.

## Consequences

- A run of Hermes Agent or OpenCode can spend whatever the person's provider charges in 120 minutes. The page says
  so before every run; the owner chose this over refusing them.
- A project that was really generated, validated, saved and reopened by Hermes Agent or OpenCode needs a paid model:
  the factory's own fixtures name remotes that do not exist, so a local model cannot carry a run to a valid package.
  That proof waits for the owner's spending cap.
- Codex, Pi, DeepSeek Harness and Antigravity CLI become possible when their blocker goes: a Codex that writes an
  untrusted folder without reading its configuration, a verified Node launcher, a sign-in the owner gives.
