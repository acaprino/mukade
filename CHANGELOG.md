# Changelog

One section per release, newest first: `## <version>` and what changed for whoever uses the app. The section of the
version the files hold is the release's notes on GitHub; the pull request into main is refused without it.

## 0.1.7

- Mukade is now three small command lines beside one window. `mukade.exe` keeps the sessions (list, dump, hop, handoff, `serve`) and asking a harness (`ask`, `models`); it is built without the chat and the remote endpoints, at less than half its former size. `mukade-chat.exe` is the chat and the remote endpoints (`mukade-chat status` is `mukade chat status`; `mukade-chat endpoints …`). Nothing you run changes: `mukade chat …`, `mukade endpoints …`, `mukade ask remote …` and `mukade models remote …` are handed to `mukade-chat.exe` beside `mukade.exe`, so keep the programs of the release in one folder. A host that speaks to `mukade serve` asks `mukade-chat --serve` for the `chat_…` operations.
- Codex in a chat room: run `mukade chat trust codex` once after this update. The chat's hooks are now run by `mukade-chat.exe`, and Codex trusts a hook by its content, so the trust given to the former ones does not cover them; `mukade chat launch` says so each time until it is given.
- The Harnesses page lists every copy of each harness on this computer, system and portable, as Vago's window did: its version, its size, whether it is the active one. A copy opens its details beside the cards (its home and what it holds, its login, who shares it, what stays outside it). **Check for updates** asks each harness's release feed for its latest version, and **Scan folder** also registers the portable copies it finds.
- Vago is now part of Mukade: one repository, one release, one window. The release carries `vago.exe` beside `mukade.exe`, with the same commands as before (`vago list`, `describe`, `scan`, `versions`) and the same JSON schemas; its version is now Mukade's. Portable copies keep their `vago-portable.json` marker, and the list of scanned copies stays in `%LOCALAPPDATA%\Vago\portables.json` (or `VAGO_PORTABLES_FILE`).
- `mukade ask --no-tools` takes after `--` only the harness options known to give the model no tool, and refuses any other (exit 2, `kind: invalid`), a positional argument too; the message names the argument and what the harness takes. Until now it refused a list of known dangerous ones, and a review found ways around it on every harness. `mukade harnesses --json` lists what each harness takes in a new `args` key of `no_tools`.
- Codex CLI with `--no-tools` sends approvals to no one: with automatic review turned on in the user's config, `apply_patch` could write files outside the read-only sandbox. Every feature `codex features list` shows on that is not known to be tool-free is disabled too, so a tool feature turned on in the user's or the project's config stays off.
- DeepSeek Harness with `--no-tools` disables every plugin of its profile except those known to offer no tool: plan mode, sub-agents and the code executor's `run_code` were left on before. A group goes with the plugins it holds; a row with no id is refused.
- Codex CLI with `--no-tools --session` refuses a thread that does not say whether it was started without sub-agent tools.
- What `--no-tools` reads before the run stops when mukade is asked to stop, and works with a relative `--<harness>-exe` and `--cwd`. Every read and the run share one deadline, `--timeout`: before, each read had a `--timeout` of its own, and a run could last several times longer. A read that would start after a stop or past the deadline is not started (exit 4, `kind: interrupted` or `timeout`, the deadline named).
- Claude Code with `--no-tools` passes a settings file of mukade's (`--settings`) whose `env` sets `CLAUDE_CODE_EXTRA_BODY` to `{}` and `CLAUDE_CODE_DISABLE_ADVISOR_TOOL` to `1`, and sets both in the run's environment: a request body with tools, from the environment or from the user's or a project's settings, and the advisor, reached the model before. Managed settings outrank mukade's: the run is refused (exit 2) when the managed settings files, their drop-ins, the registry's policy or the cached server-managed settings give a tool back, start a policy helper or cannot be read, and on macOS whenever a configuration profile sets Claude Code's policy. `--json-schema` (it adds a StructuredOutput tool) is no longer taken after `--`.
- A session whose last line a hard kill cut inside a character (an accent, an emoji) can be read again: the cut line is kept as unfinished, as a line cut after plain text already was. Before, the whole session failed with "stream did not contain valid UTF-8".
- On Windows, Mukade no longer takes Claude Desktop's `Claude.exe` in `WindowsApps` for Claude Code when it comes first on `PATH`: the Harnesses page, `ask`, `models`, summaries and resume commands run the next `claude` on `PATH`, as the list of copies already did.
- Check for updates finds Hermes Agent's latest release: it read one page of tags in no useful order, found no release among Hermes's rc, canary and date tags, and then said every harness was up to date. It now reads every `v` tag and takes the newest, and a feed with no release says so as an error.
- A portable copy whose folder was deleted or moved can be forgotten: **Forget copy** in its details on the Harnesses page, or `vago forget <folder>` (schema `vago.forget/1`). Before, it stayed listed as Missing until `portables.json` was edited by hand. Scanning its folder lists it again.
- Hermes Agent with `--no-tools` refuses (exit 2) a prompt holding `@file:`, `@folder:`, `@git:`, `@url:`, `@diff` or `@staged`: Hermes expands them before the turn whatever the toolsets, reading files, running git or fetching a page.
- The window gives the focus back when a dialog closes (Hop, Settings, Exported…): to what opened it, else the current session. It went to nothing before, so the next key did nothing. The Hop dialog keeps the focus on Cancel while it loads.
- Where the details are not docked beside the list (a window under 1000 px), the Sessions list has a **Details** button: Hop, Export and Resume were reachable only with D or the palette.
- On a narrow window the Chat room's filters fold into one **Filter** row (Ctrl+F unfolds it), and the room's messages get the room: they were 0 px tall at 390 px.
- Claude Code with `--no-tools` no longer reads a file or a folder named with `@` in the prompt: `@~/.ssh/id_rsa` or `@../other-project/` reached the model, read before the request although the model had no tool. mukade's settings now deny `Read`, `Bash`, `Glob` and `Grep`, and the `@path` stays text.
- Pi with `--no-tools` also passes `--no-extensions` (a user's extension could add tools to each request) and `--agent-dir` with the folder whose `models.json` mukade checked; Pi 1.6 does not know `--agent-dir` and stops. The run is refused (exit 2) when a model's `samplingParams` in `models.json` hold anything but sampling parameters, when that file cannot be read, and when the session to continue was made with tools (Pi declares them to the model again). Pi's options after `--` take their value only as the next argument: `--model=x` is refused, as Pi handed it to its extensions.
- Hermes Agent with `--no-tools` reads its plugins and configuration first, with Hermes's own commands, and refuses the run (exit 2) when a plugin that is not Hermes's own is installed or a folder is in its plugins folder, when a custom provider or an auxiliary task has an `extra_body`, when the turn would run in Codex's app-server, when `HERMES_TUI_GATEWAY_URL` is set, when `gateway.lock` is a link to another home's, and when a gateway already serves the home (stop it with `hermes gateway stop`). A `--no-tools` run starts its own gateway and mukade stops it after the run. `--image`, `--run-budget` and `-v`/`--verbose`, which Hermes's gateway refuses, are no longer taken after `--`.
- OpenCode with `--no-tools` reads its whole configuration first (`opencode debug config --standalone`) and refuses the run (exit 2) when a plugin would load, when a provider the run may use, or one of its models or variants, has a request body (`options.body`, `options.extraBody`) or a setting mukade does not know to be harmless (OpenRouter's web plugin, Alibaba's search), when a configuration file defines `mukade-no-tools`, and when `OPENCODE_MODELS_PATH` or `OPENCODE_MODELS_URL` is set. A `mukade-no-tools` under `agents` in the caller's `OPENCODE_CONFIG_CONTENT` is taken away.
- DeepSeek Harness with `--no-tools` reads the profile again with its patch and refuses the run (exit 2) if dsh would still mount a plugin it does not keep, or run a `!!js` expression the profile as dsh ships it does not hold. A row marked as a group, a row whose id is not a plain string (a number, `null`, an escaped string), and a patch path, `DSH_HOME`, home or run folder with a line break are refused too. `dsh-hmr`, which reloads the profile when a patch changes, is disabled with the tools.
- A setup file `--no-tools` reads (Claude Code's managed settings, Pi's `models.json`) that is not a regular file (a FIFO held mukade past `--timeout` and Ctrl+C), is over 16 MiB or is not UTF-8 refuses the run at once, as does a Pi session to continue that is not a regular file.
- `mukade harnesses --json`: each option of `no_tools.args` that takes a value has an `equals` key, `false` where the harness reads the value only as the next argument (Pi).
- Known limits of `--no-tools`, written in the docs (ask and models, "What `--no-tools` trusts"): code the user installed in the harness's home (a DeepSeek Harness profile's bundles and `node_modules`, Hermes's `.env`, hooks and bundled-plugins folder, OpenCode's provider packages) can still add a tool, and mukade does not check for it.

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
