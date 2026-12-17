# Next: open points

**Status on 2026-11-28.** What is done, then what is open, by what it needs (Windows, model calls,
code, a key, macOS), then the known limits. Unverified facts are marked **[U]** here and in the docs.

**The step-by-step for every open check:** [docs/verification/windows-checklist.md](docs/verification/windows-checklist.md).
Its step numbers are in brackets below.

---

## Open from the harness finder (Vago, in Mukade since 2026-12-15)

The [design](docs/vago/superpowers/specs/2026-12-08-harness-app-design.md#phases) has phases 1 to 3 built (`vago list`,
`describe`, `scan`, `forget`, `versions`) and part of phase 6 (the Harnesses page reads and inspects the copies and
checks for updates). Still to do here, each behind the gate the design names:

- Phase 4: the system operations for Claude Code and Codex (install, update, repair, clean, reset, uninstall, run,
  the journal).
- Phase 5: portable copies of Claude Code, then Codex (the launcher, the marker, Vago's Node); Codex only if its gate
  passes.
- Phase 6, the rest: the window's actions, each with its plan, confirmation and refusal.
- Phase 7: OpenCode, Pi and DeepSeek Harness, system and portable; then Hermes and Antigravity CLI. A step that rests
  on a **[U]** fact stays refused until a recorded run under `docs/vago/verification/` verifies it.
- Phase 8: Muro bundles the `vago.exe` of Mukade's release; Mukade drops its install dialog and sandboxes, adopted as
  portable copies.

## Open from `mukade ask` and `mukade models` (2026-12-08)

- Antigravity CLI: `agy --output-format json -p <prompt>` without `--conversation`, and a model switch, not seen
  live **[U]**; ask and models were not run with agy ([record](docs/verification/ask-and-models-live.md)).
- Windows: the prompt on stdin through Pi's and OpenCode's `.cmd` launchers, and the stopped process tree at the
  deadline, not run there **[U]**.
- The live runner (`tests/live/run.mjs`) does not run the ask matrix: it was run by hand against the mock
  ([record](docs/verification/ask-and-models-live.md)).
- Hermes and DeepSeek Harness have no command that prints their models: `mukade models` refuses them.
- An ephemeral OpenCode run that fails before it names its session deletes nothing: it names the session made in
  its folder since it started, or `session list` when there are several (another run may have made one).
- Windows: no job object holds the harness's processes and no console handler is set, so ending mukade other than
  by Ctrl+C or `--timeout` can leave the harness running; a caller stops the tree itself (`taskkill /T`) **[U]**.
  A job object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) and `SetConsoleCtrlHandler` would close it; they need a
  Windows run to prove.
- On Linux `PR_SET_PDEATHSIG` stops the harness when mukade is killed outright, not what the harness started
  itself; macOS has no equivalent.
- `--no-tools` with an MCP server configured for OpenCode: the deny holds against a permissive agent, but the lab's
  MCP probe never connected, so an MCP tool offered then denied was not seen **[U]**.
- DeepSeek Harness refuses a session recorded in another folder; mukade passes its refusal on rather than
  running it in the session's folder.

## Open from Antigravity CLI (2026-11-29)

- Map agy's argument names (`CommandLine`, `AbsolutePath`) so its tool calls hop as calls.
- `run_command` reads as Bash; on Windows agy may run PowerShell **[U]**.
- A canceled planner response reads as completed, so `--interrupted drop` keeps it (no capture) **[U]**.
- In a real terminal: `agy --conversation <id>`, and how the window approves mukade's chat tools
  **[U]**.
- A conversation with several workspace folders lists the first by name (agy runs commands there).
- agy keeps probes in `cache/last_conversations.json` after `agy conversations clean`.

## ✅ Done on 2026-11-28

