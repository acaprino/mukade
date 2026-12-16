# Getting started

Get the `mukade` command line, then move a first session: a Claude Code session continued in Pi.
Read this page once, before the others.

## Examples

The whole quick start below, in one block:

```powershell
D:\tools\mukade.exe --help                                  # the executable runs: it prints its usage text
mukade harnesses                                            # what is installed, and where the stores are
$env:CLAUDE_CONFIG_DIR   = Join-Path $HOME '.claude'        # point both harnesses at their stores
$env:PI_CODING_AGENT_DIR = Join-Path $HOME '.pi\agent'
mukade list claude_code                                     # find the session ID
mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project'   # continue it in Pi: prints the receipt
```

On macOS or Linux, steps 3 and 6 of the [Quick start](#quick-start) show the lines that differ.

## Get it

The command line is `mukade` (`mukade.exe` on Windows): no configuration file. The release keeps
the chat in a second program beside it.

**Windows x64: download.** Take `Mukade-<version>-windows-x64.zip` from
[Releases](https://github.com/acaprino/mukade/releases) and extract it to a plain local folder, for
example `C:\tools\mukade`. It holds four programs: `mukade.exe` (sessions, hops, asking a harness),
`mukade-chat.exe` (the chat rooms and the remote endpoints), `vago.exe` (the
[harness finder](vago.md)) and `mukade-ui.exe`, the [desktop app](../desktop.md).
`Mukade-<version>-setup.exe`, on the same page, installs them instead. Keep the four in one folder:
`mukade.exe` hands `chat`, `endpoints`, `ask remote` and `models remote` to the `mukade-chat.exe`
beside it, and says so when it is missing. The programs are not signed: Windows SmartScreen may
ask before the first run (**More info**, then **Run anyway**). More in the
[README](../../README.md#quickstart).

**Any platform: build it** with Rust, then copy it anywhere (a folder, a USB stick). Built this
way, `mukade` has the chat inside: it is one file, with nothing to keep beside it.

```powershell
cargo build --release --locked                   # target\release\mukade.exe (target/release/mukade on macOS/Linux)
Copy-Item target\release\mukade.exe D:\tools\
D:\tools\mukade.exe --help
```

Then:

1. Run it from a shell, by its path or from a folder on `PATH`. In the examples `mukade` stands for
   whichever you use.
2. Install and configure the harnesses separately: mukade moves sessions; it installs no harness
   and transfers no credentials.

Good to know:

- The Windows executable has the C runtime built in: no Visual C++ redistributable.
- Its own files (editable intent prompts, a cache) go beside it:
  [Where its files go](configuration.md#where-its-files-go).
- For chat, keep it out of a git checkout and of a synchronized folder such as OneDrive (on
  Windows 11 often the Desktop and Documents): its data folder is beside it, and chat refuses one
  there. `target\release\` is inside the clone: copy the executable out, as above, or set
  `MUKADE_DATA_DIR` ([The data folder](chat.md#the-data-folder)).
- `mukade help`, `-h` or `--help` prints the usage text; `mukade models --help`, `mukade ask --help`
  and `mukade chat --help` print their own options.
- `mukade --identity` prints `{"name","version","commit","target"}` as JSON (`commit` is set in a
  build made on GitHub Actions, `null` in one made elsewhere), and `mukade --version` prints
  `mukade <version>`. `mukade-chat` answers both with its own name.

**A machine you do not own:** run `mukade.exe` from the stick; deleting its folder leaves nothing on
the machine ([Where its files go](configuration.md#where-its-files-go)).

## Quick start

Continue a Claude Code session in Pi.

1. See what is installed and where the stores are: `mukade harnesses`.
2. Know the **existing project directory** the session belongs to: `--cwd` names the destination's;
   without it mukade uses the source's recorded one, when present.
3. Point both harnesses at their stores:

   ```powershell
   $env:CLAUDE_CONFIG_DIR   = Join-Path $HOME '.claude'
   $env:PI_CODING_AGENT_DIR = Join-Path $HOME '.pi\agent'
   ```

   ```sh
   export CLAUDE_CONFIG_DIR="$HOME/.claude"
   export PI_CODING_AGENT_DIR="$HOME/.pi/agent"
   ```

   Set them even for a standard installation: mukade does not look for these stores in their
   standard locations (only `mukade harnesses` does). Without the variable, `mukade list claude_code` answers
   `not found: CLAUDE_CONFIG_DIR is not set: no Claude Code store to list` (exit 2). Every harness has its variable,
   and its standard location: [Stores and executables](configuration.md#stores-and-executables).
4. Find the session ID, then hop:

   ```powershell
   mukade list claude_code
   mukade hop claude_code YOUR_CLAUDE_SESSION_ID pi --cwd 'C:\work\my-project'
   ```

5. Read the one JSON receipt it prints: `id` (the new session), `resume` (how to open it),
   `manifest.losses` (what did not travel). See
   [Reading the receipt and the manifest](moving-sessions.md#reading-the-receipt-and-the-manifest).
6. Open the new session with the receipt's `resume` command, from the project folder. `resume` is
   the command as a JSON array; for Pi it ends with the session file, and your first prompt goes
   after it:

   ```powershell
   Set-Location 'C:\work\my-project'
   pi -p --session 'C:\Users\you\.pi\agent\sessions\--C--work-my-project--\2026-10-28T16-00-00-000Z_a7b29d83-….jsonl' 'where were we?'
   ```

   ```sh
   cd ~/work/my-project
   pi -p --session "$HOME/.pi/agent/sessions/--home-you-work-my-project--/2026-10-28T16-00-00-000Z_a7b29d83-….jsonl" 'where were we?'
   ```

To try a hop first without touching the real Pi store, [hop into a scratch
store](moving-sessions.md#rehearse-first).

### Always true

- The destination session is **new**; the source is never touched (one exception: a
  `--compaction summary` of an OpenCode source can leave a fork in its store when mukade cannot
  delete it, and the receipt names the command that removes it:
  [A leftover fork](what-travels.md#summary-the-sources-own-model-writes-one)).
- The order is the harness's **native order**, never timestamps.
- **No loss is silent**: whatever was left behind or changed is a line in the receipt's manifest.
- Without `--resume-prompt` mukade only writes the session and gives you the command; with it, mukade
  *runs* the destination harness, which may make a model/API call.

## See also

- [Using mukade](README.md): pick your task.
- [Commands and options](commands.md): every command and option.
- [Moving a session](moving-sessions.md): `hop`, `write`, the receipt.
- [Choose what travels](what-travels.md): long, interrupted or branched sessions.
- [Stores, executables and files](configuration.md): stores and executables kept elsewhere.
- [Harnesses](harnesses/README.md): one page per harness.
