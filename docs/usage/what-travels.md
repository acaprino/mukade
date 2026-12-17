# Choose what travels

A hop, `write` or `document` carries the whole session by default. This page is for when you want
less or more than that: a long session made smaller, half-done turns left out, abandoned branches or
subagent sessions carried too, tool calls left out, and what becomes of tool calls and reasoning.

## Examples

```powershell
# Carry the source's own compaction summary and the tail it kept (the source must have compacted)
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --compaction portable

# Keep the whole history; if it is too large for a 200000-token window, add Claude Code's own compaction record
mukade hop codex YOUR_CODEX_THREAD_ID claude_code --cwd 'C:\work\my-project' --compaction native --context-window 200000

# Have the source's own model write a summary now, and keep the last two user turns verbatim
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --compaction summary --keep-turns 2

# The same kind of summary, written with the prompt for a review
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --intent review

# Leave out what the agent did in turns it never finished; the prompts stay
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --interrupted drop

# Carry the abandoned branches of a rewound session too
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --all-branches

# Write the subagent sessions too, each as a session of its own
mukade hop claude_code YOUR_CLAUDE_SESSION_ID opencode --children --cwd 'C:\work\my-project' --project-id YOUR_PROJECT --model-provider YOUR_PROVIDER

# Leave out the tool calls and their results
mukade hop codex YOUR_CODEX_THREAD_ID claude_code --cwd 'C:\work\my-project' --without-tools

# Carry reasoning of another provider as labelled visible text instead of dropping it
mukade hop codex YOUR_CODEX_THREAD_ID claude_code --cwd 'C:\work\my-project' --reasoning as_text
```

## The options at a glance

Which command takes which option. Another command refuses each of them (exit 1).

| option | decides | taken by | default |
|---|---|---|---|
| `--compaction` | how much of a long history travels | `none`, `portable`, `summary`: `dump`, `hop`; `native`: `document`, `hop` | `none` |
| `--intent` | what a summary emphasizes | `dump`, `hop` | `generic` |
| `--interrupted` | the work of unfinished turns | `hop`, `write`, `document` | `keep` |
| `--all-branches` | abandoned branches | `dump`, `hop`, `document` (`write` refuses it, and writes the branches a document holds) | only the branch the harness resumes |
| `--children` | subagent sessions | `dump`, `hop`, `write` (and `list`, to list them) | the session alone |
| `--without-tools` | historical tool calls and results | `hop`, `write`, `document` | kept |
| `--reasoning` | reasoning blocks | acts when a session is written: `hop`, `write`, `document` | `drop_foreign` |

## Make a long session smaller

| `--compaction` | the destination receives | model call | commands |
|---|---|---|---|
| `none` (default) | the whole history | none | all, as the default; named on the command line, `dump` and `hop` only |
| `portable` | one handoff message holding the **source's own compaction summary**, then the tail that compaction kept | none | `dump`, `hop` |
| `summary` | a summary the source's model writes now; `--keep-turns n` adds the last n user turns verbatim | one, on the source's account | `dump`, `hop` |
| `native` | the whole history, plus the destination's own compaction record with a deterministic summary | none | `document`, `hop` |

`write` takes no `--compaction`, not even `none`: it imports a document that `dump` already
compacted. `document` takes only `native`. An unknown mode is refused
(`unknown --compaction <mode> (none, portable, summary, native)`, exit 1).

A session that compacted itself still holds its last compaction when it travels with `none` or
`native`: the manifest then has the same two lines as with `portable` (below).

### `portable`: reuse the source's compaction

*The history is huge but only the recent turns matter.*

```powershell
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --compaction portable
```

- The source must have compacted at least once (a Claude `/compact`, a Pi compaction, a Hermes
  summary row, a dsh `compaction/summary`, …). Otherwise the hop is refused with a reason and nothing
  is written (exit 2):
  `unsupported: --compaction portable carries the source's own compaction summary, and this session holds none (it was never compacted, or its harness keeps no compaction mukade reads): hop it whole, or use --compaction native toward a destination that takes it, or --compaction summary from a source that takes it`.
- A Codex 0.165 summary is encrypted by its provider, so it has no readable text and is refused too
  (exit 2): `unsupported: --compaction portable: the source's last compaction summary has no readable text (Codex 0.165 keeps it encrypted by its provider), so there is nothing to carry; hop the whole history instead, or use --compaction summary or --compaction native`.
- Antigravity CLI, Antigravity IDE and VS Code Copilot sessions hold no compaction record mukade
  reads, so `portable` from them is always refused.
