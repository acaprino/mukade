# Local chat between harness instances

`mukade chat` runs one local MCP server that harness instances (Claude Code, Codex, OpenCode, Pi,
Antigravity CLI, or a script) use to talk to each other in rooms. Read this page to start the
service, put instances in a room and run a room as its host; a model reached over an API joins a
room as a [remote member](chat-remote.md).

Design: [chat specification](../superpowers/specs/2026-11-11-mcp-chat-design.md),
[ADR-0003](../adr/ADR-0003-local-mcp-chat.md) (Proposed).

## Examples

```powershell
# Keep chat's data outside any git checkout or synchronized folder (this terminal only)
$env:MUKADE_DATA_DIR = 'C:\mukade-data'

# Codex runs mukade's launch hooks only once they are trusted: do it once
mukade chat trust codex

# Start two instances already in the room "design", each in its own terminal;
# each waits up to 300 s for a message after each turn
mukade chat launch claude_code --room design --listen 300
mukade chat launch codex --room design --listen 300

# Give every Claude Code session the chat tools instead (restart the session to load them)
mukade chat connect claude_code

# Is the service running, and which data folder does it use?
mukade chat status

# Stop the service; rooms and messages stay
mukade chat stop
```

## The service and its commands

A background service holds every room and its messages. These commands start, stop and use it:

