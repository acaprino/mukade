# Moving a session

Continue a session in another harness (`hop`), carry it as a file to another machine or person
(`dump` there, `write` here), or build OpenCode's import document without writing anything
(`document`). Read this page before your first hop, and come back to
[Reading the receipt and the manifest](#reading-the-receipt-and-the-manifest) to know what a hop lost.

## Examples

```powershell
# Point both harnesses at their stores, then continue a Claude Code session in Codex CLI
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
$env:CODEX_HOME        = Join-Path $HOME '.codex'
mukade hop claude_code YOUR_CLAUDE_SESSION_ID codex --cwd 'C:\work\my-project'

# Rehearse: the same session into an empty scratch Pi store, the manifest saved beside it
$env:PI_CODING_AGENT_DIR = 'C:\work\rehearsal\pi'
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --manifest C:\work\rehearsal\manifest.json

# Another machine: export the session to a file on machine A...
mukade dump claude_code YOUR_CLAUDE_SESSION_ID --output C:\work\session.json
# ...and import it on machine B as a new Codex session (CODEX_HOME set there)
mukade write codex C:\work\session.json --cwd 'D:\work\my-project'

# OpenCode's import document for a session, printed with a report: nothing is written
mukade document opencode claude_code YOUR_CLAUDE_SESSION_ID --project-id YOUR_OPENCODE_PROJECT_ID --model-provider YOUR_PROVIDER --model YOUR_MODEL

# Which exact file a hop carried (a Claude Code, Codex, Pi or DeepSeek Harness source): hash the
# source file (the location its list row shows) and compare with the manifest's source.content_sha256
Get-FileHash -Algorithm SHA256 'C:\path\to\the\source\session.jsonl'
```

On macOS or Linux the fingerprint is:

```sh
sha256sum /path/to/the/source/session.jsonl    # compare with the manifest's source.content_sha256
```

## `mukade hop`

Reads the source and writes the destination in one process: `dump` and `write` without the file.
The destination session is **new**; the source is never touched. The one exception is a
`--compaction summary` of an OpenCode source: OpenCode summarizes in a fork of the session, and a
fork mukade could not delete stays in its store, named by a line of the receipt's `losses`
([A leftover fork](what-travels.md#summary-the-sources-own-model-writes-one)).

1. Set **both** harnesses' store variables ([Stores and executables](configuration.md#stores-and-executables)).
   Every harness but OpenCode needs one, even for a standard installation. An unset or empty
   variable is no store, and the hop is refused:
   - an unset source: `not found: CLAUDE_CONFIG_DIR is not set: no Claude Code store to read` (exit 2);
   - an unset destination: `not found: PI_CODING_AGENT_DIR is not set: nowhere to write the Pi
     session` (exit 2).

   OpenCode with no `OPENCODE_DB` uses the store its own configuration names (`list`, `overview`,
   `work` and `handoff` still need the variable or `--root`).
2. Find the ID: `mukade list <src-harness>` ([Finding and reading sessions](finding-sessions.md#mukade-list)).
3. Run `mukade hop <src-harness> <session-id> <dst-harness> --cwd <project>`. `--cwd` names the
   destination's project folder; without it mukade uses the source's recorded one, when present.
4. Read the receipt ([Reading the receipt and the manifest](#reading-the-receipt-and-the-manifest));
   open the session with its `resume` command, with the destination's store variable still set.

Any source works with any destination:

```powershell
mukade hop claude_code YOUR_CLAUDE_SESSION_ID codex --cwd 'C:\work\my-project'
mukade hop pi YOUR_PI_SESSION_ID opencode --cwd 'C:\work\my-project' --project-id YOUR_PROJECT --model-provider YOUR_PROVIDER --model YOUR_MODEL
```

The only exception: Antigravity IDE and VS Code Copilot are sources only. A hop or a `write` into
them is refused before anything is read (`unsupported: antigravity_ide is a source only: mukade does
not write its sessions`, exit 2).

- Tool calls are translated to what the destination offers; one it cannot express travels as text and
  is counted (`tools_text_form`; [Tool calls and reasoning](what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when)).
- `--resume-prompt 'continue'` also runs the destination once and keeps its reply in the receipt
  (`resume_output`). That runs the destination harness, which may make a model or API call; without
  the option mukade only writes the session and gives you the command
  ([Resume](configuration.md#resume)).
- `--root` selects the **source**, even when both ends are the same harness; the destination takes its
  variable or `--dest-root`, a store or an installation folder
  ([`--dest-root`](configuration.md#--dest-root-a-hop-into-a-named-installation)).
- With `--from-file <file>` the source is that file. A word must still stand in the `<session-id>`
  position, and any word does: `mukade hop claude_code x pi --from-file <file>`. Without it the
  destination is missing (`hop needs a destination harness`, exit 1).
- `--children` also writes the session's subagent sessions
  ([Carry the subagent sessions](what-travels.md#carry-the-subagent-sessions)).
- A hop is repeatable: each run writes another new session and changes nothing else. When the same,
  unchanged session was already written into the same store, mukade says so on stderr
  ([The hop registry](#the-hop-registry)). A hop that reserves its ID with `--dest-id` is not
  repeatable: an ID the destination's store already holds is refused before anything is written
  (exit 2, `unsupported: Codex already has a session <id> (<where>): --dest-id must name an id its store does not hold`;
  [Retrying safely](automation.md#host-and-automation-options)).
- What travels, and in how much space, is chosen with `--compaction`, `--intent`, `--interrupted`,
  `--all-branches` and `--without-tools`: [Choose what travels](what-travels.md). Every option `hop`
  takes is in [Commands and options](commands.md).

### Rehearse first

Point the **destination's** store variable at an empty scratch folder to see what a hop would do.
Nothing is written to the real destination store.

1. Set the source's real store and a scratch destination:

   ```powershell
   $env:CLAUDE_CONFIG_DIR   = Join-Path $HOME '.claude'      # the real source
   $env:PI_CODING_AGENT_DIR = 'C:\work\rehearsal\pi'         # an empty scratch destination
   mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project' --manifest C:\work\rehearsal\manifest.json
   ```

   `--dest-root 'C:\work\rehearsal\pi'` does the same without changing the variable: an empty folder
   is still used as the store of the harness named.

2. Read the manifest ([Reading the receipt and the manifest](#reading-the-receipt-and-the-manifest));
   when it is right, set the variable to the real store and run it again.

A rehearsal writes the session into the scratch folder only. Mukade's own data folder still gets
the hop's [registry](#the-hop-registry) record, kept under the scratch store, so the real hop that
follows is not taken for a repeat of it. `MUKADE_REGISTRY=off` keeps no record at all.

## `mukade write`

Imports a document as a **new** session of a harness (**import**; the desktop app's Import). The
document is one `mukade dump` made, on this machine or another.

1. Set the **destination's** store variable. The destination needs its own configuration and
   credentials: mukade does not transfer them.
2. Run `mukade write <harness> <document.json> --cwd <project>`. The harness is always required: a
   destination store can legitimately be empty, so there is nothing to infer it from.
3. Read the receipt ([Reading the receipt and the manifest](#reading-the-receipt-and-the-manifest)).

```powershell
$env:CLAUDE_CONFIG_DIR = 'D:\portable\claude\config'
mukade write claude_code 'C:\work\session.json' --cwd 'C:\work\my-project' --claude-exe 'D:\portable\claude\bin\claude.exe'
```

- `--root` names the destination store; the executable kept beside it imports into it. `write` does
  not take `--dest-root` (exit 1: `--dest-root is supported only by hop: it names the destination's
  installation`).
- It takes `--without-tools`, `--interrupted drop` and the destination options like `hop`. It refuses
  `--compaction`, `--intent` and `--all-branches`, which `dump` chooses (exit 1), and imports the
  summary and the branches a document already holds. `--expect-sha256` is `hop`'s alone (exit 1).
- A document saved with a UTF-8 byte-order mark is accepted.
- A clipped document (`dump --clip`) is refused: `unsupported: <path>: this is a clipped document
  (dump --clip): use a full export to import the session` (exit 2). Clipping is for showing and
  searching ([A session of any size](finding-sessions.md#a-session-of-any-size)).
- With `--children` it writes the document's subagent sessions too (the `children` list `dump --children`
  made), each after the session, with the same links and `manifest.children` as `hop --children`
  ([Subagents](what-travels.md#subagents-and-what-they-reported)). A child `dump` could not read
  (`children_lost`), or a child document that cannot be read, is a line in `losses`, and so is each
  child below it. Without the flag the session is imported alone and `write` says so on stderr:
  `the document holds <n> subagent session(s); write imports the session alone (write --children writes them)`,
  where `<n>` counts every one `--children` would write, the children of children included.

### Move a session to another machine

1. Machine A: `mukade dump claude_code YOUR_CLAUDE_SESSION_ID --output C:\work\session.json`.
2. Move the file.
3. Machine B: set the destination's store variable (`$env:CODEX_HOME = 'D:\codex\home'`), then
   `mukade write codex C:\work\session.json --cwd 'D:\work\my-project'`.

The same file can go to another person: the document holds the conversation in full, so protect it
like the session. What the document can carry (a summary, every branch, the subagent sessions) is
chosen on machine A with `dump`'s options ([Choose what travels](what-travels.md)).

## `mukade document`

Builds the OpenCode import document for a session and prints it with a report. **Nothing is
written.** OpenCode is the only destination it supports.

1. Set the source's store variable (or use `--from-file`).
2. Run `mukade document opencode <src-harness> <session-id>` with the OpenCode facts
   (`--project-id`, `--model-provider`, `--model`) and `--cwd` when the source records none.
3. Read the JSON: `document`, `native_compaction` (or `null`), `turns`, `interrupted_last_turn`,
   `counts` (`messages_in`, `messages_out`, `tools_translated`, `tools_text_form`, `tools_omitted`)
   and `losses`.

```powershell
mukade document opencode claude_code YOUR_CLAUDE_SESSION_ID --project-id YOUR_OPENCODE_PROJECT_ID --model-provider YOUR_PROVIDER --model YOUR_MODEL --interrupted drop
```

- It needs a working directory (else `a working directory is required`) and one complete turn at
  least (else `noCompleteTurn`); the plan is held to the provider rules first, and a violating
  document is refused (`the document would violate the provider contract: …`). Each exits 1.
- OpenCode's format needs a complete model reference: a model and its provider. `--model` and
  `--model-provider` win; without them mukade takes the model OpenCode's own configuration names
  ([Model and provider](configuration.md#--dest-root-a-hop-into-a-named-installation)), else the
  source's first model and its provider. With none of these, a source that records no provider (a
  Claude Code session records none) is refused (exit 1):
  ``OpenCode needs the destination's provider id (`--model-provider`): its interchange format refuses a model reference without one``.
- Without `--project-id` the project of the working directory is asked from the OpenCode
  executable, and the answer is kept in mukade's cache
  ([what makes it fast](troubleshooting.md#what-makes-it-fast-and-what-you-can-do)). Without an
  answer the document is refused (exit 1):
  `` OpenCode needs the destination's project id (`--project-id`): its interchange format refuses a document without `info.projectID` ``.
- The session ID is `ses_preview` unless `--dest-id` gives one.
- It also takes `--root` (the source's store), `--from-file`, `--all-branches`, `--without-tools`,
  `--interrupted`, `--reasoning`, `--dest-protocol`, `--dest-shell`, `--tool-map`, `--dest-agent`
  and `--metadata-file` ([Commands and options](commands.md)). It writes nothing, so it refuses
  `--output`, `--manifest`, `--resume-prompt`, `--dest-path` and `--dest-version` (exit 1).
- `--compaction native` is the one compaction it takes, with `--context-window`,
  `--max-output-tokens` and `--text-token-factor`; any other `--compaction`, `none` included, is
  refused (exit 1, `document takes --compaction native only: --compaction none, portable and summary are supported only by dump and hop`).
  `native_compaction` then reports `keep_id`, `summary_chars`, `estimated_tokens`,
  `projected_tokens`, `summarized_messages`, `summarized_user_messages`, `budget`, `context_window`
  and `fits`; an example is in [`native`](what-travels.md#native-keep-everything-add-a-native-boundary).

## Reading the receipt and the manifest

`hop` and `write` print one JSON object, the receipt. This one is a real run: the Claude Code fixture
hopped into Pi with `--compaction portable` (long paths shortened):

```json
{
  "id": "a7b29d83-3e83-4c9a-87fd-b136eba01dfa",
  "location": "<PI_CODING_AGENT_DIR>/sessions/--…--/2026-10-28T16-00-00-000Z_<id>.jsonl",
  "resume": ["pi", "-p", "--session", "<that file>"],
  "manifest": {
    "source": { "harness": "claude_code", "version": "2.1.311",
                "session_id": "c45db7bc-…", "content_sha256": "df8f8f84d7fd3d21…" },
    "dest":   { "harness": "pi", "version": "1.2.0", "session_id": "a7b29d83-…", "location": "…" },
    "library": { "name": "mukade", "version": "…", "reader": "claude_code@2.1.311", "writer": "pi@1.2.0" },
    "options": { "compaction": "portable", "summary": null, "reasoning": "drop_foreign", "resume_prompt": false,
                 "without_tools": false, "interrupted": "keep" },
    "counts": { "messages_in": 5, "messages_out": 5, "tool_calls": 0, "tools_text_form": 0,
                "reasoning_dropped": 0, "dropped_off_branch": 0, "dropped_interrupted_steps": 0, … },
    "losses": [
      "interrupted_last_turn",
      "the source's compaction summary travels as one user message",
      "the source's own compaction is in the session (kept 49 entries after the boundary, from 5237bfb4-…)"
    ],
    "strict": { "checked": true, "violations": [] }
  },
  "resume_output": null
}
```

`id`, `location`, `resume` and `resume_output` are the receipt's own keys; the others are keys of
its `manifest`.

Give `--manifest` a separate file. Mukade rejects paths that alias the input, the destination
file or the selected session database and its sidecars. You can reuse an empty file or a previous
Mukade manifest. Mukade checks generated session paths again after the write. If it finds a
collision then, the session is kept and exit 5 returns the receipt so you can save the manifest
elsewhere.

| field | what it tells you |
|---|---|
| `id`, `location`, `resume` | the new session's ID, where it was written, and the destination's command to continue it (keep its store variable set when you run it by hand) |
| `resume_output` | the destination's reply, when you passed `--resume-prompt` |
| `source`, `dest` | the two harnesses, their versions, the session IDs and the written file. `dest.version` is asked from the destination's executable or given with `--dest-version`; it is `null` when no executable answered (Codex refuses to write without one: [Codex CLI](harnesses/codex.md)). A fork also has `source.parent` and `source.parent_kind`, and `dest.parent` when it was linked to its origin's copy ([forks](what-travels.md#a-fork)) |
| `library` | the mukade that wrote it: its version, and the reader and the writer as `<harness>@<version>` (the writer's version is the destination's, when known) |
| `options` | what was asked: compaction, summary, reasoning, resume prompt, `--without-tools`, `--interrupted` |
| `counts` | every kind of loss as a number (all of them: [spec §6.3](../session-interchange-spec.md#63-manifest-written-with-every-hop)); every number above zero also has a line in `losses` |
| `strict` | the plan was held against the rules a provider API enforces (every tool call answered once, IDs in the allowed pattern, …) **before** writing; a plan that would be refused is not written (exit 4) |
| `source.content_sha256` | the source's fingerprint: the SHA-256 of the **source file's own bytes** for Claude Code, Codex, Pi and DeepSeek Harness (a Codex thread over several files: of the bytes read from all of them, in order); for OpenCode the SHA-256 of its export, for Hermes (read from `state.db`; a `--from-file` export: the file's bytes), Antigravity CLI, Antigravity IDE and VS Code Copilot a hash of the records mukade read |
| `children` | only with `--children` (`hop` or `write`): one entry per subagent session written ([Carry the subagent sessions](what-travels.md#carry-the-subagent-sessions)) |
| `earlier` | only when the same, unchanged session was written into the same store before and that copy is still there: its `dest_id`, `location` and `time` ([The hop registry](#the-hop-registry)) |
| `registry` | only when the hop registry could not be written: `registry.error` says why ([The hop registry](#the-hop-registry)) |

### Audit the loss

1. Save the manifest with `--manifest <file>` (the receipt prints it anyway).
2. Read `counts` and `losses`: what was dropped, rewritten, or written as text.
3. For a Claude Code, Codex, Pi or DeepSeek Harness source, compare `source.content_sha256` with
   `Get-FileHash -Algorithm SHA256 <file>` (or `sha256sum <file>`) to know which exact file was
   carried; `<file>` is the source session's file, the `location` of its `mukade list` row.

### What the `losses` lines mean

| line | what happened |
|---|---|
| `interrupted_last_turn` | the source ended on a turn it never finished (the harness was killed, or the turn was interrupted). With no reply at all it travels as a user message alone; what the agent had done before the interruption travels too, unless `--interrupted drop`. Normal |
| `steps of interrupted turns omitted by request, with their tool results (n)` | `--interrupted drop`: the work of the turns the source never finished was left out; their prompts travelled ([interrupted turns](what-travels.md#a-session-with-interrupted-turns)) |
| `tool calls and their results omitted by request (n)` | `--without-tools` |
| `reasoning dropped: <reason> (n)` | thinking is replayed only to a provider of the same protocol whose format can hold its signature or encrypted payload; otherwise one line per reason: *the destination's provider protocol is not known; name it with --dest-protocol*, *made by another provider protocol*, *no signature or encrypted payload to replay it with*, *the destination's format has no place for its payload*, *not carried, as --reasoning drop asks*, *encrypted only, no visible text to write as text* ([what each reason means, and toward which harnesses](what-travels.md#tool-calls-and-reasoning-what-is-converted-and-when)). `--reasoning as_text` keeps it as labelled text instead |
| `reasoning written as labelled text, no longer replayable by a provider (n)` | `--reasoning as_text`: the destination's model can read it, its provider cannot replay it |
| `tool calls written as text, not translated (n, Tool, …)` | the destination has no equivalent tool, or an argument had no counterpart; the call and its result travel as text. Nothing is invented |
| `unanswered tool calls carried as text (n)` | the source never recorded a result for a call (a killed tool); a provider refuses a call without its result, so it travels as text |
| `orphan tool results dropped (n)` · `duplicate tool results dropped, the first answer kept (n)` | a result with no call, or a second answer to one call; a provider would refuse either |
| `tool call ids rewritten to the destination's id pattern (n)` | Anthropic accepts only `[a-zA-Z0-9_-]` IDs; the call and its result were rewritten together |
| `records of an abandoned branch (a rewind or an edited prompt) left behind (n)` | a rewind, an edited prompt, or the earlier file of a Codex paginated thread: only the resumed branch travelled. `--all-branches` carries them as branches (Claude Code, Codex, Pi sources) |
| `branches of the source not written: … (n)` | `--all-branches`: the destination keeps one conversation, cannot place a branch, would refuse it, or would resume it instead of the active path ([rewound or branched](what-travels.md#a-session-that-was-rewound-or-branched)) |
| `rows whose parent the source file does not hold, read after the row before them (n)` | a Claude Code row of the resumed path names a parent no row of the file holds; it was read after the nearest earlier row ([Claude Code page](../harnesses/claude-code.md#how-mukade-reads-it)) |
| `messages between a subagent and its parent with no readable text (encrypted by the source), not carried (n)` | Codex keeps most `agent_message` rows encrypted: no text to write. The readable ones travel as user turns |
| `compaction summaries with no readable text (encrypted by the source's provider), not carried (n)` | Codex 0.165 keeps its compaction summary encrypted: no text to write, so it is left out rather than written as an empty message. The history before and after it travels |
| `an unfinished last line of the source left unread (n)` | a hard kill cut the last line mid-write; the rest of the session was read |
| `steps the source aborted or that failed, written as ordinary replies (n)` | the destination cannot mark a step as aborted (Pi can, and does). To leave them out, use `--interrupted drop` |
| `empty steps dropped (n)` · `user attachments dropped (n)` · `structured tool-result blocks flattened to text (n)` | content the destination cannot hold (a PDF, an image toward a text-only result) is counted, never silently dropped. Images are rewritten into each harness's own shape |
| `the source's compaction summary travels as one user message` | the source's own compaction summary travelled as one user message: `--compaction portable`, or a source that compacted itself hopped with `none` or `native` |
| `the source's own compaction is in the session (kept n entries after the boundary, from <id>)` | a fact, not a loss: the source compacted itself, and its last compaction is part of the session carried; `n` entries follow that boundary, and `<id>` is the entry its retained tail starts from, when the source names it ([Make a long session smaller](what-travels.md#make-a-long-session-smaller)) |
| `the history before <id> (n entries) travelled as a summary written by <harness>'s model` · `the whole history (n entries) travelled as a summary written by <harness>'s model` · `the summarizing run left a fork in the source store: run <command>` | `--compaction summary` or `--intent` ([summary](what-travels.md#summary-the-sources-own-model-writes-one)) |
| `fork of <origin>: …, so the fork is not linked to it` | a fork whose origin's copy is not in this destination store, or shares no block with it ([The hop registry](#the-hop-registry)) |
| `the resume prompt did not complete: …` | the session was written but `--resume-prompt` failed (exit 5): see [troubleshooting](troubleshooting.md#resume-and-interrupted-turns) |
| `child <id>: <reason>` | `--children`: a subagent session was not carried (`<id>` is the source's), or carried with a loss of its own (the child's own line, prefixed); `child <id>: not written, an earlier child failed` after a failed child. See [Carry the subagent sessions](what-travels.md#carry-the-subagent-sessions) |

## The hop registry

Every `hop` and `write` remembers what it wrote, under the session it came from, in
`mukade-data/registry` ([Where its files go](configuration.md#where-its-files-go)). It is what lets a
later hop or write:

1. **link a fork to its origin's copy** in the same destination store
   ([forks](what-travels.md#a-session-that-was-rewound-or-branched)); the manifest's `dest.parent`
   names that copy;
2. **say a session was written before**: when the same, unchanged session (the same fingerprint) is
   hopped or written again into the same destination store and the earlier copy is still there,
   mukade writes a new copy as always and prints on stderr `mukade: this session was already written
   here, unchanged, as <id> (<location>, <time>); this is a new copy`. The manifest names it in
   `earlier`.

- A record is used only while its destination file is still there: a deleted copy is forgotten.
- It is best effort: a registry that cannot be written is a warning on stderr
  (`mukade: the hop registry was not updated (<why>); set MUKADE_REGISTRY=off to turn it off`) and
  `manifest.registry.error`, never a failed hop; in the window it is the receipt's warning. A
  registry file that is not one (cut short, edited by hand) is kept as `source-<hash>.corrupt` beside
  a new one, so it does not stop the registry of that session.
- `MUKADE_REGISTRY=off` (or `0`, `false`) turns it off: nothing is read or written, no fork is linked.
- It holds ids and paths of sessions on this machine, nothing of their content but fingerprints: one
  file per source session, `mukade-data/registry/<source harness>/source-<hash>.json`, at most 32
  records, the oldest dropped first.

## See also

- [Getting started](getting-started.md): a first hop, step by step.
- [Finding and reading sessions](finding-sessions.md): find the ID, read a session, `dump` a session of any size.
- [Choose what travels](what-travels.md): compaction, interrupted turns, branches, subagents, tool calls and reasoning.
- [Work on disk and handoff](work-and-handoff.md): a session whose conversation cannot be read.
- [Commands and options](commands.md): every option of `hop`, `write` and `document`.
- [Stores, executables and files](configuration.md): store variables, `--root` and `--dest-root`, resume, where mukade's files go.
- [Automation and hosts](automation.md): `--expect-sha256`, `--dest-id`, `--dest-path` and safe retries.
- [Exit codes and troubleshooting](troubleshooting.md): what a failed or uncertain write means.
- [Harnesses](harnesses/README.md): what each harness needs as a source or a destination.