- The manifest keeps the line `the source's compaction summary travels as one user message` and how
  many entries were kept (`the source's own compaction is in the session (kept <n> entries after the
  boundary, from <id>)`).

### `native`: keep everything, add a native boundary

*The imported history is larger than the destination model's useful budget, but nothing should be
removed.* Mukade keeps the whole session and appends the destination's own compaction record with a
deterministic, free summary of the earlier user requests. The destination sends that summary plus
the recent tail to its model, and the older rows stay readable.

```powershell
mukade document opencode codex YOUR_CODEX_THREAD_ID --from-file 'C:\path\rollout.jsonl' --cwd 'C:\work\my-project' --project-id YOUR_PROJECT --model-provider YOUR_PROVIDER --model YOUR_MODEL --compaction native --context-window 1000000 --max-output-tokens 64000 --text-token-factor 1.3333
mukade hop codex YOUR_CODEX_THREAD_ID claude_code --cwd 'C:\work\my-project' --compaction native --context-window 200000
```

| destination | the record written |
|---|---|
| OpenCode | `compaction` with `metadata.keepID` |
| Pi | `compaction` with `firstKeptEntryId` |
| Codex | `compacted` with `replacement_history` |
| Claude Code | `compact_boundary` followed by an `isCompactSummary` row |
| Hermes, DeepSeek Harness, Antigravity CLI | none: `--compaction native` toward them is refused (exit 2, `--compaction native is not supported toward <harness>`); use `portable` or no compaction |

The source does not matter: any source, Antigravity IDE and VS Code Copilot included, can be hopped
with `native` into the four destinations above.

The options:

- `--context-window` is required and above zero (without it, exit 1:
  `--context-window is required with --compaction native`). It is the destination model's own
  window, in tokens, as its provider documents it: mukade never guesses one.
- `--max-output-tokens` defaults to 16000.
- `--text-token-factor` is optional: a number of at least 1 that multiplies the estimate of
  chars/3 tokens (the default). A factor below 1 is refused before the source is read (exit 1,
  `--text-token-factor 0.5: a token factor is a number of at least 1 (the estimate never goes below chars/3)`).
- These three go only with `--compaction native`, and only on `document` and `hop` (exit 1
  otherwise).

How the boundary is placed:

- The budget is the smaller of half the window and OpenCode's automatic-compaction ceiling minus room
  for the next turn (`src/native_compaction.rs` `import_budget()`). The ceiling is the window minus
  15% of it, or minus 16000 tokens when that is more and the window is at least 32000. The room is
  `--max-output-tokens` plus 8000.
- When the whole history fits the budget, no record is appended: the session is written whole, as
  without the option.
- Otherwise the boundary leaves as recent a tail as fits; the newest message always stays after it.
- The summary is a numbered list of the earlier user requests, each cut at 1000 characters, at most
  24000 characters in all; requests that do not fit are named as omitted, and stay in the history.

What it reports:

- `document` reports the boundary under `native_compaction` (`null` when the history fits).
- `hop` puts `"compaction": "native"` in the manifest (`options.compaction`).
- No model is called. `dump` refuses this mode (exit 1:
  `--compaction native needs a destination writer: use document or hop`).

### `summary`: the source's own model writes one

*The session is long, it never compacted, or its summary is encrypted (Codex).* The source harness
summarizes it with its own model, login and configuration, in a run that saves nothing in its store;
the destination starts from that summary.

```powershell
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --compaction summary

# export the summary and import it later, or elsewhere
mukade dump codex YOUR_CODEX_SESSION_ID --compaction summary --output 'C:\work\summary.json'
mukade write opencode 'C:\work\summary.json' --cwd 'C:\work\my-project'
```

