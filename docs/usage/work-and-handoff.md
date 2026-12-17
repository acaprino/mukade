# Work on disk and handoff

Some sessions are listed but their conversation cannot be read here, while the work they did is
still in their folder: a Codex chat hosted by ChatGPT, a Codex thread whose rollout file is gone, or
any session `mukade list` shows with an `unreadable` reason. `mukade work` shows what git knows about
that folder, and `mukade handoff` writes a note on it and starts another harness there. A session
that can be read is better carried whole with [`mukade hop`](moving-sessions.md#mukade-hop).

## Examples

```powershell
# Find the session's whole id (a Codex chat hosted by ChatGPT is listed with an unreadable reason)
$env:CODEX_HOME = Join-Path $HOME '.codex'
mukade list codex | Select-String Daodan

# What git knows about the session's folder: read-only, it never fetches
mukade work codex YOUR_CODEX_THREAD_ID

# The same, as one JSON object for a program
mukade work codex YOUR_CODEX_THREAD_ID --json

# Write the note, print it and the command that starts Claude Code on the folder
mukade handoff codex YOUR_CODEX_THREAD_ID claude_code

# The same, and start Claude Code now in the session's folder
mukade handoff codex YOUR_CODEX_THREAD_ID claude_code --run

# Codex CLI and Antigravity CLI are destinations too (Antigravity's command is agy -i <prompt>)
mukade handoff codex YOUR_CODEX_THREAD_ID antigravity
```

On macOS or Linux the search of the listing is:

```sh
mukade list codex | grep Daodan    # find the session's whole id
```

## `mukade work`

Prints what git knows about the folder of a session, **read-only**, whether or not the session can be
read. It is for the work a session left that exists nowhere else: commits on no remote and paths not
committed. It never reads the conversation, and it takes the id as
[`overview`](finding-sessions.md#mukade-overview) does: the whole id a listing shows.

```powershell
$env:CODEX_HOME = Join-Path $HOME '.codex'
mukade list codex | Select-String Daodan
mukade work codex 6b00c623-2d08-83eb-a3cc-df6dadef8474
```

```text
daodan: branch develop, upstream origin/develop, in sync, 1 uncommitted path
imago: branch develop, upstream origin/develop, clean
stack-analyser: branch feature/stack-detection, no upstream, 133 uncommitted paths
(remote state as of the last fetch)
```

Here the id is that of the Codex chat "Capire lo stack di Daodan", hosted by ChatGPT
([chats hosted by ChatGPT](harnesses/codex.md#chats-hosted-by-chatgpt), [the list output](finding-sessions.md#the-list-output)).
The repositories and counts are those found on the author's machine on 2026-11-21 and the wording is
what `work` prints, not a recorded run.

### Which repositories

- The session's folder, when it is a git repository.
- When the folder is a subfolder of one, that repository (its top level, as
  `git rev-parse --show-toplevel` prints it) and only that one.
- Else each direct child of the folder that is one, by name, and at most the first 20: with more, the
  line `only the first 20 of <N> repositories were read` comes first. A ChatGPT project folder is this
  last case. Nothing deeper is searched.

### What each line says

- **One line per repository**: `<name>: branch <branch>, upstream <upstream>` or `no upstream`, then
  what it says: `in sync` (no commit ahead of its upstream, but uncommitted paths), `N commits ahead`,
  `N commits on no remote`, `N uncommitted paths`, or `clean`. A detached head reads
  `detached at <commit>` (`detached head` before the first commit).
- Another worktree or branch with something to say gets its own line below, indented by two spaces.
- **Commits on no remote** are the commits reachable from the branch and from no remote-tracking ref.
  They are counted without an upstream, so a branch that never had one still shows its work. With an
  upstream the commits ahead of it are shown too (`N commits on no remote` is then added only when
  it is not the same number).
- **Uncommitted paths** are tracked changes and untracked files in a worktree, ignored files left out.

### What it runs

- **It never fetches.** What it says about a remote is as of the last fetch, and the last line says
  so: `(remote state as of the last fetch)`, printed when at least one repository could be read.
- It sets `GIT_OPTIONAL_LOCKS=0` and runs only `git rev-parse --show-toplevel`, `git worktree list`,
  `git status`, `git for-each-ref` and `git rev-list --count`, each with a 10 second deadline: no
  command that changes a repository. The commits ahead of an upstream come from `git for-each-ref`
  itself.
- The folder comes from session data, so git is run with `core.fsmonitor` and `core.untrackedCache`
  off and without `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE` and similar variables of the
  environment.
- This does not make an untrusted folder safe to read: a repository's own filters
  (`filter.<name>.clean`) still run during `git status`, as in any `git status` there.

### When git refuses, or there is nothing to show

- **A repository git refuses** prints `<name>: <what git said>` and the others still print.
- A linked worktree that git cannot read prints `  <worktree>: <what git said>` below its repository,
  with its count taken as 0, and the repository's other worktrees and its branches are kept.
- When there is nothing to show at all, the line is the reason: `<folder> does not exist`,
  `<folder> is not a folder`, `no git repository in <folder>` or `git is not installed`. The command
  still exits 0.
- A session with no folder is refused (exit 2): `unsupported: this session has no folder on this
  machine: there is nothing local to continue from`.

### The JSON form

`--json` prints the same as one JSON object:

| key | holds |
|---|---|
| `folder` | the session's folder |
| `repositories` | one object per repository: `path`; `worktrees`, each with `path`, `branch`, `head`, `uncommitted` and `error`; `branches`, each with `name`, `upstream`, `ahead` and `unpushed`; and `error` |
| `note` | the reason when there is nothing to show, or the `only the first 20 …` line; else `null` |

`work` takes `--json`, `--root` and `--timing` only: `--from-file`, and any other option, is
refused (exit 1: `--from-file is supported only by dump, hop and document`).

## `mukade handoff`

Prepares a note on what a session left in its folder and the command that starts another harness
there, for a session whose conversation cannot be read. It prints the note and the command. With
`--run` it also starts the harness in the folder. It writes no session into any harness, as there is
no history to write: the destination starts a **new** session of its own, with one first prompt that
points at the note.

```powershell
mukade handoff codex 6b00c623-2d08-83eb-a3cc-df6dadef8474 claude_code
```

```text
This continues a session that can no longer be used: "Capire lo stack di Daodan" (Codex CLI, id 6b00c623-2d08-83eb-a3cc-df6dadef8474, last active 2026-11-20T09:15:00.000+00:00).
Its conversation is not available here: hosted by ChatGPT: the conversation is not on this machine; the work it left is in its folder.

Work it left in C:\Users\<you>\Documents\ChatGPT\Daodan:
- daodan: branch develop, upstream origin/develop, in sync, 1 uncommitted path
- imago: branch develop, upstream origin/develop, clean
- stack-analyser: branch feature/stack-detection, no upstream, 133 uncommitted paths
(remote state as of the last fetch)

Start by reading the state of these repositories. Do not push, discard or overwrite anything before asking.

note: C:\tools\mukade\mukade-data\handoffs\codex-6b00c623-2d08-83eb-a3cc-df6dadef8474.md
["claude","Read C:\\tools\\mukade\\mukade-data\\handoffs\\codex-6b00c623-2d08-83eb-a3cc-df6dadef8474.md and continue from it."]
```

The output is the note, a blank line, `note: <path>`, then the command as one JSON array line. Run the
command from the session's folder, or add `--run`. The time and the work are illustrative, as above.

### The note

- **The template** is `handoff-prompts/continue.md` beside the executable. The default is built in
  and written there once, the first time a handoff needs it, so you can edit it: a file that is empty
  is ignored and never overwritten.
- Its tokens are `{title}`, `{harness}`, `{id}`, `{updated}`, `{reason}`, `{folder}` and `{work}`.
  A session with no title gets its id; an unknown time reads `unknown`; a session that can be read
  has the reason `it was not read`.
- **The note file** is `mukade-data/handoffs/<harness>-<id>-<time>-<tag>.md`, where `<harness>` is
  the session's harness, `<id>` its id with anything but letters, digits, `.`, `_` and `-` turned
  into `_`, `<time>` the UTC time of the handoff (`20261216T143000Z`) and `<tag>` six hex digits. It
  is in mukade's data folder ([Where its files go](configuration.md#where-its-files-go)), never in
  the project folder. Each handoff writes a note of its own, whole or not at all, so two handoffs of
  one session (to two destinations, or with two notes) never read each other's.
- The note is saved even when the destination is not started.

### The destinations

The destinations are the harnesses whose catalog entry has `interactive_start`
([catalog](../reference/harness-catalog.md#what-an-entry-holds)). Another harness is added when its
way of starting with a prompt has been seen to work.

| destination | the command it prints | where the form comes from |
|---|---|---|
| `claude_code` | `["claude", "<prompt>"]` | Claude Code's own help text (`claude [prompt]`, 2.1.330) |
| `codex` | `["codex", "<prompt>"]` | Codex CLI's own help text (`codex [PROMPT]`, 0.167) |
| `antigravity` | `["agy", "-i", "<prompt>"]` | seen live with agy 1.5.20: it took the prompt, also in a real terminal, where the conversation records the folder and agy adds that folder to its trusted folders ([record](../verification/2026-11-29-agy-chat-live.md#the-handoff-command)) |

The destination's executable is resolved as for a hop: its flag (`--claude-exe`, `--codex-exe`,
`--agy-exe`), then its variable (`MUKADE_CLAUDE_EXE`, `MUKADE_CODEX_EXE`, `MUKADE_AGY_EXE`), `PATH`,
the catalog's locations, and last the plain command name
([Executables](configuration.md#executables)). The command names the path it resolved.

**The prompt is one line**, `Read <path> and continue from it.`, because a multi-line argument does
not survive `wt new-tab` and the `.cmd` launchers.

### `--run`

`--run` starts the command in the session's folder with this terminal's input and output, waits, and
exits with its status. The folder must exist (`not found: <folder> does not exist`, exit 2); that is
checked before the note is written. Without `--run` nothing is started.

### Refusals

Refusals exit 2 and are printed with the prefix the command line uses for them:

| refusal | message |
|---|---|
| a session with no folder | `unsupported: this session has no folder on this machine: there is nothing local to continue from`, as for `work` |
| a destination that cannot be started this way | `unsupported: pi cannot be started with a first prompt yet (verified: claude_code, codex, antigravity)` |
| no data folder | `unsupported: no data folder for the note: set MUKADE_DATA_DIR to an absolute folder` |
| a session that is not there | `not found: …` |

- A destination name that is no harness at all exits 1, as `hop` does:
  `unknown harness "codx" (claude_code, codex, …)`.
- The destination is checked first, so a refused one writes nothing.
- It does not take `--from-file` (exit 1: `--from-file is supported only by dump, hop and
  document`), nor the executable flag of another harness than its destination
  (`--claude-exe is not used here: this handoff starts only codex`, exit 1).
- A `MUKADE_DATA_DIR` that is empty or not absolute is refused before any command runs (exit 1:
  `MUKADE_DATA_DIR must be absolute`), so the "no data folder" refusal above comes only when mukade
  cannot find the folder of its own executable.

More symptoms and fixes: [troubleshooting](troubleshooting.md#work-and-handoff).

### In the desktop app

The desktop app shows the same work as "Work on disk" in a session's details and starts a harness
with "Start in…", with the note editable first ([desktop guide](../desktop.md#work-on-disk-and-start-in)).
It asks through [`mukade serve`](automation.md#mukade-serve) (`work`, `handoff_options`, `handoff`).

## Not verified

- Seen: the command line was run on Windows 11 with the released v0.2.0 against a real hosted chat
  on 2026-11-21: `list`, `work` (its counts agreed with git run by hand), `dump` (refused), and
  `handoff` into Claude Code (note and command printed, note file written, `handoff-prompts\continue.md`
  written beside the executable), Pi (refused) and a misspelled harness (exit 1)
  ([record](../verification/2026-11-21-hosted-chats-live.md)).
- Not seen yet: `handoff --run` starting a harness; the one-line prompt reaching the harness whole
  through Windows Terminal (`wt new-tab -- <exe> <prompt>`), with a data folder whose path has a space
  in it; the Codex CLI destination; the desktop app's "Work on disk" and "Start in…". ADR-0005
  ([hosted chats read locally](../adr/ADR-0005-hosted-chats-read-locally.md)) stays Proposed until
  these are seen.
- Antigravity CLI: `agy -i <prompt>` was seen from the home folder, not from a project folder
  ([record](../verification/2026-11-29-agy-chat-live.md#the-handoff-command)).
- Tests: the library behind the two commands has its own (`work`, the note, the catalog field); on
  the command line `work` has none and `handoff` has one, into Antigravity CLI. CI runs the tests on
  Linux; on Windows it runs only `cargo clippy`. The owner's live check settles the rest.

## See also

- [Finding and reading sessions](finding-sessions.md): `list`, its `unreadable` rows, and `overview`.
- [Moving a session](moving-sessions.md): `hop`, for a session that can be read.
- [Codex CLI](harnesses/codex.md#chats-hosted-by-chatgpt): chats hosted by ChatGPT.
- [Stores, executables and files](configuration.md): executables, `MUKADE_DATA_DIR`, the note and its template.
- [Automation and hosts](automation.md): `mukade serve`, the desktop app's requests.
- [Exit codes and troubleshooting](troubleshooting.md): work and handoff symptoms.
- [Desktop guide](../desktop.md): Work on disk and Start in….
