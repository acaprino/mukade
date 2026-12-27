# Live tests: mukade against real harnesses

The six-host session migration runner excludes Antigravity because agy has no dedicated store variable. The [Linux lifecycle suite](#cross-application-lifecycle) tests it separately with a temporary home.

One command installs pinned copies of the six harnesses, each with its own store, and checks that every
harness opens what mukade writes into it. It prints a matrix of pass, fail and not checked per pair of
harnesses. Nothing touches your real stores, sessions, configuration or credentials, and no model is
called unless you ask for it.

```bash
node tests/live/run.mjs
```

The fixture suite (`cargo test`, run by CI) checks mukade's readers and writers on recorded sessions. This
runner checks what that suite cannot: the harness versions out today, as installed programs.

## What you need

| what | why |
|---|---|
| Node.js 22.13 or later (24 recommended) | the runner, the mock model, and OpenCode's project id (`node:sqlite`) |
| npm | installs Claude Code, Codex, OpenCode, Pi and DeepSeek Harness |
| git and [uv](https://docs.astral.sh/uv/) | install Hermes Agent from its tag (PyPI carries an older Hermes, and its build refuses a wheel) |
| `gh`, logged in | fetches the `mukade` the latest green Verify run of `develop` built (on Windows, the latest release's); not needed with `--mukade` |
| about 4 GB of disk | the six harnesses (OpenCode and DeepSeek Harness over 1 GB each) and Hermes's Python environment, all in `.live/` |

Windows and Linux. On macOS pass `--mukade <path>`: CI builds no macOS binary.

## What it does

1. **Installs** each harness at the version pinned in [`tests/live/harnesses.json`](../tests/live/harnesses.json) into
   `.live/harnesses/<harness>/<version>/`: the npm harnesses with `npm install --prefix`, Hermes with
   `git clone --branch <tag>` and `uv sync --frozen` into a virtual environment of its own. An install that is
   there already is used again.
2. **Fetches mukade**: on Linux the `mukade-Linux` artifact of the latest green Verify run of `develop`
   (`gh run download`), kept in `.live/mukade/run-<id>/`; on Windows, where Verify builds nothing, the
   portable zip of the latest release (`--release latest`).
3. **Makes a run folder** `.live/runs/<time>/`: a home for every process (`HOME`, `USERPROFILE`, the `XDG_*`
   folders), a `work` folder (a git repository of its own) where every session is filed, and one home per
   harness and role (`src/`, `dst/`, `chat/`). Each harness gets the isolation variables listed in
   `tests/live/harnesses.json` plus its store variable. The shell's store variables, API keys and the
   harnesses' own settings variables are removed.
4. **Seeds every source store** from [`fixtures/`](../fixtures): Claude Code, Codex, Pi and DeepSeek Harness by
   copying the recorded file into the store's layout; OpenCode through its own `session import`; Hermes by
   letting Hermes create its `state.db` and adding the fixture's rows. mukade must list the seeded session.
5. **Hops every source into every destination** (36 pairs): `mukade hop <src> <id> <dst> --root <src store>
   --dest-root <dst store> --cwd work`.
6. **Reads each result back with mukade**: `mukade list` names it and `mukade dump` reads its messages.
7. **Has the destination open it** with a command of its own:

   | destination | how it is confirmed | model |
   |---|---|---|
   | Claude Code | `claude -p --resume <id>` | the local mock |
   | Codex | `codex exec resume <id>` | the local mock (a `mock` provider in the store's `config.toml`) |
   | OpenCode | `opencode session list` names it in the work folder's project; `opencode session export <id>` | none |
   | Pi | `pi --export <file>` reads it back: same id, its messages | none |
   | Hermes | `hermes sessions export --session-id <id>` | none |
   | DeepSeek Harness | `dsh --profile headless --session-id <id>` | the local mock (a patch file) |

   A resume against the mock passes when the harness exits 0, prints the mock's answer
   (`MOCK-REPLY <n> messages`), and the request it sent carries the session's first prompt: the harness sent
   the history mukade wrote.
8. **Chat**: one instance per harness, launched with `mukade chat launch <harness>` into a room of its own, runs
   one turn against the mock. It passes when it joined the room and the line a host member wrote before it
   started reached the model. The chat data folder is a new folder in the system's temporary folder (chat
   refuses one inside a checkout), removed afterwards.
9. **Stops** what is left running (Hermes's gateway, by `hermes gateway stop`, then any process under `.live/`),
   and **reports**.

The **mock model** ([`tests/live/mock-model.mjs`](../tests/live/mock-model.mjs)) listens on `127.0.0.1` only and
answers the Anthropic Messages, OpenAI Responses and OpenAI Chat APIs with one short text. Every request is
logged in the run folder (`mock-requests.jsonl`).

## Reading the result

```text
source \ dest     claude_code     codex           opencode        pi              hermes          deepseek_harness
claude_code       pass            pass            pass            pass            pass            pass
...
chat:
  claude_code        pass         joined by the first prompt, and the host's message reached the model with it
  deepseek_harness   pass         joined by the first prompt, and the host's message reached the model with it
```

- **pass**: the hop, the read-back and the destination's own open all passed.
- **fail**: one of them failed; the lines under the matrix say which, and why.
- **not checked**: a step could not run: the source could not be seeded, OpenCode gave the work folder no
  project, a chat adapter does not exist, or a check needs a real model and `--models` did not get its key. A
  check that did not run is never a pass.
- **SETUP FAIL**: what kept the run from testing what it was asked to: a source that could not be seeded, no
  OpenCode project, or (`--latest`) a newest version that could not be looked up, so the pin was tested instead.
  Each one fails the run, even when every pair that ran passed.

The same is saved as `.live/reports/<time>.md` and `.json`, and in the run folder as `report.md`. Each pair keeps
its receipt, manifest and the commands' output in `.live/runs/<time>/out/<src>--<dst>/`.

The exit code is 0 when nothing failed, 1 when a pair, a chat scenario or the setup failed, 2 when the runner
itself could not run (an install, the mukade download, a Node older than 22.13), 130 when it was interrupted.

## Options

| option | what |
|---|---|
| `--mukade <path>` | test this binary (a local build, a downloaded one) |
| `--release <tag>` | test the `mukade.exe` of a GitHub Release, a `dev-<commit>` pre-release too (Windows; `latest`, the default there) |
| `--run-id <id>` | take the mukade of this Verify run instead of the latest green one (Linux) |
| `--latest` | install the newest version of each harness instead of the pinned one; the report lists both |
| `--models` | also resume with real models, with the keys set in your shell (`real_models` in the table) |
| `--from <ids>`, `--to <ids>` | only these sources, only these destinations (comma-separated harness ids) |
| `--no-chat` | leave out the chat scenarios |
| `--install-only` | install and fetch, run nothing |
| `--clean` | stop anything the runner left running and delete `.live/`; refused while a run is going |

```bash
node tests/live/run.mjs --latest
```

```bash
node tests/live/run.mjs --from claude_code --to opencode,pi
```

```bash
node tests/live/run.mjs --clean
```

### After a harness update

Run with `--latest`. A pair that passes with the pin and fails with the newest version is the update breaking
mukade. When the newest versions pass, raise the pins in `tests/live/harnesses.json` in the same change that
records the run.

### Real models

`--models` resumes against real providers, with the key each `real_models` entry names (`ANTHROPIC_API_KEY` for
Claude Code, `OPENAI_API_KEY` for Codex, `OPENROUTER_API_KEY` for the others): Claude Code, Codex and DeepSeek
Harness resume with it instead of the mock, and OpenCode, Pi and Hermes add a resume to their own model-free
check. Only those key variables are passed through. The chat scenarios do not run with `--models`. Each resume
is one short prompt and costs that.

### No tools

`node tests/live/no_tools.mjs --mukade <path> [--harness <ids>] [--keep]` checks `mukade ask --no-tools` on every
harness, against the mock model and with an MCP server configured: no request may offer a tool, and a harness
`mukade harnesses --json` marks unsupported must be refused before it starts. It uses the harnesses the runner
installed (`--install-only`) ([record](verification/no-tools-live.md)).

### System prompt

`node tests/live/system_prompt.mjs --mukade <path> [--harness <ids>] [--keep]` checks `mukade ask --system` on every
harness `mukade harnesses --json` says takes it its own way (`system.mode` is `native`), against the mock model: a
request must carry the text where the API puts the system's instructions, whole, and none as a user's message, with
and without `--no-tools`. It uses the harnesses the runner installed (`--install-only`)
([record](verification/system-prompt-live.md)).

## Isolation, and what it does not cover

- Every store, configuration file and session the harnesses write is under `.live/runs/<time>/`. Every harness
  process starts with `HOME` there, without the shell's store variables, settings variables or keys.
- OpenCode runs with `--standalone` everywhere: never your background service.
- One run at a time: a second runner, and `--clean`, refuse while the first holds `.live/run.lock`.
- Ctrl-C stops the run and what it started (exit 130). At the end of every run the runner stops what is left:
  Hermes's gateway (`hermes gateway stop`), then every process whose program lies under `.live/harnesses` or
  `.live/mukade`, or (Linux) whose `HOME` is in a run folder. A process that only names a path there, an editor
  or the shell that started the run, is left alone.
- The installs keep their caches in `.live/cache/` (npm's cache, uv's cache, and the Python uv installs for
  Hermes), so they write nothing in your profile either. The chat scenarios' data folder is the one thing
  outside `.live/`, in the system's temporary folder, removed when they end.
- The harnesses may still reach the network on their own (an update notice, a model catalog): the runner turns off
  what it knows how to (`DISABLE_AUTOUPDATER`, `PI_OFFLINE`, `HERMES_DISABLE_LAZY_INSTALLS`, …), it does not cut the
  network.
- `.live/` is in `.gitignore`. `--clean` removes all of it; runs accumulate until then.

## Keeping it right

- `tests/live/harnesses.json` must match Mukade's store catalog and `vago-core`'s program catalog:
  `tests/live_table.rs` (run by CI) checks `store.env`, `bin`, `exe_flag`, npm package name, and
  OpenCode's `extra_envs` isolation keys. Keep the catalogs and the table in sync.
- The runner is not run in CI: it installs about 4 GB of harnesses and may need keys.
- Records of runs: [2026-11-28](verification/2026-11-28-live-runner.md). The first run on Windows is step 19 of the
  [Windows checklist](verification/windows-checklist.md#19-the-live-runner-on-windows-20-min-most-of-it-the-installs-).

## Cross-application lifecycle

On Linux, with Python 3.11+, Node 24, npm, Git and uv, put the suite repositories next to each other. Build the CLIs with `cargo build -p mukade -p vago -p mukade-plugin-cli` in Mukade: `mukade plugins` runs the `mukade-plugin-cli` beside `mukade`. From Mukade run:

```sh
python3 tests/live/lifecycle.py --latest --sigrid ../sigrid \
  --mukade target/debug/mukade --vago target/debug/vago \
  --report /tmp/harness-run.json --update-docs
```

Each harness gets a temporary installation, Git marketplace, project, settings, cache and registry. The test discovers the exact executable through both apps, installs Sigrid, reopens the host, removes the plugin, then runs Mukade Sync through installation, a version update and removal, checking for an empty plan after each operation. It also starts a terminal or protocol session and checks shutdown. A command timeout or a surviving child fails the case. The runner continues to the other hosts and writes the outcome of each. The model-free tests use no account. Run one host with `--harness pi`, or supply a specific binary using `--bin antigravity=/absolute/path/to/agy`. DeepSeek needs pnpm alongside a supplied binary. Without `--latest` the six pinned packages are used. For Antigravity the runner uses Google’s current Linux manifest. On a download failure it reads the Homebrew cask, tries the build on Google Storage and then a matching GitHub release mirror. It verifies the independent Linux SHA-256 before extraction and also checks Google’s SHA-512 whenever the manifest was available. A checksum mismatch fails the run. The report records the download URL and digest.

`--latest` refreshes the record automatically. Use `--update-docs` on a pinned verification run to refresh the [compatibility record](verification/harness-support.md). The machine-readable report keeps the stage reached by a failed attempt. The [hops and chat runner](#live-tests-mukade-against-real-harnesses) tests native history and model requests separately.

From the same checkout, after `npm ci` in Mukade, run Sessions, Harnesses and Plugin Synthesis in Chromium:

```sh
CHROMIUM=/usr/bin/chromium python3 tests/live/processes.py node tests/live/gui.mjs .. target/debug/mukade
```

The Linux runner adopts and reaps orphaned descendants, including browser helpers. A living descendant after the shutdown grace period fails the test. The test holds a backend request open and checks that navigation and keyboard input still work in the common Imago/Sigrid shell. It also checks that a subsequent refresh completes. Plugin Synthesis recovers from an injected read error by retrying through the real CLI against a temporary registry. The other two views use its browser development transport.

The compatibility JSON records both the last attempt and the highest version that passed with a fresh installation. Concurrent single-host runs can update the same record. A run with `--bin` reports its results while keeping the fresh-install version history. Linux browser coverage and native Windows window coverage are tracked separately.

### On Windows

Nothing is compiled on the owner's machine: take the programs from a pre-release that `release.yml` built on
`develop` (`gh release download dev-<commit>`), and check each file's SHA-256 against the asset's digest
(`gh release view dev-<commit> --json assets`). Python 3.11+ and uv; the pseudoconsole steps need pywinpty, so run
the Python scripts with `uv run --no-project --with pywinpty python …`. Set `TMP` and `TEMP` to a drive with more than
1 GiB free: Mukade's chat service refuses a data folder on a fuller disk.

```powershell
# The seven harnesses' lifecycle, with the packaged CLIs
uv run --no-project --with pywinpty python tests/live/lifecycle.py --latest --sigrid ..\sigrid `
  --mukade <Mukade>\mukade.exe --vago <Mukade>\vago.exe --report <file.json>
# Each packaged app in its WebView2 window: responsiveness while a request is held, error and retry, timeout,
# cancel, close, and every process the test started gone (add --opencode <opencode.exe>). For Mukade the
# Harnesses page's finder too, the flows of Vago's former window: a broken vago.exe (VAGO_CLI) said and Retry, an
# update check held by the network that times out at curl's 10 s with vago and curl ended, the next check with the
# network back (it reads the real feeds), and a close during a held check
python tests/live/processes.py node tests/live/desktop.mjs --app mukade --release <Mukade folder> --report <file.json>
# Repeat for each launch adapter, with its executable directory and a separate report
uv run --no-project --with pywinpty python tests/live/chat_member.py --harness codex `
  --mukade <Mukade>\mukade.exe --bin <folder of codex.exe> --report codex.json
```

For [the chat round](verification/harness-regression-plan.md#chat-round), use a build with
`--start-now` and `--wait-for-mention`. Keep `mukade-chat.exe` beside `mukade.exe`. Run the command above
for `codex`, `claude_code`, `pi`, `opencode`, `hermes`, `deepseek_harness` and `antigravity`. Use the directory
of Hermes's installed environment executable. The runner sets up Codex and Hermes trust in temporary profiles.
If first activation fails, record the failure before diagnosing Hermes separately with `--hermes-enabled`.

The first launch starts a turn against the mock. The second must join within 12 seconds without calling the
model, start on the first direct mention and wake on a second one. Both use explicit CLI arguments for the mock.
On Windows the runner checks the desktop's `chat_members` response after a normal exit, while waiting, after
each reply and after Ctrl+C. A third launch in a separate process job is terminated while waiting. Within 12 seconds
its member must show `interrupted` and a departure time, and the same host must still be active.
A fourth waiting member is retired through the host's desktop command. The model must stay quiet. With Node 24,
`chat_reply.mjs` replays each real ledger up to the second mention and past its reply using the desktop code
and a simulated clock at 59,999 and 60,000 milliseconds.
Check the window's automatic prompt separately. On Windows the Antigravity case substitutes Python for `agy`
because a temporary home cannot isolate its conversations. Supply Python's directory as `--bin`. This checks
the hooks and room service only. Run the real CLI in a disposable OS account. Partial runs are marked
`partial` in the JSON report even when the script exits successfully.

The results of 10 December 2026 are in the [cross-application record](verification/2026-12-10-cross-application.md#windows-same-day).

For a dedicated Windows x64 VM, [`tests/live/windows-lab/accounts/`](../tests/live/windows-lab/accounts/README.md) adds
repeatable PowerShell and Node 24 playbooks across the pinned harnesses ([`lab-harnesses.json`](../tests/live/windows-lab/accounts/lab-harnesses.json)):
plugin lifecycle, maintenance, recovery, loopback session delivery and `.mp` benchmarks
([`PLAYBOOK.md`](../tests/live/windows-lab/accounts/PLAYBOOK.md), [`MP-WINDOWS.md`](../tests/live/windows-lab/accounts/MP-WINDOWS.md)),
the HTTP/CLI/local-GGUF connector suite ([`CONNECTOR-WINDOWS.md`](../tests/live/windows-lab/accounts/CONNECTOR-WINDOWS.md)),
WebView2 folder latency and 30-direction session transfers.