| option | effect |
|---|---|
| `--keep-turns 2` | also keep the last two user turns verbatim after the summary (default 0) |
| `--summary-model <id>` | a cheaper model (default: the session's own) |
| `--summary-timeout <s>` | bounds the run, in seconds above zero (default 300); a value too large for the clock sets no bound |

These three go only with `--compaction summary` or `--intent` (exit 1 otherwise:
`--keep-turns, --summary-model and --summary-timeout go with --compaction summary or --intent`).

**Cost and record.**

- One model call on the source's account.
- The manifest's `options.summary` says which model wrote it, which intent prompt, how long it is
  and, for Claude Code, what it cost.
- `losses` says what the summary stands for: `the whole history (<n> entries) travelled as a summary
  written by <harness>'s model`, or `the history before <id> (<n> entries) …` when `--keep-turns`
  kept turns.
- A `dump` document keeps who wrote the summary, so the manifest `write` makes later says it too.
- A summary that cannot be written (error, empty reply, deadline) writes nothing (exit 4).

**Refused (exit 2).**

- With `--all-branches`: the summary stands for the branch the source resumes.
- With `--from-file`, unless the source is Pi: only Pi forks a session from a file.
- A Hermes or DeepSeek Harness **source**, with its reason: neither has a run that leaves the session
  as it was (`hermes chat --resume` and `dsh --session-id` append the question to it). Use `portable`
  or `native` for those two.
- An Antigravity CLI **source**: `agy -p` always records a conversation.
- An Antigravity IDE or VS Code Copilot **source**: neither has a headless summary runner, and
  neither keeps a compaction `portable` could carry. Omit the compaction options to keep the whole
  session. To add a boundary when hopping into a destination that supports it, use
  [native compaction](#native-keep-everything-add-a-native-boundary).
- `--keep-turns <n>` on a session with no user turn, before the source's model is asked:
  `unsupported: --keep-turns <n>: the session has no user turn to keep`.

**A leftover fork.** OpenCode summarizes in a fork of the session, which mukade deletes afterwards.
If it could not be deleted, `dump` prints on stderr
`the summarizing run left a fork in the source store: run <command>`, and `hop` puts the same line in
the manifest's `losses`.

### Choose what the summary emphasizes

`--intent <name>` selects the prompt the source model is given. It implies `--compaction summary`,
so the destination receives the summary alone unless `--keep-turns` adds turns. It changes only the
summary prompt. `dump` and `hop` take it; it cannot go with another `--compaction` (exit 1:
`--intent goes with --compaction summary; it cannot be combined with another compaction`).

1. See the prompts: [`mukade intents`](#mukade-intents).
2. Pick one:

   ```powershell
   mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --intent review
   mukade dump codex YOUR_CODEX_SESSION_ID --intent analyze --output 'C:\work\summary.json'
   ```

3. To add your own, save `<name>.md` in `intent-prompts`: `security.md` is `--intent security`.

The prompts:

- Shipped: `generic`, `continue`, `execute`, `review`, `analyze`, `brainstorm`, `plan`. `generic.md`
  is used when `--intent` is omitted.
- The prompts are plain `.md` files in `intent-prompts` beside the executable
  ([where its files go](configuration.md#where-its-files-go)). Edited or added files are picked up by
  the next run. A host may set an absolute `MUKADE_INTENT_DIR` to keep them elsewhere.
- Every mukade command starts by creating the folder if needed and writing into it each shipped
  prompt that is missing. A file already there is never overwritten: an edited prompt survives, a
  deleted one comes back as shipped. A file in the folder wins over the shipped prompt of the same
  name.
- A prompt is plain text, its whitespace folded to one line. The file is UTF-8, not empty, and at
  most 64 KiB.
- A name that is neither a file in the folder nor a shipped prompt is refused, with the names
  available (`unknown intent <name>: …`, exit 1).
- A Windows `.cmd` or `.bat` launcher can receive only one line of ASCII letters, digits, spaces and
  `.,;:()`, not starting with a dash; any other prompt is refused before the harness starts. Name the
  harness's native executable to use accents or richer punctuation.

### `mukade intents`

Lists the editable summary prompts as JSON, without reading a session or starting a harness. It
takes no options: one is refused (exit 1).

1. Run `mukade intents`.
2. Read `directory`, `default`, and every prompt with `name`, `path`, `builtin` (the name ships with
   mukade) and `custom` (a file in the folder supplies it). The shipped prompts are copied into the
   folder, so they show `custom: true` too.
3. Use a name with `--intent` ([Choose what the summary emphasizes](#choose-what-the-summary-emphasizes)).

```json
{
  "directory": "D:\\tools\\intent-prompts",
  "default": "generic",
  "prompts": [
    {"name": "generic", "path": "D:\\tools\\intent-prompts\\generic.md", "builtin": true, "custom": true},
    {"name": "security", "path": "D:\\tools\\intent-prompts\\security.md", "builtin": false, "custom": true}
  ]
}
```

The real output lists every prompt, sorted by name; this one is cut to two.

## A session with interrupted turns

*You stopped the agent mid-answer, or the harness was killed, and the session holds half-done work.*
A session whose turns were **all** interrupted is exported like any other, with every prompt and
whatever the agent had written or run before each interruption.

| `--interrupted` | what is written |
|---|---|
| `keep` (default) | every turn as the source holds it |
| `drop` | finished turns whole; of an interrupted turn, the prompt alone (it is yours, and complete) |

`hop`, `write` and `document` take it. Another value is refused, and so is the option on another
command (`dump`, `list`, …), before a store is read (exit 1).

```powershell
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --interrupted drop
# start the last request again in the destination, without the half-written answer
mukade hop codex YOUR_CODEX_THREAD_ID claude_code --cwd 'C:\work\my-project' --interrupted drop --resume-prompt 'Start again from my last request.'
```

| a turn in the source | `keep` | `drop` |
|---|---|---|
| finished | prompt, replies, tool calls and results | the same |
| interrupted while the model was answering | prompt and the cut-off reply. Pi marks it `aborted`; another destination writes an ordinary reply, counted in `aborted_steps_as_replies` | the prompt |
| interrupted after tools had run | prompt, calls and results | the prompt |
| interrupted before anything was written | the prompt | the prompt |

**How a turn is known to be interrupted.** Mukade does not guess: it reads the sign the source wrote.

| source | the sign |
|---|---|
| Claude Code | the user row `[Request interrupted by user]`, or `[Request interrupted by user for tool use]` beside a tool result |
| Codex | the `<turn_aborted>` message and the `turn_aborted` event |
| OpenCode | an assistant row with no `finish`, or `finish: "aborted"` |
| Pi | an assistant message with `stopReason: "aborted"` |
| DeepSeek Harness | an assistant message with `interrupted: true`, or a `turn/end` event whose reason is `aborted` or `interrupted` |
| Hermes, Antigravity CLI, Antigravity IDE, VS Code Copilot | none read: `drop` leaves their turns as they are |

These markers are the harness's words: never written into the destination as a prompt, in either mode.

**Check what was left out.** The manifest states the mode, counts the steps and adds a loss line (a
hand-made Codex rollout of two interrupted turns, hopped with `--interrupted drop --manifest <file>`):

```json
"options": { "compaction": "none", "summary": null, "reasoning": "drop_foreign",
             "resume_prompt": false, "without_tools": false, "interrupted": "drop" },
"counts":  { "messages_in": 5, "messages_out": 2, "dropped_interrupted_steps": 2, … },
"losses":  [ "steps of interrupted turns omitted by request, with their tool results (2)",
             "interrupted_last_turn" ]
```

`messages_out` is the two prompts. `interrupted_last_turn` is still stated: the source did end on a
turn it never finished. With `keep`, cut-off replies written as ordinary ones add the loss line
`steps the source aborted or that failed, written as ordinary replies (<n>)`.

What it does not do:

- **A process killed while the model was answering leaves no sign** in a Claude Code or Codex file:
  that reply reads as an ordinary one, and `drop` keeps it. (A turn killed before anything was
  written is a prompt alone.)
- **A document made by `dump` keeps each reply's end but not the markers**, so `write --interrupted
  drop` sees the turns whose last reply was cut, not those interrupted right after a tool answered.
  `hop` reads the source itself and sees both: prefer it.
- **A summary is not rewritten**: turns folded into the summary (`--compaction portable` or
  `summary`) are the summary's; the option acts on the turns that travel as they are.
- It acts only where a session is written (above). In the desktop app's hop dialog it is
  Unfinished turns.

## A session that was rewound or branched

*You rewound in Claude Code, edited a prompt, or navigated back in Pi's `/tree`.* By default Mukade
reads the selected branch: abandoned turns do not become history in the destination, stay in the
source untouched, and are counted (`dropped_off_branch`, with the loss line `records of an abandoned
branch (a rewind or an edited prompt) left behind (<n>)`). `--all-branches` carries them (below).
Pi's `branch_summary`, `bashExecution`, `custom_message` and `context_edit` entries reach the
destination the way Pi shows them to its model.

**Claude Code: how the branch is chosen.**

- By the `last-prompt.leafUuid` checkpoint when present (a later continuation or a new user branch
  can supersede it), else the last non-sidechain user or assistant row.
- Parent links and compaction metadata give the order.
- Missing parents, cycles, duplicate UUIDs, contradictory compaction metadata and ambiguous records
  are refused, not assigned to a branch.
- Rules and refusals: [spec §2.1](../session-interchange-spec.md#21-claude-code-21311) and
  [the Claude Code page](../harnesses/claude-code.md#how-mukade-reads-it).
- Real automatic compaction and rewind are still to be verified against Claude Code itself
  ([next.md](../../next.md)).

**Codex Desktop 0.165: a thread over several files.** Such a thread is an earlier file plus a page
that continues from part of it (redone again, a further page continues from the previous one).
Mukade reads it as Codex resumes it: each earlier file up to the point the next continues from, then
the latest page. What the earlier files hold past those points is left behind and counted. A
`thread_rolled_back` event (a backtrack in the TUI) is read as Codex replays it: the last `num_turns`
user turns, with what followed them, are an abandoned branch, left behind and counted.

### Carry every branch: `--all-branches`

`dump`, `hop` and `document` take it, for a Claude Code, Codex or Pi source. Any other source is
refused (exit 2: `--all-branches (every branch, abandoned ones included) is read for claude_code,
codex, pi sessions only; …`).

```powershell
mukade dump claude_code YOUR_CLAUDE_SESSION_ID --all-branches --output C:\work\tree.json
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --all-branches
mukade hop codex YOUR_CODEX_THREAD_ID claude_code --cwd 'D:\Projects\my-project' --all-branches
```

The session's `entries` stay the path the harness resumes; each abandoned branch travels as a
**branch** that names the entry it left from. What each source calls one:

| source | a branch is |
|---|---|
| Claude Code | rows off the resumed path of the `parentUuid` tree (a rewind, an edited prompt) |
| Pi | entries off the resumed path of the `parentId` tree (`/tree`) |
| Codex | the turns a rollback dropped, and what an earlier file of a redone thread holds past the cut |

`dump` writes them in the document: `branches: [{from, messages}]`, `from` the id of the message the
branch leaves from (`null`: before the first); the key is absent when there are none. `write` reads
them back and writes them without being asked (it refuses `--all-branches`, exit 1: `dump` chose
them). What a destination does with them:

| destination | branches |
|---|---|
| Claude Code | one file, every row naming its `parentUuid`; each branch is written right after the row it leaves from, and the resumed path ends the file, so `last-prompt` and "newest row" name the same leaf |
| Pi | one file, `id` / `parentId` entries laid out the same way; the last entry is the leaf, so a branch that leaves after the resumed path's last message is left out (written last, it would be the one Pi resumes) |
| Codex | the branch is written, then undone by a `thread_rolled_back` of its user turns, so Codex resumes the path. Only a branch that starts at a user turn can be undone that way; another is left out |
| OpenCode, Hermes, DeepSeek Harness, Antigravity CLI | none: one conversation, every branch left out |

Rules:

- A branch is written only if, with the path it shares, it would pass the same checks as the whole
  conversation (every call answered once, no foreign reasoning).
- One that would not, or that leaves from a record the session does not hold, is left out.
- The manifest counts them: `counts.branches_kept` and `counts.branches_dropped`, with one loss line
  when any is dropped.
- Without `--all-branches` nothing changes: the records of an abandoned branch are
  `dropped_off_branch`.
- `--compaction native` and `summary` do not go with branches: native writes none (each is counted
  in `branches_dropped`); summary refuses the flag.

### A fork

A fork (a session copied from another: Claude Code `/branch`, Codex fork, OpenCode fork, Pi `/fork`)
is a session of its own:

- `list` shows its origin (`parent`, `kind: fork`).
- A hop writes a self-contained copy, and the manifest names the origin (`source.parent`,
  `source.parent_kind`).
- The fork is linked to its origin's copy when the origin was hopped into the same destination store
  first (the [hop registry](moving-sessions.md#the-hop-registry)):

| destination | link written |
|---|---|
| Claude Code | `forkedFrom: {sessionId, messageUuid}` on every row the fork shares with the origin's copy, naming that copy and its row, as `/branch` writes it |
| Pi | the header's `parentSession`: the origin copy's file, as `/fork` writes it |
| Codex, OpenCode, Hermes, DeepSeek Harness, Antigravity CLI | none yet: the manifest names the origin |

The shared rows are found by content: the blocks of the fork's plan that are the same, from the
first, as those of the origin's copy. `manifest.dest.parent` names the copy linked to. A fork whose
origin was not hopped there (or was hopped after it) is not linked, and `losses` says so. A written
session is never changed later to add a link.

## Subagents and what they reported

*The agent started subagents (Claude Code `Agent`, Codex `spawn_agent`, OpenCode `subagent`).* A hop
carries the session itself: its spawn calls travel as text, and each report the parent's model
received travels where it was received. A call's result stays its result; a report that arrived on
its own is a user turn:

| harness | the report in the parent |
|---|---|
| Claude Code | the `Agent` call's result (a foreground subagent); the `<task-notification>` that announces a background one, a plain row or an `attachment` row |
| Codex | an `agent_message` with readable text; an encrypted one is counted (`dropped_subagent_messages`) |
| OpenCode | the `synthetic` message with `metadata.source: "subagent"` |

- A report on an abandoned branch (a rewind) is left behind with that branch and counted in
  `dropped_off_branch`.
- A subagent's own transcript is a session of its own: `list --children` finds it, `dump` and `hop`
  take it by its id ([Subagent sessions](finding-sessions.md#subagent-sessions)).
- The desktop app does not resume a Claude Code subagent: Claude Code resumes sessions, not their
  subagents; the app names the parent to resume instead.

### Carry the subagent sessions

`--children` carries every readable subagent session of the session, at any depth, for every source
whose listing names subagent sessions ([which ones](finding-sessions.md#subagent-sessions)). Without
it nothing changes. The desktop app's hop dialog has it as Subagents (carry or leave), offered when
the session has subagent sessions ([desktop guide](../desktop.md)).

| | |
|---|---|
| `dump --children` | the document gets `children`: one full document per child, nested as the children hang (a child's own children sit in its `children`). A child that could not be read is named in `children_lost`, one `<id>: <reason>` each |
| `hop --children` | the session is written first, then each child as a session of its own, parents before children, in the order their spawn calls came in the parent; a child whose spawn call is unknown comes after those known |
| `write --children` | writes the document's `children` too, as `hop` does; each `children_lost` entry becomes a `child <id>: <reason>` loss. Without the flag, `write` imports the session alone and says so on stderr: `the document holds <n> subagent session(s); write imports the session alone (write --children writes them)`, `<n>` counting the children of children too |

`--children` cannot go with `--from-file` (exit 1): children are found in the store.

```powershell
mukade hop claude_code YOUR_CLAUDE_SESSION_ID opencode --children --cwd 'C:\work\my-project' --project-id YOUR_PROJECT --model-provider YOUR_PROVIDER
mukade dump codex YOUR_CODEX_THREAD_ID --children --output C:\work\session.json
mukade write claude_code C:\work\session.json --children --cwd 'C:\work\my-project'
```

What `hop --children` (and `write --children`) writes, per destination:

| destination | each child is | link to the parent |
|---|---|---|
| OpenCode | an imported session | `info.parentID`: the parent is imported first |
| Claude Code | `subagents/agent-<agentId>.jsonl` and its `.meta.json` in the folder of the parent's id; layout and fields: "Writing subagent sessions" in [How mukade reads it](../harnesses/claude-code.md#how-mukade-reads-it) (Claude Code page) | the folder; its id is `<parent-id>.<agentId>`, the id `list --children` shows |
| Codex | a rollout of its own | none: Codex records no link a writer can make; the manifest is the only record |
| Pi | a session file of its own | none: Pi's `parentSession` means fork, not spawner |
| Hermes | an import of its own, each taking as long as the session's ([Hermes Agent](harnesses/hermes-agent.md#notes)) | none: the import has no field for a spawner |
| DeepSeek Harness | a log of its own | none |
| Antigravity CLI | a conversation of its own | none |

Rules:

- **Same pipeline, same options.** A child is read, planned and written like the session:
  `--reasoning`, `--without-tools`, `--tool-map`, the destination facts.
- **The session's alone.** `--dest-id`, `--dest-path`, `--metadata-file`, `--resume-prompt` and
  `--expect-sha256` apply to the session only. A child gets a new id every run, so a repeated hop
  writes its children again (a new copy of the session takes new copies of its children; the
  session's notice names the earlier copy).
- **Compaction.** `--compaction native` applies to each child (it is deterministic); `portable` and
  `summary` are the session's alone, and a child travels whole (`compaction: "none"` in its entry).
- **The session names its children.** A spawn call written as text gets one more line, `→ <id>`:
  the destination session of the child it started. A call written as a tool call of the destination
  (`--tool-map`) names it through Claude Code's `toolUseId` instead.
- **A child that cannot be read** (a Codex thread whose rollout is gone, a Claude child that
  continues a sibling's transcript) is a `child <id>: <reason>` line in `losses`; the hop goes on.
- **A Claude Code subagent with no transcript** (its `agent-<agentId>.meta.json` alone) is named,
  not carried: `child <parent-id>.<agentId>: its transcript is not on disk: only agent-<agentId>.meta.json is`
  in `losses`, and the same in `children_lost` of `dump --children`; the hop goes on.
- **A child that cannot be written** stops the children there: the session stays written, that child
  is the line `child <id>: not written: <error>`, the later children are lost lines
  (`child <id>: not written, an earlier child failed`), the receipt is printed, `--manifest` is saved
  and the exit code is 5. A child whose write has an unknown outcome (an import the destination
  did not finish in time) may be in the destination: its line is `child <id>: may be written, check
  the destination: write outcome unknown for session <dest-id> …`, and the error begins `a subagent
  session may be written, check the destination:`. Look for `<dest-id>` there before hopping again.
- **A child that inherits context** (a Claude `fork` agent, a Codex thread forked from its parent) is
  written with what its own file holds; its entry has `inherits_context: true`.
- **A child's own losses** are lines of the session's `losses`, prefixed `child <id>: `.

`manifest.children`, one entry per child written:

| key | holds |
|---|---|
| `source_id` | the child's id in the source |
| `dest_id`, `dest_path` | its id and file (or database) in the destination |
| `link` | `native` (OpenCode, Claude Code) or `none` (Codex, Pi, Hermes, DeepSeek Harness, Antigravity CLI) |
| `depth` | 1 for a child of the session, 2 for a child of a child, … |
| `compaction` | how it was written: `none` or `native` |
| `inherits_context` | `true` when the child starts from its parent's conversation, which its file does not hold; absent otherwise |

The receipt on stdout is unchanged. One line per child goes to stderr:
`child <source id> -> <destination id> (linked to its parent)`, or
`(not linked: the destination has no link)`.

## Leave out tool calls

`--without-tools` on `hop`, `write` or `document` omits the historical calls and their results. The
manifest records `options.without_tools`, `counts.tools_omitted` and the loss
`tool calls and their results omitted by request (<n>)`. `dump` and `list` do not take it (exit 1).

```powershell
mukade hop codex YOUR_CODEX_THREAD_ID claude_code --cwd 'C:\work\my-project' --without-tools
```

## Tool calls and reasoning: what is converted, and when

A `dump` document keeps every tool call and reasoning block as the source holds them; they are
converted when a session is written (`write`, `hop`, `document`).

**Tool calls** are translated to the destination's own tool by the rules of
[`tool-conversion-tables.md`](../tool-conversion-tables.md). One with no equivalent travels as text,
with its arguments, and is counted (`tools_text_form`, with the loss line
`tool calls written as text, not translated (<n>, <tool names>)`).

**Shell calls** keep their dialect: the command is never rewritten (`src/tools.rs`
`other_dialect()`).

- Toward Codex, OpenCode, Pi and DeepSeek Harness a shell call is translated only when the
  destination runs a shell of its dialect: the one `--dest-shell` names (`bash`, `sh`, `zsh`, `dash`,
  `ksh` or `posix` for POSIX, `powershell` or `pwsh` for PowerShell, or a path to one of them), else
  the one the destination's own configuration or platform names for the project the session is filed
  under ([per destination](../tool-conversion-tables.md#41-shell)).
- `--dest-shell none` names no dialect: every such call travels as text. Another name is refused
  (exit 1).
- DeepSeek Harness offers one shell, its platform's: `pwsh` on Windows, `bash` elsewhere. A
  `--dest-shell` that names the other dialect keeps every shell call as text; it cannot make the
  other dialect's calls translate. A dsh shell call also needs a description, or it travels as text.
- Toward Hermes no call is translated: its import keeps no tool call, so every call travels as text
  with its arguments and its result.
- Toward Antigravity CLI no call is translated either: tool calls travel into it as text.
- Toward Claude Code a POSIX call becomes `Bash`, a PowerShell call `PowerShell` where the
  installation runs that tool ([how mukade tells](../harnesses/claude-code.md#the-powershell-tool)),
  else text. That is the offered set, not a dialect: `--dest-shell` does not change it, `none`
  included.

```powershell
# the Codex session ran PowerShell and the Pi destination runs it too: its shell calls stay calls
mukade hop codex YOUR_CODEX_THREAD_ID pi --cwd 'C:\work\my-project' --dest-shell pwsh
```

**Reasoning (chain of thought) is not converted**, because it cannot be. A block has visible text
and an opaque part (a signature over the text, or a provider-encrypted payload) that only the
protocol that produced it can read back, and mukade never edits or makes one up. `--reasoning`
decides what happens to each block:

| `--reasoning` | what happens |
|---|---|
| `drop_foreign` (default) | kept **natively** when the destination speaks the same protocol and its format has a place for the opaque part; otherwise dropped and counted (`reasoning_dropped`), with the reason in `losses`. A block with no opaque part has nothing to replay and is dropped too |
| `as_text` | written as visible text before the answer it led to, labelled `[earlier reasoning, not replayable]`: the destination's model can read it, but it is no longer reasoning to its provider; counted (`reasoning_as_text`). A block with no visible text (encrypted only) is dropped |
| `drop` | never carried |

An unknown mode is refused (`unknown --reasoning <mode> (drop_foreign, as_text, drop)`, exit 1).

Where the opaque part fits (`src/policy.rs` `payload_fits()`):

| destination | takes |
|---|---|
| Claude Code | a signature (`thinking`) or an encrypted payload (`redacted_thinking`) |
| Codex | an encrypted payload only |
| Pi | a signature, or an Anthropic encrypted payload, written as a `redacted: true` thinking block |
| OpenCode | either |
| Hermes, DeepSeek Harness, Antigravity CLI | nothing: every reasoning block is dropped, its text too (DeepSeek Harness included), unless `--reasoning as_text` writes that text as labelled visible text; a signature or encrypted payload never travels |

Claude Code, Codex and Pi keep the payload alone: one that came inside a Chat reasoning envelope (an
OpenAI Chat provider, or an Anthropic one with more than one detail) has no place there. OpenCode
keeps the envelope, when the destination's provider (`--model-provider`) reads it.

**OpenCode, Pi, Hermes, DeepSeek Harness and Antigravity CLI** speak whatever provider they are
configured with, so their protocol is unknown and **by default every reasoning block toward them is
dropped**. Toward OpenCode or Pi, name the protocol to keep blocks of the same protocol:

```powershell
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --dest-protocol anthropic-messages
```

- `--dest-protocol` is `anthropic-messages`, `openai-responses` or `openai-chat` (also accepted:
  `anthropic`, `claude`; `openai`, `responses`, `codex`; `chat`, `chat-completions`,
  `openai-completions`), in any letter case. Without it, Claude Code is `anthropic-messages` and
  Codex `openai-responses`.
- Another value is refused before anything is read (exit 1,
  `unknown --dest-protocol <p> (anthropic-messages, openai-responses, openai-chat)`).
- Toward Hermes, DeepSeek Harness and Antigravity CLI naming a protocol keeps nothing: their format
  has no place for the opaque part. The loss line says so,
  `the destination's format has no place for its payload`, with or without `--dest-protocol`;
  `made by another provider protocol` when the protocol named is not the block's.
- Name the protocol the destination's provider really uses: mukade takes it on trust. The strict
  check refuses a block of one protocol carried into another (exit 4) but compares against this
  value, so it cannot tell that the value itself is wrong.

Why a block was dropped, as the loss line `reasoning dropped: <reason> (<n>)` says it:

| reason | means |
|---|---|
| `the destination's provider protocol is not known; name it with --dest-protocol` | OpenCode or Pi without `--dest-protocol` |
| `made by another provider protocol` | the block's protocol is not the destination's |
| `the destination's format has no place for its payload` | the protocols match, but the format keeps no such payload; toward Hermes, DeepSeek Harness and Antigravity CLI, also when no protocol is named |
| `no signature or encrypted payload to replay it with` | the block has visible text alone |
| `not carried, as --reasoning drop asks` | `--reasoning drop` |
| `encrypted only, no visible text to write as text` | `--reasoning as_text` on an encrypted-only block |

With `--reasoning as_text` the loss line is
`reasoning written as labelled text, no longer replayable by a provider (<n>)`.

## See also

- [Moving a session](moving-sessions.md): `write`, `hop`, `document`, and reading the receipt and the manifest these options fill.
- [Finding and reading sessions](finding-sessions.md): `list --children`, `dump`, and a session of any size.
- [Commands and options](commands.md): every option in one table.
- [Harnesses](harnesses/README.md): what each harness keeps, one page per harness.
- [Stores, executables and files](configuration.md): where `intent-prompts` lives.
- [Exit codes and troubleshooting](troubleshooting.md): what a refusal means.
- [Tool conversion tables](../tool-conversion-tables.md): how each tool call is translated.
