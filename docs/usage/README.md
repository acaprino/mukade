# Using mukade

Mukade moves a coding-agent session from one harness to another, and the destination continues it
**as one of its own sessions**. This guide shows how to run `mukade` from a shell: start here, pick
your task, and follow the link to the page that explains it.

Mukade reads sessions of nine harnesses: Claude Code, Codex CLI, OpenCode, Pi, Hermes Agent,
DeepSeek Harness, Antigravity CLI, and (as sources only) Antigravity IDE and VS Code Copilot. It
writes sessions into the first seven. The desktop app browses, reads, hops, exports, imports and
resumes sessions in a window: [desktop guide](../desktop.md).

## Examples

The five commands a new user runs first, once the store variables are set
([Getting started](getting-started.md#quick-start)):

```powershell
mukade --help                                         # every command, and the options of the session commands
mukade harnesses                                      # which harnesses are installed, and where their stores are
mukade list claude_code                               # the sessions, one JSON line each: find the ID
mukade overview claude_code YOUR_CLAUDE_SESSION_ID    # one session's title, project and time, without reading it
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project'   # continue it in Pi
```

## How to read the examples

- Paths, session IDs, project IDs, model and provider names in the examples are **illustrative**:
  use the values of your installation.
- Examples are Windows PowerShell. On macOS or Linux use `/` paths and `export NAME=value` instead
  of `$env:NAME = 'value'`; a POSIX block is shown where more than that differs.
- `mukade` stands for the executable, run by its path or from a folder on `PATH`
  ([Get it](getting-started.md#get-it)).

## Pick your task

**Find**

| I want to… | Run |
|---|---|
| install, update, clean, reset or remove a harness | [Harnesses in Mukade and the `vago` CLI](managing-harnesses.md) |
| keep selected plugins up to date | [Plugins in Mukade](plugins.md) |
| see which harnesses are installed, and their stores | [`mukade harnesses`](finding-sessions.md#mukade-harnesses) |
| find every installation below a folder, portable ones too | [`mukade scan <dir>`](finding-sessions.md#mukade-scan) |
| know which harness a folder belongs to | [`mukade detect <dir>`](finding-sessions.md#mukade-detect) |
| find a session ID | [`mukade list <harness>`](finding-sessions.md#mukade-list) |
| see one session's title, project and time without reading it | [`mukade overview <harness> <id>`](finding-sessions.md#mukade-overview) |
| see the git work a session left in its folder, whose text I cannot read | [`mukade work <harness> <id>`](work-and-handoff.md#mukade-work) |
| read a session of any size | [`dump --clip` and `dump --stream`](finding-sessions.md#a-session-of-any-size) ([guide](../reading-large-sessions.md)) |

**Move**

| I want to… | Run |
|---|---|
| continue a session in another harness | [`mukade hop <from> <id> <to>`](moving-sessions.md#mukade-hop) ([Quick start](getting-started.md#quick-start)) |
| try a hop without touching the real store | [`hop` into a scratch store](moving-sessions.md#rehearse-first) |
| prepare a note and the command that starts Claude Code, Codex CLI or Antigravity CLI on the folder of a session I cannot read (`--run` starts it) | [`mukade handoff <harness> <id> <dest>`](work-and-handoff.md#mukade-handoff) |
| move a session to another machine or person | [`dump` there, `write` here](moving-sessions.md#move-a-session-to-another-machine) |
| get OpenCode's import document, writing nothing | [`mukade document opencode …`](moving-sessions.md#mukade-document) |
| run mukade on a machine I do not own | [copy the executable](getting-started.md#get-it) |

**Ask**

| I want to… | Run |
|---|---|
| know which harnesses can be asked, and how their models are listed | [`mukade harnesses --json`](finding-sessions.md#mukade-harnesses---json) (`ask`, `models`) |
| list the models a harness can be asked to use | [`mukade models <harness>`](ask-and-models.md#mukade-models) |
| compare providers for a model and import a profile | [`mukade models search hydrogen`](model-registry.md) |
| find remote adapters and model families | [`mukade endpoints protocols`](remote-models.md#adapter-reference) |
| find model IDs at a saved endpoint | [`mukade models remote --endpoint <name>`](remote-models.md#which-models-are-available) |
| send a harness one prompt from a script, with a model, an effort or a session of my choice, and read its answer | [`mukade ask <harness> <prompt>`](ask-and-models.md#mukade-ask) |

**Shape and check**

| I want to… | Use |
|---|---|
| carry a long session in less space | [`--compaction`, `--intent`](what-travels.md#make-a-long-session-smaller) |
| see the summary prompts `--intent` can name | [`mukade intents`](what-travels.md#mukade-intents) |
| leave out half-done turns | [`--interrupted drop`](what-travels.md#a-session-with-interrupted-turns) |
| carry every branch of a rewound or branched session | [`--all-branches`](what-travels.md#a-session-that-was-rewound-or-branched) |
| carry the subagent sessions with their parent | [`--children`](what-travels.md#carry-the-subagent-sessions) |
| know exactly what a hop lost | [the receipt, `--manifest`](moving-sessions.md#reading-the-receipt-and-the-manifest) |
| understand an error | [exit codes](troubleshooting.md#exit-codes), [troubleshooting](troubleshooting.md) |

**Talk**

| I want to… | Run |
|---|---|
| start harness instances already in a shared room, so they can talk to each other | [`mukade chat launch <harness> --room <name>`](chat.md#launch-start-an-instance-in-the-room) |
| give every session of a harness the chat tools | [`mukade chat connect <harness>`](chat.md#connect-the-chat-tools-in-every-session) |
| take part in a room from a harness that only runs shell commands (Hermes Agent, DeepSeek Harness), or from a script | [`mukade chat join`, `send`, `wait`](chat.md#by-hand-the-operations-as-commands) |
| run a room for a person from my own program | [the host](chat.md#the-host) |
| put a model reached over an API in a room, as a member with no tools | [`mukade chat remote <endpoint> --room <name>`](chat-remote.md#put-a-model-in-a-room) |

**Set up and automate**

| I want to… | Use |
|---|---|
| use a store or a harness kept in a folder of its own | [`--root`, `--dest-root`, `--<harness>-exe`](configuration.md#stores-and-executables) |
| know which files mukade writes, and where | [Where its files go](configuration.md#where-its-files-go) |
| drive mukade from a program, request by request | [`mukade serve`](automation.md#mukade-serve) |
| control from a script where a hop lands: a reserved session ID, a source that must not have changed | [`--dest-id`, `--expect-sha256`](automation.md#host-and-automation-options) |
| embed it in a Rust program | [the library](automation.md#using-mukade-as-a-library) |

## The pages

| page | read it when |
|---|---|
| [Getting started](getting-started.md) | you are new: get the executable and move a first session |
| [Commands and options](commands.md) | you need the exact form of a command, the harness names, or which options a command takes |
| [Finding and reading sessions](finding-sessions.md) | you look for installations, stores and sessions, or want to read one, of any size (`harnesses`, `scan`, `detect`, `list`, `overview`, `dump`) |
| [Work on disk and handoff](work-and-handoff.md) | a session cannot be read but its folder holds its work (`work`, `handoff`) |
| [Moving a session](moving-sessions.md) | you continue a session in another harness or on another machine, and read what the hop kept and lost (`hop`, `write`, `document`, the receipt, the hop registry) |
| [Choose what travels](what-travels.md) | a session is long, interrupted, branched or has subagents, or you want to know what becomes of tool calls and reasoning |
| [Asking a harness](ask-and-models.md) | a script sends a harness a prompt and reads its answer (`models`, `ask`) |
| [Remote models and providers](remote-models.md) | all 42 adapters, model families, API roots, credentials, request formats, limits and sources |
| [Local chat between harness instances](chat.md) | harness instances on this machine talk to each other in a room |
| [Remote room members](chat-remote.md) | a model reached over an API joins a room |
| [Automation and hosts](automation.md) | a program drives mukade: `mukade serve`, the Rust library, the host options |
| [Copies of the harnesses (`vago`)](vago.md) | you want every copy of a harness on this computer, system or portable, its details or its latest version (`vago list`, `describe`, `scan`, `versions`) |
| [Stores, executables and files](configuration.md) | a harness or its store is not where mukade looks, or you want to know what mukade writes and where |
| [Exit codes and troubleshooting](troubleshooting.md) | a command failed, refused or was slow |
| [Harnesses](harnesses/README.md) | you want everything about one harness on one page |

## Per harness

Every harness has a page for the person who uses it: its store, its executable, how it is written,
how to resume it, and examples. Every harness is a source: `list`, `overview`, `dump` and a hop
out of it work for all nine, and `work` and `handoff` for any session that records its folder.

| harness | CLI name | destination | also |
|---|---|---|---|
| [Claude Code](harnesses/claude-code.md) | `claude_code` | yes | chat `launch` and `connect`; `ask`; `models` (from mukade's catalog); `handoff` into it |
| [Codex CLI](harnesses/codex.md) | `codex` | yes | chat `launch`, `connect` and `trust`; `ask`; `models`; `handoff` into it |
| [OpenCode](harnesses/opencode.md) | `opencode` | yes, through `opencode session import` | chat `launch` and `connect`; `ask`; `models` |
| [Pi](harnesses/pi.md) | `pi` | yes | chat `launch` and `connect`; `ask`; `models` |
| [Hermes Agent](harnesses/hermes-agent.md) | `hermes` | yes, through `hermes sessions import`; tools as text | chat by hand; `ask` |
| [DeepSeek Harness](harnesses/deepseek-harness.md) | `deepseek_harness` | yes | chat by hand; `ask` |
| [Antigravity CLI](harnesses/antigravity.md) | `antigravity` | yes; tools as text | chat `launch` and `connect`; `ask`; `handoff` into it |
| [Antigravity IDE](harnesses/antigravity-ide.md) | `antigravity_ide` | no: a source only | |
| [VS Code Copilot](harnesses/vscode-copilot.md) | `vscode_copilot` | no: a source only | |

The comparison tables of all harnesses (store variables, destination flags, how each destination is
written) are on [Harnesses](harnesses/README.md).

## See also

- [Getting started](getting-started.md): the executable and a first hop.
- [Commands and options](commands.md): every command and option on one page.
- [Desktop guide](../desktop.md): the same work in a window.
- [Reading large sessions](../reading-large-sessions.md): sessions too large to read whole.
- [Technical harness pages](../harnesses/): install, store, compaction, tools and hooks of each harness.
- [README](../../README.md): what mukade is, and the Rust library.
