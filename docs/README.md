# Documentation

New here: the [project README](../README.md), then the [usage guide](usage/README.md).

## Getting started

| document | read it when |
|---|---|
| [Project README](../README.md) | you want the matrix, quick start, library, commands |
| [Local model registry](usage/model-registry.md) | sync models.dev, compare variants offline, import endpoint profiles and choose structured output |
| [Remote models and providers](usage/remote-models.md) | choose an adapter and model, check availability, understand tools, output limits, JSON and the sources behind each example |
| [Command-line usage](usage/README.md) | you run `mukade`: one page per task (finding, moving, what travels, work and handoff, ask, chat, remote members, configuration, troubleshooting), each with examples |
| [Using each harness](usage/harnesses/README.md) | you use one harness with mukade: its store, what mukade reads and writes, examples, what is not verified |
| [Reading a session of any size](reading-large-sessions.md) | you read a huge session: which call, the commands, measured memory |
| [Desktop app](desktop.md) | you want the window: browse, read, hop, export, import, resume, chat |
| [Open points](../next.md) | you want the status board: done, to verify, known limits |
| [Windows checklist](verification/windows-checklist.md) | you settle an open check: steps, pass criterion |
| [Harness regression plan](verification/harness-regression-plan.md) | you release Mukade, a harness publishes a new version, or a case fails: the playbook, with 266 cases for the seven harnesses, the basic ones first, and their last results |
| [Finding installations (formerly Vago)](vago/superpowers/specs/2026-12-08-harness-app-design.md) | you work on `crates/vago-core` or `crates/vago` (`vago.exe`: `list`, `describe`, `scan`, `versions`): the finder's design, its later phases (system operations, portable copies) and the [per-harness facts](vago/superpowers/specs/2026-12-08-vago-harness-facts.md); recorded runs are in [vago/verification](vago/verification) |
| [Live tests](live-tests.md) | you check mukade against real installs of the six harnesses, or a harness update: `node tests/live/run.mjs` |

## Harness pages

Install, store, compaction, tools, hooks; read before touching that harness's reader or writer. To use a
harness with mukade, read its page in the [usage guide](usage/harnesses/README.md) instead.

| harness | mukade support |
|---|---|
| [Claude Code](harnesses/claude-code.md) | reads and writes |
| [Codex CLI](harnesses/codex.md) | reads and writes |
| [OpenCode](harnesses/opencode.md) | reads and writes |
| [Pi](harnesses/pi.md) | reads and writes |
| [Hermes Agent](harnesses/hermes-agent.md) | reads `state.db`; writes through `hermes sessions import` (tools as text) |
| [DeepSeek Harness](harnesses/deepseek-harness.md) | reads and writes its zstd session logs |
| [Antigravity CLI](harnesses/antigravity.md) | reads and writes its conversation databases (tools as text) |
| [Antigravity IDE](harnesses/antigravity-ide.md) | reads its conversation databases (source-only) |
| [VS Code Copilot](harnesses/vscode-copilot.md) | reads `chatSessions` v3 `.jsonl` and legacy `.json` (source-only) |

## Technical reference

| document | read it when |
|---|---|
| [Session interchange specification](session-interchange-spec.md) | you change a reader, writer or the manifest: data model, conversion rules, contracts, requirement ids (L1…) |
| [MCP images](usage/mcp-vision.md) | opt into screenshots from tools, set a byte budget and check how each protocol carries them |
| [Architecture](architecture.md) | you change mukade's code: one adapter per harness (`Harness`, `Destination`, the registry), adding or changing a harness, the test that keeps it so |
| [Tool conversion tables](tool-conversion-tables.md) | you need how one harness's tool call becomes another's |
| [Harness catalog](reference/harness-catalog.md) | you need install and store locations per OS, store layouts, lineage (`catalog/harnesses.json`) |
| [Harness session persistence reference](reference/harness-session-persistence-reference.md) | you look beyond the six: secondary research (2026-10-27, restructured 2026-11-11) on 24 harnesses, with provenance and limitations. For the six, harness pages and specification come first (their `[V]` facts supersede it) |

## Decisions

| document | read it when |
|---|---|
| [ADR index](adr/README.md) | before touching what an active record governs; how a record is Accepted |
| [ADR-0001](adr/ADR-0001-installation-scan-in-library-and-cli.md) | you work on `scan`: a library capability the CLI exposes first (Accepted) |
| [ADR-0002](adr/ADR-0002-hermes-and-deepseek-harness-read-first.md) | you change how Hermes or DeepSeek Harness are read or written: read-first plan, amended 2026-11-12 (Accepted with changes) |
| [ADR-0006](adr/ADR-0006-antigravity-cli-source-first.md) | you change how Antigravity CLI is read or written (Accepted, amended 2026-11-29) |
| [ADR-0005](adr/ADR-0005-hosted-chats-read-locally.md) | you work on the chats the Codex app hosts on ChatGPT, the work view or the handoff: what is read, what is never done (Proposed, with its [design](superpowers/specs/2026-11-21-chatgpt-hosted-chats-design.md)) |