| what | before | now |
|---|---|---|
| Live tests ([guide](docs/live-tests.md), [record](docs/verification/2026-11-28-live-runner.md), [design](docs/superpowers/specs/2026-11-28-live-tests-and-harness-parity-design.md)) | each harness checked by a one-off run for one version, by hand in the real stores | `node tests/live/run.mjs` installs the pinned harnesses into `.live/`, each with its own store, takes the mukade CI built, hops every pair, reads each back and has each destination open it (model-free where it can, else against a local mock); a matrix and a report. Two runs on Linux, the second from fresh installs after a review of the runner (its sweep stops only what it started, Ctrl-C stops the run, a failed seed fails it, the installs' caches stay in `.live/cache/`, no `GIT_*` of the shell): 36 of 36 pairs and 4 of 4 chat launches pass each time; Hermes and DeepSeek Harness chat not checked (no adapter). Not yet run on Windows **[U]** [19] |
| The whole Rust suite in CI | Verify ran the unit tests and one of the 56 files in `tests/`; nothing compiled `cfg(windows)` code before a release | `cargo test --locked --no-fail-fast -p mukade` on `ubuntu-24.04` and `windows-latest`, every push to `develop`; the `mukade` it built is an artifact (`mukade-Linux`, `mukade-Windows`, 14 days), the one the live runner takes. The first Windows run found chat files an elevated administrator's token owns (fixed) |
| Imago 1.5.0, Sigrid 6.21.2 | Imago 1.4.1, Sigrid 6.15.1 | the package and `imago-shell` at `v1.5.0`. Sigrid 6.20.0 to 6.21.1, where overlays moved to Ark UI, failed the smoke test twice: Escape no longer closed the members drawer with the focus outside it (Ark marks a declined Esc handled, and the command layer skipped it), and a notice told under a modal window was hidden from assistive technology. Both fixed in Sigrid ([acaprino/sigrid#80](https://github.com/acaprino/sigrid/pull/80), 6.21.2). The Hop form holds Enter on a native check box or radio too |

## ✅ Done on 2026-11-25

| what | before | now |
|---|---|---|
| The desktop on Imago 1.2 and Sigrid 6.10 ([desktop guide](docs/desktop.md#look-and-desktop-behaviour)) | vanilla TypeScript, HTML strings and nine stylesheets of its own (317 lines) on Imago 0.4.1, with two looks (Smooth, ONI) | React on Sigrid's parts inside Imago's `AppWindow`, no class, style or stylesheet of its own, the suite's one look; the window is `imago-shell`'s plugin. The sessions are Sigrid's `Tree` beside the transcript in a resizable `SplitPane`; Close room, Forget folder and Forget sandbox are done at once with Undo; Settings are a dialog of the palette; the chat's Lanes view was tried on `GraphCanvas` and dropped |

## ✅ Done on 2026-11-19

| what | before | now |
|---|---|---|
| The Smooth look ([desktop guide](docs/desktop.md)) | one look | Smooth by default, dark and light following the system; Oni, the first look, in Settings |
| Hop options in the window | destination, compaction (none, portable, summary), subagents, branches, reasoning, shell, prompt | also native compaction, the summary's intent, model and kept turns, the destination's model and provider, unfinished turns, without tools |
| The terminal browser | `mukade-tui.exe` beside the app | removed: the desktop app is the interface, the command line stays |
| Harnesses page | `mukade harnesses` and `scan` in the terminal only | a page per harness (binary, version, store, installations), a scan of the whole computer with progress, folders kept, installs on the system or into an npm sandbox with its own store. Installs not tried for real yet **[U]** |
| A live session in the reader | read once, as it was when opened | read again when its file changes; the reader keeps its place, or follows the end |
| Chat in the window ([design](docs/superpowers/specs/2026-11-16-desktop-chat-redesign-design.md), layer A) | read only: a flat list of one room | graph, lanes and feed of the same events, a replay, one filter, members and instructions; the window joins as the host's member and writes, opens, closes, reopens and deletes rooms, starts and stops the service, launches agents; search everything; a session's rooms. Not tried against the real service yet **[U]** |

## ✅ Done from 2026-11-13 to 2026-11-16

| what | before | now |
|---|---|---|
| First release, v0.1.0 ([release](https://github.com/acaprino/mukade/releases/tag/v0.1.0)) | source only | a Windows x64 zip with `mukade.exe`, `mukade-ui.exe` and `mukade-tui.exe`, and their SHA-256 sums; unsigned |
| A session of any size ([ADR-0004](docs/adr/ADR-0004-size-agnostic-session-reads.md), [guide](docs/reading-large-sessions.md)) | every read held the whole session: 612 MiB at peak for a 229 MiB session | `overview` reads the two ends of a file; `dump --clip` and `--stream`, and a streaming document writer: 70 MiB and 50 MiB at peak for the same session |
| Claude Code titles | a session without `/rename` was named by its last prompt | the name Claude Code's own model gives it (`ai-title`) comes first, as in Claude Code's picker |
| Desktop look ([desktop guide](docs/desktop.md#look-and-desktop-behaviour)) | the shell of the first version | Shinatama's frame, glass and type; black lacquer, graphite grey and violet; dark by default |
| Chat guide ([usage](docs/usage/chat.md)) | a source build met `Chat data directory is inside a project` with no explanation; the guide told the command line to `ack` | the data-folder rules and every refusal, `MUKADE_DATA_DIR` per shell, the command line's own acknowledgement, a Chat block in troubleshooting |

## ✅ Done on 2026-11-12

| what | before | now |
|---|---|---|
| Hermes Agent and DeepSeek Harness ([design](docs/superpowers/specs/2026-11-12-hermes-deepseek-design.md), [ADR-0002](docs/adr/ADR-0002-hermes-and-deepseek-harness-read-first.md) amended) | neither was supported | both read and written: Hermes `state.db` (schema 32+) and, as a destination, through `hermes sessions import` (tools as text) ([live](docs/verification/2026-11-12-hermes-writer-live.md)); dsh zstd logs, resumed by `dsh` 0.2.2-rc.1 ([live](docs/verification/2026-11-12-dsh-writer-live.md)); the TUI lists, hops and resumes Hermes, and says dsh has no terminal UI; `--compaction summary` from either is refused with its reason (a run on either appends to the session) |
| Forks, part A ([design](docs/superpowers/specs/2026-11-12-forks-branches-design.md)) | a Claude Code or Codex fork looked like an unrelated session; Pi's `parent` was a path; OpenCode's fork count counted subagents; a Codex `thread_rolled_back` turn travelled as live history; a referenced fork counted its origin's later turns as its own dropped branch | every reader names a fork's origin (`parent`, `parent_kind` `fork` with `at`), Pi's `parent` is an id, `harnesses` counts forks for all six, a rolled-back turn is `Meta(OffBranch)`, a referenced fork reads its origin's prefix only, the manifest states `source.parent` and `source.parent_kind` |
| Forks and branches, part B ([design](docs/superpowers/specs/2026-11-12-forks-branches-design.md)) | `--all-branches` was Codex only and one linear splice; `dump` dropped every abandoned record | `Session.branches` and `branches` in the dump document; `--all-branches` for Claude Code, Codex and Pi sources; Claude Code and Pi destinations write the tree, Codex writes a branch and rolls it back, OpenCode, Hermes and DeepSeek Harness leave branches out and count them (`counts.branches_kept`, `branches_dropped`); a library hop asks with `HopRequest.all_branches`, and `hop::reads_all_branches` says which sources take it, without reading (for the desktop app's option) |
| Subagent sessions, phase 1 ([spec](docs/superpowers/specs/2026-11-12-subagents-design.md)) | Claude Code children unreadable and never listed; OpenCode's `parentID` missed; `parent` meant fork for Pi, spawner for Codex and OpenCode, unsaid; what a child reported to its parent read as `Meta` and lost silently | `parent_kind` (fork / spawn with call and agent) on every parent; Claude children `<parent-id>.<agentId>` read and listed (`list --children`, the TUI); reports the parent received are user turns, an encrypted Codex one counted (`dropped_subagent_messages`) |
| Subagent sessions, phase 2 ([plan](docs/superpowers/plans/2026-11-12-subagents-phase2.md)) | a hop left a session's subagents behind; `dump` had no way to carry them | `dump --children` nests each child's document; `hop --children` writes each child as a session of its own after the parent, linked where the destination can (OpenCode `info.parentID`, checked with the real `opencode` 2.2.5 in a scratch store; Claude Code `subagents/` folder), unlinked for Codex and Pi, and lists them in `manifest.children` |
| `write --children`, the hop registry ([design](docs/superpowers/specs/2026-11-12-hop-registry-design.md)) | `write` left a document's subagents; a hopped fork was a copy linked to nothing; a repeated hop said nothing | `write --children` writes them as `hop --children` does; `mukade-data/registry` remembers each write; a fork hopped after its origin is linked to the origin's copy in Claude Code (`forkedFrom`) and Pi (`parentSession`); a repeated hop of an unchanged session names the earlier copy (`manifest.earlier`); `MUKADE_REGISTRY=off` |
| Chat launch for OpenCode and Pi ([record](docs/verification/2026-11-12-chat-live.md#run-9-the-opencode-and-pi-launch-kits-on-linux-without-the-harnesses)) | `chat launch opencode\|pi` refused (exit 2); a listener stopped by the user held the member's stream, so the next prompt's news was lost to `stream_busy` | OpenCode 2: a server plugin and the MCP entry in `OPENCODE_CONFIG_CONTENT`, a private server (`--standalone`); Pi: one extension (`pi -e`) that registers the MCP entry; both join, get the news with each prompt and go on when listening, a typed prompt (and Escape in Pi) ends the wait; a stopped hook cancels its call (`notifications/cancelled`), waits run in 5 s slices. Live on Windows with OpenCode 2.2.5, Pi 1.4.0 and Claude Code ([run 10](docs/verification/2026-11-12-chat-live.md#run-10-a-launched-opencode-pi-and-claude-code-real-models-on-windows)): the plugin loads with `--standalone`, `{env:…}` expands, the synthetic message comes ahead of the prompt, Pi's extension connects its server, all three models answer through `chat_send` |
| `next.md` code items, 2026-11-12 (afternoon) | the items below | Claude Code `queued_command` prompts typed mid-turn are user turns in place (once when a plain row repeats them); the Codex reader reads `<shell>cmd</shell>` and a call's shell given as a path (`cmd`, `fish`: no dialect, text form); Pi's `powershell` tool where `defaultTools` turns it on; a seeded DeepSeek fork names `at` (dsh's `buildForkSeed`: the event before `session/end-seed`); `list --children` keeps each child's `meta.json` in the listing cache; the summary's run folder is unique per call and spared while its process runs; the manifest names no model when the summarizing run named none; a test covers the fork leftover `dump` prints |
| Desktop hop through the library | the window's hop repeated the library's read, compaction and write, and kept its own copy of the refusal of a summary with every branch | `hop` builds a `HopRequest` and calls `hop_into`, as the TUI does: one rule set for the CLI, the TUI and the window; the folder for the destination's facts is the listing's first, as in the TUI; a test checks that each window hop lands in `mukade-data/registry` |
| Branch planning speed | each branch copied every entry it shares, verbatim records included, three times (the chain, the shared path, the branch's conversation): 390 ms of planning for a 1,289-block session with one branch (debug build) | the planner borrows the entries, so a branch costs one plan of its conversation and nothing is copied: 390 → 44 ms on that session; 3.2 → 1.2 s over the 194 readable sessions with branch points on the author's store, branch and block counts unchanged (three sessions written to during the runs aside) |
| OpenCode fork with a `before` boundary | `at` was none: the boundary names the message after the fork's last | `at` is the parent's message just before it in `seq` order, read from the store in the listing and in a read (OpenCode 2.2.5 ends the copy there, `SessionProjector.projectFork`); none with `--from-file` |
| Destination shell (L11/L13) | without `--dest-shell` every shell call into Codex, OpenCode and Pi was text (0 of 696 real Desktop calls toward Codex); Claude's `PowerShell` never offered; TUI hops passed no shell | the destination's own: Codex by platform, OpenCode's `shell` or `$SHELL`, Pi's `shellPath`; Claude's `PowerShell` where the installation runs it; CLI and TUI; `--dest-shell none` names no dialect, so shell calls into Codex, OpenCode and Pi stay text as before, while Claude's offered set is unchanged ([tables §4.1](docs/tool-conversion-tables.md#41-shell)) |

## ✅ Done on 2026-11-11

Records: [Linux](docs/verification/linux-2026-11-11.md) ·
[Codex code mode](docs/verification/2026-11-11-codex-code-mode.md).

| what | before | now |
|---|---|---|
| Claude Code `live` on Linux | `[U]`, and in fact **broken** (`null` for every live session) | fixed, verified on 2.1.322: `true` / `false` / `null` all correct |
| Timeout off Windows | only the child was stopped; its subprocesses kept running | the whole process tree is stopped; Ctrl-C still reaches the harness |
| Test suite on Linux | 6 tests failed (test-harness bugs) | **519 / 519 pass** |
| TUI export / import | missing | `e` exports, `i` imports into any installation |
| Codex code mode (L10) | every Desktop `exec` call travelled as text | literal scripts read as their calls, each with its own result: 725 of 981 real scripts |
| Codex `apply_patch` | an edit with no path, always text | one added file → write, one hunk → edit, several hunks → multi-edit (Pi) |
| Codex subagent parent | `meta.parent` always empty | read from `session_meta.session_id` |
| `updated` for Codex and Pi | always empty | Pi: newest record time; Codex: database, else file time |
| `--keep-turns` with `--compaction summary` | the summary was paid for before the turn check | the check comes first |

---

## 🟢 Needs your Windows machine (free)

**Setup and TUI**

1. **Setup + whole suite on Windows** [0]: suite done on 2026-11-12 at `90c3d91` plus two Windows
   fixes (a launch file's path took `/`; a test fixture path took `/` that `cmd`'s `type` refuses):
   `cargo test --workspace --no-fail-fast` **1105 passed, 0 failed**, 5 ignored (1116 after the fixes of the same day) (CLI, TUI, desktop
   `mukade-ui`); `npm test` 16 / 16; `mukade harnesses` lists all six ([record](docs/verification/windows-2026-11-12.md)). Left: `build.bat`
   built `mukade.exe` and `mukade-tui.exe`, its `mukade-ui` link failed while another session built
   the same `target` (`LNK1181`); rerun it alone. Since 2026-11-28 CI runs the whole suite on `windows-latest` on
   every push to `develop`.
2. ✅ **TUI export / import** [1]: `e` exports, `i` imports into Pi, Pi opens it (2026-11-12, driven in a pseudo-console).
3. ✅ **Windows timeout still kills the tree** [2]: `summary failed` after 4.2 s, no child left (2026-11-12).

**The live runner**

- **The live runner on Windows** [19] [U]: `node tests/live/run.mjs`, 36 pairs and the chat launches; its `.cmd`
  launchers, `taskkill`, the PowerShell process list and the `gh run download` of mukade have run nowhere yet.

**Codex**

4. ✅ **Code mode on a real Desktop thread** [3]: hopped live on 2026-11-12 (24 `exec`: 17 shell
   calls and 4 patches split out, 7 kept whole). Pi: 16 `bash`, 3 `write`, 1 `edit`, each with its
   result. Codex, after the writer fixes of the same day: resumes with no flag, draws its prompts,
   answers and `Ran <command>` with the output.
5. ✅ **Subagent parent on a real thread** [4]: `dump` and `list --children` name the
   `thread_spawn_edges` parent (2026-11-12).
6. **Chain of pages** [5] [U]: one page in 982 rollouts, its base a plain file; never a chain. Needs
   two edits of a message in the Codex app.

**Cleanup, speed, real life**

7. ✅ **Remove the old Claude Code test sessions** [9]: removed on 2026-11-12 (the
   `…-scratchpad-live-claude-work` folder was already gone; the five `D--mukade-test-scratch-*`
   folders of the [fork check](docs/verification/2026-11-12-fork-link-live.md) and the
   [Windows record](docs/verification/windows-2026-11-12.md)). Left: their trust entries in
   `%USERPROFILE%\.claude.json`, harmless; remove them with no Claude Code running.
8. **Listing cache on a cold disk** [12] [U]: warm disk on 2026-11-12, 436 rows: 458 ms with the
   cache deleted, 189–197 ms after; cold 11 s not reproduced (needs a reboot).
9. ✅ **100 MB session speed** [13]: 132 MB into Pi in 1638 ms (read 1008, write 183) on 2026-11-12.
10. **Real-life shapes** [14]: auto-compaction, a second compaction, a Claude Code rewind and an
    image hopped into Claude Code and opened on 2026-11-12. Left [U]: a Pi session after `/tree`.
11. ✅ **Claude Code shows a written subagent** [15]: the parent opens, its transcript view shows
    each spawn with `→ <child id>`, `/resume` lists no child (2026-11-12).
12. ✅ **Claude Code resumes the right leaf of a hopped tree** [18]: it opens at the source's last
    turn; the branch is still there afterwards (2026-11-12).

## 🟡 Needs a few model calls

13. **Codex summary with its real model** [6] [U]: only a mock so far (quota).
14. **A session bigger than the source model's window** [7] [U]: must end `summary failed`, never half a summary.
15. **Claude Code signed thinking really validated** [8] [U]: needs a source whose last assistant
    turn is a tool call with thinking; then the tampered copy must be refused.
16. **Hermes resumes a written session with a model** [16] [U]: `hermes --resume <id>` on a session `hop`
    imported, with the free OpenRouter route; the import and the read-back are verified, the answer is not.
17. **dsh resumes a written session and the model calls a tool** [17] [U]: the live resume answered a plain
    prompt, and on 2026-11-28 dsh 0.2.2-rc.5 resumed all six harnesses' hops against a mock that answers text
    ([record](docs/verification/2026-11-28-live-runner.md)); a task that makes it read a file settles the converted tool history.

## 🔵 Needs code (next)

**Designed on 2026-11-16, not built:**

- *An overdue worker and a write turn* for the chat service ([spec](docs/superpowers/specs/2026-11-16-chat-overdue-write-turn-design.md)):
  a lead is told when a worker it instructed falls silent; members take one advisory turn before
  writing files in a shared checkout. Open: the confirmation of the one new test seam (a clock the
  bus owns).
- *The desktop chat view redrawn* ([spec](docs/superpowers/specs/2026-11-16-desktop-chat-redesign-design.md),
  [prototype](docs/mockups/desktop-chat.html)): the room as a graph with replay, as lanes and as a
  feed; writing, rooms, launch and the service from the window; one search over everything.
- *The portable package outside the clone:* `build-release` assembles `release\` inside the
  checkout, where chat always refuses its data folder. Today the guide says to copy it out.

**Found on Windows, 2026-11-12, fixed the same day** ([record](docs/verification/windows-2026-11-12.md)),
each checked live:

- ✅ *Codex writer, provider:* with none stated or configured, `session_meta.model_provider` is
  Codex's own default `openai`; without one Codex 0.167.2 refused to resume (``Model provider ``
  not found``).
- ✅ *Codex writer, screen:* a written thread is `history_mode: "paginated"` and carries the
  `item_completed` events Codex 0.167 draws from (`UserMessage`, `AgentMessage`,
  `CommandExecution`); every turn another prompt follows gets its `task_complete`. Left [U]:
  whether the screen leaves out a branch written and rolled back (`--all-branches`).
- ✅ *Claude Code reader:* a row of the resumed chain whose `parentUuid` is nowhere in the file is
  read after the row before it, counted as `relinked_parents` (the real 98 MB transcript: 1).
- ✅ *Pi writer from Claude Code:* `provider: "anthropic"` (Claude Code's only provider), so Pi
  names `anthropic/<model>`, never `undefined/<model>`.

**Forks, left open** ([design](docs/superpowers/specs/2026-11-12-forks-branches-design.md)).

- *Branches, written:* whether Claude Code 2.1.322 resumes the intended leaf of a mukade-written file with several leaves, and whether Codex counts the user-role messages mukade writes inside a turn (a tool result written as text) when it rolls back, are **[U]** (a live load without a prompt would settle them); a paginated Codex fork or redo page is read, never written; OpenCode keeps no branches (its `revert` is not read).
- *Fork links through a hop:* written into Claude Code (`forkedFrom`) and Pi (`parentSession`) when the origin was hopped there first ([registry](docs/superpowers/specs/2026-11-12-hop-registry-design.md)). Not yet: Codex (`forked_from_id` and the ordinal in the written rollout), OpenCode (`fork` through `session import` [U]). Claude Code: checked live on 2026-11-12 ([record](docs/verification/2026-11-12-fork-link-live.md)): a `/branch` hopped after its origin names the origin's copy and opens; `/resume` lists it as a row of its own, as it lists its own `/branch` (the picker groups by session id, never a fork under its origin).
- *Claude Code `--fork-session`:* its rows carry **no** `forkedFrom` (2.1.322, live): the origin's uuids under the new `sessionId`, so `list` shows such a fork as a root; only shared uuids would tell it. The leaf flags of 2.1.322 are not read: they sit on `last-prompt` rows (`leafUuid`, `explicit`, `rewound`, `cutUuid`); in the binary, an explicit rewound checkpoint marks `cutUuid` and its ancestors hidden until a later row descends from them (`noteCheckpoint`/`noteRow`), and a `leafUuid: null` with `explicit` clears the leaf. A real rewound transcript is needed to implement it against.
- *Branch planning:* a branch still plans its whole conversation once (the shared part is planned once per split point). Planning only its own entries from the planner's state at the split would remove that; not done, because the author's store keeps at most 2 branches per session, which cost about 25 ms (debug build).
- *Codex:* a thread that survives only as a database row cannot be told as a fork (no fork column); a paginated fork is read, never written.
- *DeepSeek Harness:* a fork made in dsh's web UI (0.2.2-rc.1, `forkSession`) writes `isSeeded: true` and **no `parentSession`**, so its parent is not recorded and it lists as a root; its `at` is set only where a header names the parent. Hermes `/branch` has no `at` (the copy boundary is not recorded).

**Subagents, left open** ([spec](docs/superpowers/specs/2026-11-12-subagents-design.md); phases 1 and 2 are done above):

- *Writing:* a fork or inherited-context child is
  written with what its own file holds (`inherits_context` in its manifest entry); Codex and Pi
  children are unlinked sessions (neither records a spawner a writer can set). A repeated
  `hop --children` writes a new copy of the tree; the registry's notice names the earlier copy.
  `--compaction portable|summary` covers the session alone.
- *Claude Code, written children:* **[U]** whether Claude Code lists or resumes one ([11]).

- *Claude Code:* a fork child's context (its `fork-context-ref` into the parent) is not read; a
  child whose chain continues in a sibling agent's transcript is refused (7 of 825 on the author's
  store); `forked-skill` files and `workflows/` are not listed.
- *Codex:* the encrypted prompts a parent sends its children stay encrypted; threads whose rollout
  is gone are listed by `--children` as before.
- *TUI:* `R` on a Claude Code child names the parent to resume instead.
- *Claude Code queued prompts* [U]: the 25 on the author's store that are also a plain row are read
  once when the two are adjacent; whether Claude Code ever writes the plain row further away is not
  checked.

**Shell dialects, left open** ([spec](docs/superpowers/specs/2026-11-12-destination-shell-design.md)).

- *Pi with `defaultTools` naming plain tools* (e.g. `["read","powershell","edit","write"]`): Pi then
  drops `bash`, mukade still offers it.
- *Codex Desktop with its agent in WSL* [U]: which shell its rollouts declare.

## 🔴 Needs an API key

- **Remote room members against a real provider** ([ADR-0007](docs/adr/ADR-0007-remote-room-members.md),
  [usage](docs/usage/chat-remote.md)) [U]: `mukade chat remote` is tested against a mock provider
  only. Still to run: OpenAI (`openai-chat` and `openai-responses`), Anthropic, OpenRouter and a local
  server (Ollama's `/v1/`, vLLM); the Windows release build (SChannel); a run behind a corporate proxy.
  ADR-0007 is accepted after the first real run on Windows. The desktop app does not launch remote
  members yet.

18. **OpenCode's own `anthropic` provider** [10] [U]: mukade writes `native.signature` /
    `native.encrypted`; only `openrouter` is verified live.
19. **OpenAI encrypted reasoning through OpenRouter** [11] [U]: written as `reasoning.encrypted`,
    never exercised.

## ⚪ Needs macOS (no machine yet)

17. `live` uses `ps -p` and does **not** compare `procStart` there [U]: a reused pid reads as live.
18. The process-tree kill through `ps -A` [U] (Linux uses `/proc`; same logic).

---

## 🧭 Known limits, by decision or waiting on upstream

Not bugs. Each is stated in the docs where it applies.

**Codex**

- **Subagent threads are not carried** with their root thread in a hop (phase 2 above): each is its
  own session, `list --children` lists it.
- **`apply_patch`** with several files, a delete, a move or an end-of-file anchor travels as text,
  and the patch form toward Codex is not written.
- **Code-mode scripts with variables, `Promise.allSettled` or `ALL_TOOLS`** (256 of 981 real ones)
  stay one `exec` call in text form: nothing is evaluated.
- **`threads` layout:** the reader asks only for columns it finds (`PRAGMA table_info`). A Codex
  that renames them lists rollouts as before, without the database rows; nothing warns.

**Other harnesses**

- **Claude Code prompts without a `sessionId`** (old Claude Code) name a project, not a session: skipped.
- **OpenCode legacy rows** become readable only after OpenCode itself migrates that database;
  mukade never starts OpenCode to do it.
- **Native-compaction budgets:** one conservative budget for all destinations, based on the
  verified OpenCode ceiling. The other harnesses' own trigger values are not all verified [U].
- **Hermes Agent** ([page](docs/harnesses/hermes-agent.md)): a written session has user and assistant text
  only (tools as text, no model, no reasoning); the import takes about a minute; `--compaction summary`
  and `native` are refused. One live import was left untitled by Hermes, the cause is not known.
- **DeepSeek Harness** ([page](docs/harnesses/deepseek-harness.md)): no terminal UI, so the TUI cannot resume
  it; no image is written; `--compaction summary` and `native` are refused; format 4 only.

**Small review points still open** (harmless, low priority)

- The tests sharing `mukade-data/tmp` assume `cargo test` runs one test binary at a time (not nextest).
- A test that the strict gate writes nothing on refusal would need a hook in production code.

---

## History

- 2026-10-30: the `tests/regressions.rs` cases moved into the test files of the parts they test
  (`f81b182`).
- 2026-11-04: live Codex → Codex hop with real encrypted reasoning passed, including the
  tampered-copy refusal; it found the message-id shape that made written threads unresumable
  (fixed). `--compaction native`: native compaction records accepted by all four real binaries
  (`docs/verification/native-compaction-live.md`).
- 2026-11-08: listing coverage (`docs/verification/listing-coverage-2026-11-08.md`).
- 2026-11-10: `list --archived true|false`, the same for every harness; `--interrupted keep|drop`
  (hop, write and document), an interrupted turn read as one.
- 2026-11-11: Linux verification, Codex code mode and the fixes above.
