# Changelog

One section per release, newest first: `## <version>` and what changed for whoever uses the app. The section of the
version the files hold is the release's notes on GitHub; the pull request into main is refused without it.

## 0.1.7

- `mukade ask --no-tools` takes after `--` only the harness options known to give the model no tool, and refuses any other (exit 2, `kind: invalid`), a positional argument too; the message names the argument and what the harness takes. Until now it refused a list of known dangerous ones, and a review found ways around it on every harness. `mukade harnesses --json` lists what each harness takes in a new `args` key of `no_tools`.
- Codex CLI with `--no-tools` sends approvals to no one: with automatic review turned on in the user's config, `apply_patch` could write files outside the read-only sandbox. Every feature `codex features list` shows on that is not known to be tool-free is disabled too, so a tool feature turned on in the user's or the project's config stays off.
- DeepSeek Harness with `--no-tools` disables every plugin of its profile except those known to offer no tool: plan mode, sub-agents and the code executor's `run_code` were left on before. A group goes with the plugins it holds; a row with no id is refused.
- Codex CLI with `--no-tools --session` refuses a thread that does not say whether it was started without sub-agent tools.
- What `--no-tools` reads before the run stops when mukade is asked to stop, counts toward `--timeout`, and works with a relative `--<harness>-exe` and `--cwd`.

## 0.1.6

- `mukade ask --no-tools` now covers every harness. Hermes Agent runs with no toolset (`--toolsets=`), DeepSeek Harness with every tool and MCP plugin of its profile disabled, Pi with `--no-mcp` too. Codex CLI runs with every tool feature and MCP server disabled and a read-only sandbox, marked partial: the tools its model catalog gives (`apply_patch`, code mode's `exec`) remain. Antigravity CLI is refused (exit 2) with the reason.
- A harness argument after `--` that would give a tool back under `--no-tools` (`--tools`, `--agent`, `--toolsets`, `--profile`…) is refused (exit 2) instead of passed on.
- `mukade harnesses --json` says for each harness whether `--no-tools` runs it, in a new `no_tools` key (`supported`, `partial`, and `how` with `remaining`, or `reason`).

## 0.1.5

- Hermes Agent joins chat rooms: run `mukade chat trust hermes` once to install and enable mukade's plugin with Hermes's own commands, then `mukade chat launch hermes --room <name>`. It receives the room's messages with each turn, answers with the room's tools, and with `--listen` wakes when a message is addressed to it.
- DeepSeek Harness joins chat rooms with `mukade chat launch deepseek_harness`.
- Ctrl+C ends a launched instance that is waiting for the room, with nothing left running.
- The desktop app's agent chat and session handoff are clearer.
- Tested on Windows 11: the seven harnesses' whole lifecycle, the desktop app in its window, and Antigravity CLI in session hops with every other harness.

## 0.1.4

- `mukade harnesses --json` writes its inventory as compact JSON on one line. Muro and other JSON clients continue to read the `mukade.harnesses/1` schema.

## 0.1.3

- Listed each supported harness in the README with its logo, CLI ID, and session read/write support.

## 0.1.2

- Rewrote the README around the first session handoff and added light and dark screenshots of a fictional session.
- Updated the desktop toolkit dependency to Sigrid 0.0.30.

## 0.1.1

- Strict structured output for `mukade ask remote`: `--schema <file|{json}>` (with optional `--schema-name <name>`,
  default `response`) constrains the answer to a JSON Schema across `openai-chat`, `openai-responses` and `anthropic`,
  and checks that the returned text is valid JSON matching the schema's root `type` and `required` fields (exit 4 on
  mismatch or truncation).
- MCP tool-calling loop for `mukade ask remote`: repeatable `--mcp <url|file.json|{json}>` connects to Streamable HTTP
  and local stdio MCP servers (supporting both `mcpServers` maps and single server entries), exposes their tools to the
  remote model across multi-turn rounds up to `--max-tool-rounds <n>` (default 20, max 200), preserves provider
  reasoning/thinking blocks across rounds under `--effort`, and reports `tool_rounds` and `tool_calls` in `--json`
  output.
- Remote MCP security and lifecycle safeguards: credentials stay in environment variables (`bearer_env`, `headers_env`),
  non-loopback plain HTTP with credentials or `headers_env` is refused, spawned stdio servers do not inherit sensitive
  LLM/HTTP auth environment variables, configured secrets are redacted from tool outputs and withheld if echoed, tool
  results are bounded to 256 KiB, and Ctrl+C/`SIGTERM` cancels in-flight MCP calls and terminates stdio child process
  trees cleanly.

## 0.1.0

- `mukade ask <harness> <prompt>` sends one prompt to a harness's own program, headless, and prints its answer, as
  text or as JSON with the session it was kept in, the model the harness reports, the tokens and cost it counted.
  Choose the model, provider, effort and session, keep nothing in the harness's store with `--ephemeral`, offer no
  tools with `--no-tools`, pass any other setting after `--`. Claude Code, Codex CLI, OpenCode, Pi, Hermes Agent,
  DeepSeek Harness and Antigravity CLI can be asked; an option a harness cannot honour is refused, never dropped.
  `ask` reports the tokens of the run alone (including continued Codex or Hermes sessions) with cache reads and writes
  apart from input, cleans up child processes on Ctrl+C/`SIGTERM` (`kind: interrupted`), continues sessions from any
  folder (Pi too), refuses missing OpenCode session ids, and leaves no MCP tools to Claude Code or OpenCode under
  `--no-tools`.
- Remote OpenAI-compatible and Anthropic endpoints for `ask` and `models`: `mukade ask remote` and
  `mukade models remote` work against saved endpoint profiles (`mukade endpoints add|remove`) or ad-hoc
  `--base-url`/`--model`/`--protocol` arguments.
- `mukade models [<harness>]` lists the models a harness can be asked to use (Codex, OpenCode and Pi from their own
  commands, Claude Code's documented aliases from mukade's catalog, or every installed harness when omitted), and
  `mukade harnesses --json` reports `ask` and `models` capabilities per harness.
- Remote models as chat room members: `mukade chat remote <endpoint> --room <name>` joins an OpenAI-compatible or
  Anthropic model as a room member without tools, using profiles managed via `mukade endpoints` /
  `mukade chat endpoints`.
- `mukade serve` exposes the desktop window's operations as a JSON-lines service (`mukade.serve/1`); the desktop app
  (`mukade-ui`) now runs as a client of `mukade serve` with startup recovery.
- Harness catalog, executable discovery and portable detection are now powered by `vago-core` (`v0.1.0`), with
  hardened portable marker detection, scan persistence and deduplication; built-in sandbox management has been removed
  in favour of Vago.
- CLI reliability and safeguards: every command refuses unused options with exit 1, refusals exit 2 and failed starts
  exit 4, closed stdout ends quietly with exit 0, `--manifest` is written before receipts, store/reserved-id and
  session integrity checks are tightened, and the usage guide is split under `docs/usage/`.

## 0.0.1

- The numbering starts again from 0.0.1: the earlier releases (1.x) were withdrawn and their downloads are gone.