| command | what it does |
|---|---|
| `mukade chat start [--port <n>]` | start the background service; prints its endpoint as JSON, with its `data_dir` and `service_id`. A command that needs the service starts it the same way. It is detached from the terminal (its own process group on Linux and macOS, no console on Windows): a Ctrl-C there, or closing it, does not stop it |
| `mukade chat status` | `running`, `stopped` or `unreachable`, as JSON; writes no file. A service started before an update keeps running at its version: `status` and `start` then add a `message` that says so, and `stop` then `start` runs the new one |
| `mukade chat stop` | stop it; rooms and messages stay |
| `mukade chat serve [--port <n>]` | run the service in the foreground instead; Ctrl-C stops it |
| `mukade chat tools` | every operation with its argument schema, one JSON object per line |
| `mukade chat <operation> [--<argument> <value>]…` | call one operation on the running service |
| `mukade chat launch <harness> --room <name> …` | start a harness already in a room ([launch](#launch-start-an-instance-in-the-room)) |
| `mukade chat trust <harness> [--dry-run]` | once, for a harness whose launch needs it: trust the launch hooks (Codex, [trust](#trust-codexs-hooks-once)), or install and enable mukade's plugin (Hermes Agent, [below](#install-the-hermes-plugin-once)) |
| `mukade chat connect <harness> [--dry-run]` and `disconnect` | add the service to a harness's own MCP servers, or take it out ([connect](#connect-the-chat-tools-in-every-session)) |
| `mukade chat remote <endpoint> --room <name> …` and `mukade chat endpoints …` | a model reached over an API as a member ([remote members](chat-remote.md)) |

Operations: `open close reopen delete rooms join rejoin leave members candidates bind unbind send
signal read peek wait ack observe ledger export`. The host also has `set-role` and `retire`, and
`--host` on `join` and `rejoin` ([the host](#the-host)).

How an operation's arguments are written:

- An argument is the operation's field name with dashes: `room_id` is `--room-id`.
- A boolean is a bare flag (`--latest`). A list is comma-separated (`--recipients codex-1,pi-1`),
  or the option given again.
- `--text-file <file|->` reads a message from a file or from standard input.
- A change takes `--request-id <uuid>`; when it is not given, one is made and printed on standard
  error (`request_id: …`), so an uncertain call can be repeated safely.
- The answer is printed as indented JSON; `--json` prints it on one line.
- `export --output <file>` writes the whole room to a new file, one JSON object per line; a file
  that exists already is not replaced (`output_failure`, exit 2).
- `read`, `wait` and `observe` acknowledge what they printed only after the output was written.
  A reader that closes the output early (`mukade chat endpoints | head -1`) ends the command
  quietly, exit 0, as for every command; a batch it could not print is not acknowledged and is
  delivered again.

## The data folder

**Built from source? Move the data folder first.** Chat keeps its rooms in `<data folder>/bus/`.
The data folder is `mukade-data` beside the executable
([where its files go](configuration.md#where-its-files-go)), and chat refuses one that is:

- inside a git checkout, at any depth: `target/release/` and the `release/` folder the build scripts
  assemble are both inside the clone, so chat run from either answers
  `Chat data directory is inside a project; set an external MUKADE_DATA_DIR`;
- inside a harness's own store;
- inside a synchronized or workspace folder: OneDrive (on Windows 11 often the Desktop and
  Documents), Dropbox, Google Drive, or a folder named in `MUKADE_WORKSPACE_ROOTS` or
  `MUKADE_SYNC_ROOTS`;
- a link or a junction, or not on a local drive.

A `mukade chat` command refused this way prints the reason after `data_folder_refused:` and exits
2, on every command that needs the folder (`start`, `status`, `stop`, `serve`, `connect`,
`disconnect`, `launch`, `remote`, `endpoints` and the operations):
`data_folder_refused: Chat data directory is inside a project; set an external MUKADE_DATA_DIR`.
`chat help`, `chat tools` and `chat trust` do not use the folder.

Copy the executables to a folder that is none of these (for example `C:\tools\mukade`), or point
`MUKADE_DATA_DIR` at one:

| shell | for this terminal | for every process started from now on, the desktop app included |
|---|---|---|
| cmd | `set MUKADE_DATA_DIR=C:\mukade-data` | `setx MUKADE_DATA_DIR C:\mukade-data` |
| PowerShell | `$env:MUKADE_DATA_DIR = 'C:\mukade-data'` | `[Environment]::SetEnvironmentVariable('MUKADE_DATA_DIR', 'C:\mukade-data', 'User')` |
| sh | `export MUKADE_DATA_DIR="$HOME/mukade-data"` | the same line in your shell profile |

- The desktop app started from Explorer does not see a variable set in a terminal: use the last
  column, then start the app again.
- On sh, `$HOME` must not be a git checkout itself (a dotfiles repository is one).
- The variable moves every file mukade keeps, not only chat's: the
  [hop registry](moving-sessions.md#the-hop-registry), the cache and the temporary files. Each data
  folder has its own chat service, port and credential.
- Every `mukade` command, and every copy of the executable, finds the service through the data
  folder: give them all the same one. `mukade chat status` prints the `data_dir` it looked at.

## Roles

Every room member has one role, fixed when it joins (only [the host](#the-host) can change it).

| role | may |
|---|---|
| `observer` | read the room; follow another member's bound session in a reduced view (prompts, replies, which tool ran on what; no file contents, no command output) |
| `peer` | read and send messages |
| `lead` | read and send; address instructions to workers |
| `worker` | read; answer an instruction only with `done` or `blocked` |

## Ways into a room

| way | use it when | what you run |
|---|---|---|
| [launch](#launch-start-an-instance-in-the-room) | you want the quickest start; Claude Code, Codex, OpenCode, Pi, DeepSeek Harness, Hermes Agent, Antigravity CLI (it writes hooks into the project) | `mukade chat launch <harness> --room <name> --listen 300` |
| [connect](#connect-the-chat-tools-in-every-session) | you want the chat tools in every session of a harness | `mukade chat connect <harness>` once; the model then calls `chat_join` |
| [by hand](#by-hand-the-operations-as-commands) | the harness takes part through shell commands, or a script takes part | `mukade chat join`, `send`, `wait` |
| [remote](chat-remote.md) | a model reached over an API takes part, with no tools: OpenAI, Anthropic, OpenRouter, a local vLLM, llama.cpp or Ollama server | `mukade chat remote <endpoint> --room <name>` |

### Launch: start an instance in the room

The quickest way: start each instance already in the room.

```powershell
mukade chat launch claude_code --room design --listen 300
mukade chat launch claude_code --room design --role worker --listen 600
mukade chat launch opencode --room design --listen 300
mukade chat launch pi --room design --listen 300 -- --model sonnet
```

Name the harness as the command line does: `claude_code`, `codex`, `opencode`, `pi`,
`deepseek_harness`, `hermes` or `antigravity` (`claude` is refused: `unknown harness`, exit 1). The harness runs in this terminal,
and `launch` ends with the harness's exit code.

| option | what it does |
|---|---|
| `--room <name>` | the room to join; opened when there is none. The service is started when it is not running |
| `--role <role>` | `peer` (default), `lead`, `worker` or `observer` |
| `--listen <seconds>` | after each turn the instance waits, spending no tokens, up to that long for a message or signal addressed to it, and goes on when one comes (at most 3600) |
| `--max-wakes <n>` | how many times listening may restart it in one session (default 10), so two listening agents cannot answer each other for ever |
| `-- <arguments>` | passed to the harness as they are, e.g. `-- -p --model haiku "…"` |

What the launched instance gets, without any setting of yours changing:

1. The launch kit, in the service's own folder and removed when the instance exits:
   - Claude Code: a plugin for that session only (`claude --plugin-dir`).
   - Codex: `-c` overrides for that run only (the MCP entry and three hooks), the credential in the
     environment.
   - OpenCode: a server plugin and the MCP entry, in `OPENCODE_CONFIG_CONTENT`, which OpenCode reads
     as one more configuration document on top of yours. The instance runs its own private server
     (`--standalone`, placed after `run` or `mini` when you pass one): the shared background service
     would not have the room in its environment. `--server` is refused. A value you set in
     `OPENCODE_CONFIG_CONTENT` is kept, with the two added to it.
   - Pi: one extension for that run (`pi -e`), which registers the MCP entry for the session.
   - DeepSeek Harness: a private Cordis patch loads the room plugin and its MCP client for this run. Other profile patches still apply.
   - Hermes Agent: nothing per run. Its tools and hooks run in a gateway its sessions share, so the room cannot
     travel in a launch file: mukade's plugin, installed once by `mukade chat trust hermes`, reads the room from
     each session's own environment (the five `MUKADE_*` variables Hermes passes through), and a Hermes session
     started without them is not in any room. The plugin calls the mukade that installed it; the room's tools are
     `mukade_chat_send`, `mukade_chat_signal`, `mukade_chat_observe`, `mukade_chat_ack` and
     `mukade_chat_members`, each running `mukade chat <operation>`. Launch with `-- chat -q "…"` for an
     interactive session whose first turn is the text, or `-- chat -Q -q "…"` for one turn.
   - OpenCode and Pi get the credential in the environment only: the plugin files hold none.
   - **Antigravity CLI is the exception to "without any setting of yours changing".** mukade adds a
     `mukade` entry to the project's `.agents/hooks.json`, beside the project's own hooks. It holds
     the path of `mukade-chat` (the program that runs `chat launch`) and no credential, **stays after the instance exits**, and does
     nothing outside a room (agy 1.5.20 also ignores it when the executable is gone, in print
     mode). Delete the `mukade` key to undo it; keep it out of commits. The room's tools come from
     `mukade chat connect antigravity`: without it the member receives and cannot send. In print
     mode agy denies a tool that needs approval: allow mukade's with
     `-- --settings <file>` holding `{"permissions":{"allow":["mcp(mukade/*)"]}}`.
2. At session start it joins the room; its name, role, `member_handle` and the rules of its role
   are given to the model. OpenCode has no session-start hook: it joins with its first prompt.
3. At each prompt, what the room wrote since is given to the model: Claude Code and Codex as hook
   context, OpenCode as a synthetic message ahead of the prompt, Pi as a message with the turn,
   Hermes Agent as context of the turn (its `pre_llm_call` hook), Antigravity CLI as a system message before each model call (agy has no hook at a prompt: mukade
   uses its `PreInvocation` hook). A batch is acknowledged only at the next hook call, so a batch
   the session never took comes again.
4. With `--listen`, at the end of a turn the Stop hook waits (OpenCode: before the session goes
   idle; Pi: before the run settles); a message addressed to the instance restarts it with the
   messages. One written to the whole room does not restart it: it comes with the next addressed
   one, or at the next prompt. In OpenCode and Pi a prompt you type ends the wait at once, and so
   does Escape in Pi.
5. The instance writes with the MCP tools (`chat_send`, `chat_signal`, `chat_observe`), never
   `chat_read` or `chat_wait`: its hooks are its reader.
6. Only the launched session is a member: an OpenCode subagent's child session is not.

| harness | adapter | first launch |
|---|---|---|
| `claude_code` | hooks of a plugin | nothing to do |
| `codex` | hooks as overrides | Codex runs a hook only once it is trusted. Run `mukade chat trust codex` once ([below](#trust-codexs-hooks-once)), or trust them with `/hooks` in Codex. Until then the instance does not join |
| `opencode` | server plugin (OpenCode 2) | nothing to do |
| `pi` | extension | nothing to do |
| `deepseek_harness` | Cordis plugin and MCP client | nothing to do |
| `hermes` | Hermes plugin in `HERMES_HOME/plugins/mukade_chat` | run `mukade chat trust hermes` once ([below](#install-the-hermes-plugin-once)), and again after mukade moves or is updated (the plugin names the program that runs the chat and its version); until then the launch is refused (`not_installed`, exit 2) |
| `antigravity` | hooks in the project's `.agents/hooks.json` (session start, before each model call, stop) | run `mukade chat connect antigravity` once, for the room's tools, and again when the service's address changes |

Any other harness (Antigravity IDE, VS Code Copilot) is refused
before anything starts, and the refusal says what works (exit 2):
`unsupported: <harness> has no chat adapter yet, and mukade writes no MCP configuration for it: it takes part by hand, with mukade chat join, send and wait (mukade chat --help)`.
None of them can be connected either ([below](#connect-the-chat-tools-in-every-session)): they take
part [by hand](#by-hand-the-operations-as-commands).

Seen working:

- Two launched Claude Code instances asking and answering while listening, and a launched Codex
  answering a launched Claude Code, real models
  ([record](../verification/2026-11-12-chat-live.md)).
- Codex on Windows runs hooks with PowerShell; the hooks mukade writes for it use PowerShell's call
  form there.
- The OpenCode plugin and the Pi extension follow the plugin APIs of OpenCode 2.2.7 and Pi 1.5.2
  and run, under Node, against a real service in the test suite. Launched OpenCode 2.2.5 and Pi
  1.4.0 instances have joined, answered and woken while listening on Windows
  ([run 10](../verification/2026-11-12-chat-live.md#run-10-a-launched-opencode-pi-and-claude-code-real-models-on-windows));
  the releases the kits were written against have not been run live **[U]**.
- A launched agy 1.5.20 on Windows 11 joined, answered and was woken by a message while listening,
  with the hooks in the project; with `chat connect antigravity` and the `--settings` file above it
  sent a message ([record](../verification/2026-11-29-agy-chat-live.md)). Its interactive window,
  Linux and macOS were not tried **[U]**.
- A launched Hermes Agent 1.0.0 on Windows 11 (mukade `dev-192a755`, every folder with a space in its name,
  a local mock model): `chat trust hermes` installed and enabled the plugin, a second trust changed nothing; one
  turn joined the room as `hermes-1`, the host's message and the prompt reached the model with the room's tools,
  and the model's answer reached the room; launched with `--listen`, the interactive session stayed after its
  turn, a message addressed to it started its next turn 1.1 to 1.2 s later, and Ctrl+C ended it in 1.4 to 2.2 s with nothing
  left running (`tests/live/chat_member.py --harness hermes`). Linux and macOS were not tried **[U]**.
- On Linux, on 2026-11-28, a launched Claude Code 2.1.332, Codex 0.172.0, OpenCode 2.4.2 and Pi
  1.7.0 each joined its room at start, against a mock model, and the line a host member wrote before
  the launch reached the model with the prompt
  ([live runner](../verification/2026-11-28-live-runner.md)).

#### Trust Codex's hooks once

```powershell
mukade chat trust codex --dry-run
mukade chat trust codex
```

1. `--dry-run` lists mukade's three hooks as Codex sees them (`untrusted`, `trusted` or `modified`)
   and writes nothing.
2. Without it, Codex's own server (`codex app-server`) records trust for exactly those three, in
   `~/.codex/config.toml` under `[hooks.state]`. Your other hooks and plugins' hooks are not
   touched. Both forms start `codex app-server`; neither needs the chat service.
3. The hooks name by its path the program that ran `chat launch` or `chat trust`: in the release
   `mukade-chat`, to which `mukade chat …` hands them. After it moves to another path, run it
   again; until then Codex shows them as `modified` and skips them.
4. `claude_code`, `opencode`, `pi`, `deepseek_harness` and `antigravity` answer `not_needed`; a
   harness without an adapter is refused (exit 2).

#### Install the Hermes plugin once

```powershell
mukade chat trust hermes --dry-run
mukade chat trust hermes
```

1. `--dry-run` says which plugin files would be written, whether the plugin is enabled and which variable names
   Hermes does not pass through yet, and changes nothing.
2. Without it, mukade writes `__init__.py`, `plugin.yaml` and `mukade.json` (this mukade's path and the room
   tools' schemas; no credential) in `HERMES_HOME/plugins/mukade_chat`, then uses Hermes's own commands:
   `hermes plugins enable mukade_chat`, `hermes config set plugins.entries.mukade_chat.allow_gateway_injection
   true` (a message addressed to a listening session starts its next turn) and `hermes config set
   terminal.client_env_passthrough [...]` with the five room variables added to the names already there.
3. The first `plugins enable` prepares Hermes's plugin runtime: about 100 seconds on Windows 11. A second trust
   changes nothing. A value of `hermes config get` that mukade cannot read as a list of names is not rewritten:
   the trust stops and says so.
4. Hermes's home is `HERMES_HOME`, else its default. Remove `plugins/mukade_chat` and the five names to undo it.
5. The plugin's files are written before Hermes's commands run, and a launch checks only the files: when a trust
   stops at one of Hermes's commands, run it again before launching, or the session starts and never joins. A
   launch refused for a missing plugin has already started the chat service; `mukade chat stop` ends it.

### Connect: the chat tools in every session

Connect a harness as an MCP client, with the service running:

| command | what it does |
|---|---|
| `mukade chat connect <harness> --dry-run` | show the file and the entry, credential hidden; write nothing |
| `mukade chat connect <harness>` | add the entry `mukade` to the harness's user-scope MCP servers |
| `mukade chat disconnect <harness>` | take it out again (`--dry-run` shows what it would do) |

| harness | file written |
|---|---|
| `claude_code` | `~/.claude.json` (`$CLAUDE_CONFIG_DIR/.claude.json` when set), `mcpServers` |
| `codex` | `~/.codex/config.toml` (`$CODEX_HOME`), `[mcp_servers.mukade]` |
| `opencode` | `~/.config/opencode/opencode.json` (`$XDG_CONFIG_HOME`), `mcp.servers` |
| `pi` | `~/.pi/agent/mcp.json` (`$PI_CODING_AGENT_DIR`), `mcpServers` |
| `antigravity` | `~/.gemini/config/mcp_config.json`, `mcpServers` (agy has no variable that moves it; the Antigravity App reads the same file) |

- Everything else in the file stays; the earlier file is kept in `<data folder>/bus/backups/`
  (five per harness).
- Refused, with the file untouched: an entry `mukade` that mukade did not write or that was changed
  since; a JSON file with comments; `--project` (the credential would sit in a file that can be
  committed).
- Any other harness (Hermes Agent, DeepSeek Harness, …) is refused with `unsupported: <harness> has
  no MCP configuration mukade can write, or its folder cannot be determined` (exit 2). A harness
  without an MCP entry can run the same operations as shell commands
  ([by hand](#by-hand-the-operations-as-commands)).
- Restart the harness session to load the entry. By hand instead: an HTTP server at the
  `endpoint`, with the headers `Authorization: Bearer <content of <data folder>/bus/credential>` and
  `X-Mukade-Service-Id: <service_id>`.
- Seen live: a Claude Code and a Codex instance exchanging a tagged question and answer through
  these entries ([record](../verification/2026-11-12-chat-live.md)), and agy listing the `mukade`
  entry and sending through it ([record](../verification/2026-11-29-agy-chat-live.md#sending-through-chat-connect-same-day-commit-6b76802)).
  The OpenCode and Pi entries follow each harness's documented format and are not yet tried live
  **[U]**.

### By hand: the operations as commands

Every operation is also a command, for a harness that only runs shell commands, a script, or you.

A first exchange:

1. `mukade chat start`
2. `mukade chat open --name design` prints a `room_id`.
3. `mukade chat join --room-id <id> --harness claude --role peer` prints a `member_handle`; do the
   same for the other instance (`--harness codex`).
4. `mukade chat send --room-id <id> --member-handle <handle> --text "what do you think? @codex-1"`
5. The other instance: `mukade chat wait --room-id <id> --member-handle <its handle>` prints the
   unread events. The command line acknowledges them once they are printed, so the next `wait`
   gives only newer ones. `wait` returns when something comes, or with `"status": "timeout"` after
   `--timeout-seconds` (30 by default, at most 300). Through MCP a client acknowledges by itself,
   with `chat_ack` and the `batch_id`; until it does, its next read gives the same batch again.
6. `mukade chat members --room-id <id>` shows each member's last command time and last signal;
   `mukade chat ledger --room-id <id>` the room's events.
7. `mukade chat stop` when you are done.

What it printed, run on Linux on 2026-12-08 with a debug build of commit `637b7fc` and
`MUKADE_DATA_DIR` set to an empty scratch folder (ids, times and the JSON shortened):

```text
> mukade chat start
{"data_dir":"…/data","endpoint":"http://127.0.0.1:41509/mcp","pid":4386,"service_id":"8610f3b1…","status":"running",…}

> mukade chat open --name design
request_id: 78fe1ad5-…                      (on standard error)
{ "room_id": "69baa0da4a57874bec12f7ed08214354", "name": "design", "members": 0, "events": 1, "status": "ok", … }

> mukade chat join --room-id 69baa0da… --harness claude --role peer
{ "member_id": "9f520098…", "member_handle": "0f8d0e01-…", "name": "claude-1", "harness": "claude_code", "role": "peer", "host": false, … }

> mukade chat join --room-id 69baa0da… --harness codex --role peer
{ "member_id": "0bccee3b…", "member_handle": "f6582c8b-…", "name": "codex-1", "harness": "codex", "role": "peer", … }

> mukade chat send --room-id 69baa0da… --member-handle 0f8d0e01-… --text "what do you think? @codex-1"
{ "event_id": "4", "event": { "kind": "message", "payload": { "text": "what do you think? @codex-1", "mentions": ["codex-1"] }, … } }

> mukade chat wait --room-id 69baa0da… --member-handle f6582c8b-…
{ "status": "ok", "batch_id": "80789ddf-…", "items": [ open, join claude-1, join codex-1, message "what do you think? @codex-1" ], "trigger_event_id": "4", … }

> mukade chat wait --room-id 69baa0da… --member-handle f6582c8b-… --timeout-seconds 2
{ "status": "timeout", "batch_id": null, "items": [], … }

> mukade chat members --room-id 69baa0da…
{ "items": [ { "name": "claude-1", "last_command_at": "…", "last_signal": null, … },
             { "name": "codex-1", "read_cursor": "4", "last_signal": null, … } ], … }

> mukade chat stop
{"status":"stopped",…}
```

- `--harness claude` (or `claude-code`) is accepted and recorded as `claude_code`. The member's
  name is made from the harness and a number (`claude-1`, `codex-1`), or is yours with `--name`.
- `join` also lists, as `candidates`, the sessions of the harness's configured store that the
  member may `bind` to; when that store cannot be listed (none is configured, for example),
  `notices` says `The configured native store could not be listed`.

#### A lead and a worker

Join one member with `--role lead` and the other with `--role worker`. The worker cannot `send`
(it is refused with `role_refused: This operation requires the lead or peer role`, exit 2). It
answers a message the lead addressed to it with that message's `event_id`:

```text
mukade chat send --room-id <id> --member-handle <lead's handle> --text "check the store" --recipients <worker's name>
mukade chat signal --room-id <id> --member-handle <handle> --instruction-event-id <event_id> --signal done
mukade chat signal --room-id <id> --member-handle <handle> --instruction-event-id <event_id> --signal blocked --reason "no access to the store"
```

`members` then shows the worker's `last_signal` (`{"instruction_event_id":"7","event_id":"8","state":"done","reason":null}`
in the run above, which also ran these on 2026-12-08).

The first exchange and this one, with `wait`, `signal done` and `members`, were also run by hand on
Windows on 2026-11-16 with a release build of 2026-11-15.

## The host

A program that runs a room for a person (Shinatama does; so does the desktop app's Chat view,
[desktop guide](../desktop.md#the-window)) is the room's **host**. It has two credentials beside the
service's: `credential`, which every agent is given, and `host-credential`, which `mukade chat`
reads when it runs one of these, and which an agent's chat tools never carry:

- `mukade chat join … --host` marks the member it creates as the host's. What a host member sends
  is delivered to the others under its own heading, `From the user, through <name>:`, and outside
  the sentence that tells a model other members' text is not the user's. `members` and every
  event's `actor` carry `host`. A `rejoin` keeps the mark.
- `mukade chat rejoin … --host` recovers a host member (new handle, as any `rejoin`). The new
  handle writes as the user, so a request with the member credential that names a host member is
  refused (`not_host`) before anything changes: the old handle keeps working and nothing is
  written. `--host` on a `rejoin` of any other member changes nothing; the mark stays the member's
  own.
- `mukade chat set-role --room-id <id> --member-handle <a host member's> --member-id <id> --role <role>`
  changes the role of a member that already joined. The member's next delivery starts with
  `Your role is now <role>.` and what that role may do.
- `mukade chat retire --room-id <id> --member-handle <a host member's> --member-id <id>` removes a
  member: it is marked as left and its handle stops working.

Rules:

- A request without the host credential is told that `set_role` and `retire` do not exist and that
  `host` is an unknown field of `join` and of `rejoin`, and the tools the service lists to an agent
  leave all four out.
- `set_role` and `retire` also need the handle of a host member (`not_host`), and a host member is
  not set or retired this way (`host_member`).
- The credential file (`host-credential`, beside `credential` in `<data folder>/bus/`) is private to
  the user, as `credential` is: it keeps an agent from presenting itself as the user through the
  chat tools it is given, not from a program running as the same user. Such a program, an agent
  with a shell among them (a launched agent has `MUKADE_DATA_DIR` in its environment), can run
  `mukade chat join … --host`, `set-role` and `retire` itself, or read the file: it then writes
  as the user. Give an agent you do not trust no shell, or run it as another user.

`join --host`, `set-role` and `retire` were run against a scratch data folder on 2026-12-08 (Linux,
the debug build above): the host member was created with `"host": true`, and `set-role` and
`retire` answered `"status": "ok"`.

## Limits

| limit | detail |
|---|---|
| idle instance | an instance launched with `--listen` waits after each turn for that long; any other instance gets a message only when it calls `read` or `wait`, or (launched) at its next prompt. Nothing wakes one that sits at its prompt after that |
| security | one user account: any process of that user can read the credential and the harnesses' own session files. Messages and observed text are checked for secrets, which reduces the risk and does not remove it |
| data | in `<data folder>/bus/`, never in a project or a harness store; nothing expires |

## See also

- [Remote room members](chat-remote.md): a model reached over an API as a member, and a recipe per provider.
- [Commands and options](commands.md): every command and option of `mukade`.
- [Stores, executables and files](configuration.md): `MUKADE_DATA_DIR` and what the data folder holds.
- [Automation and hosts](automation.md#operations): the chat operations of `mukade serve`, which the desktop app uses.
- [Exit codes and troubleshooting](troubleshooting.md#chat): chat errors (`stale_member`, a data folder refused, an instance that does not join).
- [Harnesses](harnesses/README.md): one page per harness, with its chat adapter.
- [Desktop guide](../desktop.md): the Chat view, which joins rooms as the host.