## Verification records

Records of single runs, not guarantees for later versions, in [verification/](verification/); scripts in `verification/live-hops/`, `native-compaction-live/`, `pi-live/`, `pi-reasoning-live/`.

**Hops and reasoning:**

- [MCP Vision](verification/2026-12-16-mcp-vision.md) covers the request bodies and real local vision models.
- [Ask and models live](verification/ask-and-models-live.md): `mukade ask` with every option, and `mukade models`, against the six pinned harnesses and the mock; the design is [ask and models](superpowers/specs/2026-12-08-ask-and-models-design.md) (2026-12-08).
- [The live runner, first runs](verification/2026-11-28-live-runner.md): all 36 pairs and four chat launches against pinned installs, no model (2026-11-28).
- [Live hops and provider reasoning](verification/live-hops-and-provider-reasoning.md): Claude Code, Codex, OpenCode (2026-10-28).
- [Codex encrypted reasoning live](verification/codex-encrypted-reasoning-live.md): Codex → Codex (2026-11-04), with negative control.
- [Pi session and reasoning](verification/pi-session-and-reasoning-verification.md): mock import, real signed reasoning.
- [Opaque reasoning preservation](verification/2026-11-02-opaque-reasoning.md): OpenCode keeps the Chat reasoning array (2026-11-02).

**Compaction, platforms, listing, code mode:**

- [agy writer question](verification/2026-11-29-agy-writer-question.md) and [agy hooks](verification/2026-11-29-agy-hooks.md): what agy needs to continue a database mukade writes, and its hook and plugin contract (2026-11-29).
- [agy chat live](verification/2026-11-29-agy-chat-live.md): an agy member joined a room, listened and answered the host (2026-11-29).
- [agy writer live](verification/2026-11-29-agy-writer-live.md): a Claude fixture hopped into the real store and continued by agy 1.5.20 (2026-11-29).
- [Hermes writer live](verification/2026-11-12-hermes-writer-live.md): a Claude fixture imported into the real store through `hermes sessions import`, read back (2026-11-12).
- [DeepSeek Harness writer live](verification/2026-11-12-dsh-writer-live.md): a fixture hopped into `~/.dsh`, resumed by `dsh` 0.2.2-rc.1 (2026-11-12).
- [Native compaction records](verification/native-compaction-live.md): §4.4's records accepted live by the four harnesses.
- [Source-model summary](verification/source-model-summary-live.md): summary runs and their isolation.
- [Local chat live](verification/2026-11-12-chat-live.md): service lifecycle and a real Claude Code client (2026-11-12).
- Design: [local MCP chat specification](superpowers/specs/2026-11-11-mcp-chat-design.md), [ADR-0003](adr/ADR-0003-local-mcp-chat.md) (Proposed).
- [Linux 2026-11-11](verification/linux-2026-11-11.md): Claude Code `live` (a bug fixed), process-tree kill, suite green.
- [Listing coverage](verification/listing-coverage-2026-11-08.md): sessions whose transcripts are gone (Codex `state_5.sqlite`, Claude Code `history.jsonl`, OpenCode's other databases), `live`, the cache.
- [Codex code mode](verification/2026-11-11-codex-code-mode.md): the L10 census: 725 of 981 `exec` scripts read as calls.
- [Hosted chats live](verification/2026-11-21-hosted-chats-live.md): the released v0.2.0 command line on Windows against a real ChatGPT-hosted chat: `list`, `work`, `handoff` (2026-11-21). The desktop app and the start of a harness are not checked yet.

## Archive

Historical intent; for behavior use the reference and records.

- [Source-model summary design](archive/design/source-model-summary.md) and [plan](archive/plans/source-model-summary-implementation.md).
- Designed, not built (2026-11-16): [an overdue worker and a write turn for chat](superpowers/specs/2026-11-16-chat-overdue-write-turn-design.md); [the desktop chat view redrawn, with controls and search](superpowers/specs/2026-11-16-desktop-chat-redesign-design.md), with a [prototype to open in a browser](mockups/desktop-chat.html).
- [Design drafts](superpowers/specs/): the former TUI (2026-10-30), Hermes and DeepSeek (2026-10-31, then [2026-11-12](superpowers/specs/2026-11-12-hermes-deepseek-design.md)), directory filter (2026-11-02), Codex code mode (2026-11-11), subagents (2026-11-12); [implementation plans](superpowers/plans/) for the later ones.
- [Chat view prototype](mockups/desktop-chat.html); [branding assets](assets/branding/) (logo, its generation prompt).
