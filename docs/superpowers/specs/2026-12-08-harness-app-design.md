# Vago: a separate app for the harnesses themselves

Status: proposed. Decided by the owner on 2026-12-08: "Io farei proprio un altro applicativo invece", after the
question "an app only to install and identify the harnesses on the system, install them also as portable copies,
or start them in a sandbox". Nothing is built. The owner named it **Vago** on 2026-12-08, after Vago Biotech in Oni,
the lab where the simulated-life dolls are built and repaired and the failed prototypes recycled: what this app does
with the agents' programs (install, update and roll back, remove).

Reviewed on 2026-12-08 against Mukade, Muro and Shinatama by four readers (the extraction from Mukade, Muro, Shinatama
and the suite's rules, the facts of a box); their findings are folded in below. A fifth reading, for completeness,
was stopped before it ended.

## Problem Statement

Four places in the suite each hold a part of what a computer's coding-agent programs are, and none of them owns it.

- Mukade finds harness programs and their stores (`catalog/harnesses.json`, `src/exe.rs`, `src/detect/`) because it
  must find the stores to move sessions. Its desktop app also installs them (`src/serve/sandbox.rs`: the vendor's
  installer in a terminal, or an npm "sandbox" with a home of its own), although its guide says it installs none
  (`docs/usage.md:72-73`) and the installs were never run for real (`next.md:64`). Nothing pins a version, turns a
  self-updater off, updates or uninstalls.
- Mukade's live runner (`tests/live/run.mjs`, `tests/live/harnesses.json`) is the only tested install engine of the
  suite: exact versions, side by side, on Linux. Its harness runs redirect every home variable; its installs
  redirect only the caches. It is test tooling and ships to nobody.
- Muro manages plugins and calls itself "Harness manager", but installs no agent (Muro `README.md:102`). It finds
  harnesses, resolves Claude Code's and Codex's executables and reads Claude Code's default folder only through the
  `mukade.exe` it bundles (Muro `crates/muro-desktop-runtime/src/cli.rs:108-131`).
- Shinatama has its own program discovery (`crates/adapter/src/catalog.rs`, `KNOWN_PROGRAMS`) and runs Claude Code's
  system program in a box of its own (System + Box, built). Its own copies of the programs (ADR-0012 v2,
  `program = own`: npm `--prefix` side by side, rollback, self-update blocked) are designed and partly proved on
  Windows (D15 to D19), not built. It leaves store layouts to Mukade.

So where a harness's program lives, how it is installed and how it is kept apart from the user's own copy exist in
four places with no test that keeps them equal, and what a user asks for ("install Claude Code as a portable copy,
keep it updated, put my plugins in it, move my sessions into it") has no home.

## Solution

A new app of the suite, with one purpose: **the coding-agent programs on this computer**. It tells which harness
programs there are, where and in which version; it installs them on the system (through the vendor's own installer)
or in a box; it updates, rolls back and removes the programs it installed; and it runs any of them in a box.

| app | about | one sentence |
|---|---|---|
| Vago | programs | which agents you have, and boxes to install, update and run them apart |
| Mukade | sessions | continue a coding-agent session in a different harness |
| Muro | plugins | one plugin list for all your coding agents |
| Shinatama | work | run the agents side by side in tiled terminals |

Like Mukade and Muro, Vago is a library, a command line and a desktop window, in that order: the window is a client
of the command line, and the command line of the library.

What stays where:

- **Programs** (where a harness's executable is, its version, its vendor installer, its npm package, the variables
  that move its whole home and turn its updates off, its background services): Vago.
- **Stores** (where the sessions are inside a home, their layout, how a store is recognised on disk, lineage,
  resume): Mukade. Recognising a store needs its sessions (`src/detect/` counts `projects/*/*.jsonl`, opens Hermes's
  and agy's databases with rusqlite), so `src/detect/`, `scan`, `locate` and ADR-0001 stay in Mukade.
- **Plugins**: Muro. **Panes and placement**: Shinatama.

## What a box is

A **box** is a folder with a home of its own (store, configuration, login, caches) and, if the user chose so, the
harness's own program in several versions. It is the meaning Shinatama's "box" has (ADR-0012 v2), and what Mukade's
desktop calls a "sandbox" today. It is not a security sandbox: confining what an agent may read, write or reach on
the network is a later decision (Open decisions). Vago does not call it an "instance": in Shinatama an instance is a
running agent in one pane.

Two kinds, following Shinatama's two choices per agent:

- **System program, own home**: the user's own installation runs in the box. Shinatama's default.
- **Own program, own home**: Vago installs the program into the box.
- Own program with the system home is never made, and never returned: `vago env`, `vago list` and `vago run` never
  give a box's own program without the box's variables (Shinatama ADR-0012 v2, INV-001).

```
D:\Agents\claude-work\
  vago-box.json             what this is (relative paths, typed variables)
  versions\2.1.332\         own program only: one folder per version (npm --prefix, or the vendor's binary)
  versions\2.1.340\
  home\                     store, configuration, login, plugins
  cache\  tmp\              npm cache, NODE_COMPILE_CACHE, TEMP and TMP
  claude.cmd  (claude)      the launcher: clears inherited relocating variables, sets the box's, runs the program
```

`vago-box.json`, schema `vago.box/1`:

```json
{
  "schema": "vago.box/1",
  "requires": ["program", "env", "unset"],
  "harness": "claude_code",
  "name": "claude-work",
  "home": "home",
  "last_location": "D:\\Agents\\claude-work",
  "program": {
    "kind": "own",
    "current": "2.1.340",
    "versions": ["2.1.332", "2.1.340"],
    "argv": ["versions/2.1.340/node_modules/@anthropic-ai/claude-code/bin/claude.exe"],
    "runtime": null
  },
  "env": {
    "CLAUDE_CONFIG_DIR": { "path": "home" },
    "CLAUDE_CODE_TMPDIR": { "path": "tmp" },
    "TEMP": { "path": "tmp" }, "TMP": { "path": "tmp" },
    "NODE_COMPILE_CACHE": { "path": "cache/node" },
    "npm_config_cache": { "path": "cache/npm" },
    "npm_config_update_notifier": { "value": "false" },
    "DISABLE_AUTOUPDATER": { "value": "1" },
    "DISABLE_UPDATES": { "value": "1" },
    "CLAUDE_CODE_SKIP_MCP_DEBUG_LOG_FILES": { "value": "1" }
  },
  "unset": ["CLAUDE_SECURESTORAGE_CONFIG_DIR"],
  "home_files": [],
  "services": []
}
```

- `program.kind` is `own` or `system`. A `system` box names no executable: a host resolves the system program with
  `vago list --system <harness>` at launch, and Vago never writes to it.
- `argv` is the program and its leading arguments, relative to the folder: the native executable alone for Claude Code
  (`bin\claude.exe`, put there by the package's postinstall, so never `--ignore-scripts`; D16), Codex (the one
  `codex.exe` found under the version after the install, recorded then) and OpenCode (`opencode.exe`, copied by its
  postinstall); `node` and the package's script for Pi and DeepSeek Harness, with `runtime` naming the Node they need.
- `env` values are typed: `{"path": …}` is resolved against the folder, `{"value": …}` is literal. `unset` lists
  inherited variables a host clears first (the live runner's `STRIP_PREFIXES` does the same).
- `home_files` records what Vago wrote into the home that variables cannot say: Codex's `config.toml` keys
  (`cli_auth_credentials_store = "file"`, so the login is `home\auth.json` and not the Windows Credential Manager;
  `check_for_update_on_startup = false`), OpenCode's plugin that gives the programs it starts back the user's `XDG_*`
  (D17).
- `services` names what the harness leaves running after its command exits and how to stop it (OpenCode's
  `serve --service`, Codex's app-server daemon with its own update loop, Hermes's gateway).
- A reader refuses a box whose `requires` names a key it does not know, rather than ignoring a launch key. Other new
  keys are ignored.
- The variables come from one per-harness recipe in Vago's catalog, taken from Shinatama's box (functional design
  5.14 and its launch code), not from Mukade's sandbox, which sets fewer. Whether `HOME`, `USERPROFILE`, `APPDATA` and
  `LOCALAPPDATA` are redirected follows Shinatama's recipe per harness. `CLAUDE_CODE_SKIP_MCP_DEBUG_LOG_FILES` is
  untested (Shinatama D19), and what Codex's `codex.js` wrapper sets (`CODEX_MANAGED_BY_NPM`, the `PATH` entry for
  `rg.exe`) is to be copied into `env` once read.

Rules of a box:

- **Private.** `vago new` makes the folder with a current-user-only ACL (0700 on macOS and Linux) before it writes a
  file: the home holds the login as a plain-text file. `describe`, `list` and `run` report `"private": false` for a
  broader ACL, and `run` then refuses and names the fix (Shinatama INV-006 refuses such a home too).
- **Short.** Each harness has a `home_path_limit` in the catalog. Codex's daemon socket must stay under about 108
  characters (Shinatama D15: a 163-character path broke it), so `new` refuses a folder that is too deep.
- **Not movable yet.** The marker's paths are relative, but the harness writes absolute ones into its home: Claude Code
  records each plugin's folder (Muro then shows them missing), a local marketplace keeps its path, macOS names
  Claude's Keychain entry after the folder, Codex's thread index keeps rollout paths [unverified: absolute], a Pi fork
  names its parent's file. A box therefore stays where it was made. `describe` compares `last_location` and reports
  `"moved": true`. A `vago move` comes later, per harness, after a test of plugins, resume and login. A copied folder
  is a new box holding a copy of the login and of every session id.
- **Some logins live outside.** Codex's MCP OAuth tokens always go to the keyring (`Codex MCP Credentials`); on macOS
  Claude Code's login is in the Keychain. Vago lists these as known, outside the box.

## The command line

| command | what it does |
|---|---|
| `vago list [<harness>] [--system] [--json]` | the programs and boxes: the system installation of every harness of the catalog (one record each, even when not installed), and the boxes Vago knows. `--system` gives the system records only |
| `vago describe <dir> [--json]` | one box, from its folder alone |
| `vago versions <harness> [--json]` | the versions the source offers (npm registry, release tags), and `install_tested`: the one Vago's own install check passed. Each host keeps its own qualified range (Shinatama runs other versions Degraded) |
| `vago install <harness> --system` | shows the vendor's install command and, asked, runs it in a terminal. Vago never replaces, updates or removes a system install |
| `vago new <dir> <harness> [--own [--version <v>]]` | makes a box; with `--own` installs the program in it, running npm with the box's whole environment (OpenCode's postinstall runs `opencode --version`) |
| `vago update <dir> [--to <v>]` | stops the box's services, installs the version beside the others, runs `<program> --version` in the box's environment and checks it names the version, copies the home's databases (`opencode.db`, Codex's `state_*.sqlite`, Hermes's `state.db`) beside the old version, then switches `current`. It shows the size of the versions kept |
| `vago rollback <dir>` | back to the previous version, restoring the databases copied before the switch, or saying that the older version may not open a home the newer one migrated |
| `vago remove <dir> [--version <v>]` | refuses `current` and any version a process is running (Windows locks it: D16); the whole box after a confirmation, saying that hosts listing it (Muro) keep it until removed there |
| `vago run <installation> [-- <args>]` | starts it in a terminal in its box (OpenCode with `run --standalone` where it can) |
| `vago env <installation> --json` | the variables a host sets to run it: absolute values, without the home variable, which a host such as Muro sets from the root itself |
| `vago --identity [--json]` | `{name, version}`, as Muro's build checks a bundled tool |

`list --json` answers `vago.installations/1`. A record holds `harness` (Mukade's ids), `kind` (`system` or `box`),
`name` (a box's included, e.g. "Claude Code (claude-work)"), `box` (its folder, or null), `executable` {path} (null
when absent, or for a box with the system program before it is resolved), `version`, `home`, `config` {path, source,
default}, `env`. `config.path` is the plugin configuration folder: for Antigravity, `<home>/.gemini/config`. A new key
is not a breaking change; a removed or renamed one is a new schema.

## The library and who uses it

The repository is one Cargo workspace:

- `vago-core`: the catalog of programs (display name; binary name, locations per OS and beside a store; the `config`
  folder; a `home` section with the variables that move the whole home; the vendor install command; the npm package;
  `install_tested`; the box recipe; services; `home_path_limit`), executable resolution and version reading, and
  reading a box. It recognises a program by its executable and a box by `vago-box.json`; it opens no database and
  needs no rusqlite. No network, no install, a small dependency set. It keys harnesses by string ids and parses an id
  it does not know without failing.
- `vago-install`: making boxes, installing, updating, rolling back and removing, with its own process runner, error,
  terminal and lock code.
- `vago` (the command line) and `apps/desktop` (the window, `vago-ui`).

| consumer | takes | how |
|---|---|---|
| Mukade | `vago-core` | a Cargo dependency pinned by tag, moved by hand on `develop` once Mukade has adapted (below). Mukade keeps `HarnessId`, `mukade::catalog` (its store half and today's functions), `mukade::harnesses`, `harness_json` and `mukade.harnesses/1`. It re-exports the `vago-core` it was built with as `mukade::vago` |
| Muro | the `vago` command line | bundled as it bundles `mukade.exe` today (the latest production release, taken when Muro is built, Muro ADR-0023), in place of Mukade |
| Shinatama | `vago-core`, `vago-install` | through `mukade::vago`, or pinned at the same reference as Mukade's, both pins moved in one commit; Cargo treats two references of one git crate as two crates |

The repository is public, like Mukade and Muro: Mukade's Verify fetches `vago-core` from git without credentials,
`suite.mjs` reads releases with each repository's own token, and Muro's build downloads `vago.exe`.

`vago-core` is not a suite library: `.github/scripts/suite.mjs` stays as it is (its Cargo half moves `imago-shell`
only, and must stay the same file in every app), and Mukade moves its pin by hand. Automating it later means a
coordinated rewrite of `suite.mjs`, `suite.yml` and the AGENTS.md rule in every repository, moving within one major
version and skipping a repository with no readable release.

## What moves out of Mukade

| Mukade today | where it goes |
|---|---|
| `catalog/harnesses.json`: `display`, `binary.name`, `binary.locations`, `binary.beside_store`, `config`, plus a new `home` section (today `SandboxInstall.env`), the npm package and the updater switches | Vago's catalog |
| the same file: `store.*` (`env`, `default`, `default_on`, `root_is_a_file`, `env_is_mukades_own`, `layout`), `binary.flag`, `binary.env`, `lineage`, `resume`, `interactive_*` | stays in Mukade. `mukade::catalog` reads both halves. A Mukade test checks that each harness's store default lies inside Vago's home default, and both directions of the ids: every `HarnessId` has a Vago program entry, and every Vago id parses or is on Mukade's "unsupported" list. Adding a harness to Vago never requires a Mukade change |
| `src/exe.rs`: `binary_name`, `on_path`, `spawnable`, `is_batch`, `first_version`, npm `package_version`, `resolve_source` | `vago-core`, with the override variable as a parameter (`MUKADE_*_EXE` stays Mukade's, reported as source `environment`) and `version_of_in(exe, cache)` where the caller names its cache folder |
| `src/exe.rs`: `run_*`, `stop_on_signals`, `kill_tree`; `src/cache.rs`, `src/portable.rs` | stay in Mukade |
| `src/detect/`, `scan`, `locate`, ADR-0001 | stay in Mukade. A scan counts `vago-box.json` as evidence through `vago-core` |
| `Harness::sandbox_install` and `system_install_command` (six adapters), `src/serve/sandbox.rs` | leave the trait and Mukade in phase 5. `sandbox.rs` is built on Mukade's serve layer and its layout (`app\` + `home\`) is not a box's, so Vago writes its install anew. Sandboxes recorded in `mukade-data/sandboxes.json` are listed as before until then, then shown with a note to make them again in Vago |
| `src/serve/inventory.rs` | keeps binary, version and store, reading `vago-core`; loses `install_command` and `sandbox_package` in phase 5 (and the desktop's `types.ts` fields and Install dialog). Scan this computer stays: it finds stores |
| the live runner's install half and its pins | stay in Mukade: the pins are the versions Mukade's readers and writers were proved against. When Vago installs all six harnesses on Linux and Windows, the runner calls `vago new --own --version <Mukade's pin>` with the pin passed explicitly, and `tests/live_table.rs` checks its variables against `vago-core`'s home section |

## Mukade and a box

A hop into a box must write into the box's store and resume with the box's program and variables. Today
`--dest-root <box>` with an empty home finds nothing, takes the folder itself as the store, finds no
`versions\…\claude.exe` beside it and resumes with the system program (`src/cli.rs:1836-1881`, `src/detect/engine.rs`).
So, released before the box gate (phase 3): `locate_root` and the hop destination first ask `vago-core` to describe the
path and its parent. When a box is there:

- the store is the harness's store inside `home` (Mukade's store default made relative to Vago's home default);
- the engine is the box's program (`argv`), or the system program for a `system` box;
- every spawn of that installation (resume, ask, models, project lookup) gets the box's `env` and `unset`.

Mukade's Harnesses page keeps the box folders the user added in Mukade's data folder, so a box is a hop destination
before its first session.

## Muro and a box

- Muro reads two forms: `vago list --system [<harness>] --json`, one record per harness kind, for `discover_one`,
  `resolve_executable` and the MCP placement (which judges `config.default`); and `vago list --json`, every
  installation, for Add harness. Its AI runs (adaptation, project runs, simulate) keep using the system installation;
  letting them run in a box is a later decision.
- A target of a box stores the box folder. Before each operation Muro takes the executable, root and variables from
  `vago describe <dir> --json`, so an update, a rollback or a removal is followed without editing the target. Muro
  never reads `vago-box.json` itself: it talks to a suite tool only through the JSON the tool prints (Muro
  AGENTS.md:711-717).
- Muro composes a target's environment in one function of `muro-registry` (the kind's variable, then the target's
  `env`), used by `native::run`, the Hermes install and `mcp_server::run`; `validate_target` accepts only string
  values with absolute paths; `target_identity` includes `env`. Targets keep their keys: two Claude Code targets
  (system and box) already fit.
- A target whose root no longer exists is shown as "folder missing", and the overlap check skips it: today one missing
  root makes `save_target` fail for every target (`service.rs:1016-1038`).
- Bundling: Vago's release carries `Vago-<version>-windows-x64.zip` with `Vago/vago.exe`, `Vago/vago-ui.exe` and
  `Vago/LICENSE`. Muro's `desktop_tools.py` and `desktop_package.py` take `vago.exe` in place of `mukade.exe` and probe
  `vago list --system claude_code --json`. Muro's AGENTS.md, ADR-0023 (an amendment), README and
  `docs/desktop-cli.md` name Vago as the bundled tool.

## Shinatama and a box

- Shinatama keeps its placement per agent and its per-instance plugin sets (one set per tab, on one home).
  `agents.<agent>.home` can name one Vago box, registered as a new store-root kind (`vago`, read and write).
- That is code, not only an ADR amendment: `crates/state/src/store_roots.rs` (where a box lives, the check of its base
  folder) and `crates/engine/src/launch.rs` (placement); `crates/adapter/src/catalog.rs` gives way to `vago-core`;
  `program = own` becomes `vago-install`.
- More than one box per agent in Shinatama needs the owner to reopen ADR-0012's "home and write destination are per
  agent, not per instance".

## The window

An Imago app on Sigrid's components only. A grid of harness cards (the system installation, the boxes), an inspector
(program, version, home, variables, the versions kept and their size, Update, Roll back, Remove, Run, Open folder),
Install (system: the vendor's command, shown and run on request), New box (harness, folder, system or own program,
version). Updates are looked up when the user asks.

## Phases

Each phase ends with something usable and a check; none adds a heavy job to Verify, and what only Windows can prove is
a manual run recorded under `docs/verification`.

1. **The repository.** The owner creates `acaprino/vago`, public. Take `release-plan.yml`, `release-desktop.yml`,
   `release-publish.yml`, `verify.yml`, `build.mjs` and `release.mjs` from `acaprino/suite-ci`'s template, and
   `suite.yml` and `suite.mjs` byte-identical from any app. Write Vago's own `release.json`, `verify.json` (the
   `checks` job on ubuntu-latest, the `windows` clippy job), `suite.json` and the build list of `release.yml`. Create
   `main` and `develop` with `main`'s ruleset. Add the `imago` block to `package.json` and `sigrid-check.config.json`
   with `own-class`. Add Vago to the app lists of `suite.yml`, `suite.mjs` and every app's AGENTS.md, and to the
   repositories a Sigrid or Imago release dispatches `suite-release` to [unverified: that list lives in Sigrid and
   Imago]. Publish v0.1.0 from `main` before anything pins or bundles Vago.
2. **`vago-core`, no behaviour change.** The program half of the catalog and of `exe.rs` move to `vago-core`; Mukade
   depends on it. Gate:
   - before the move, a golden test in Mukade's `tests/cli.rs` runs `harnesses --json` with a fixed `PATH`, `HOME`, a
     `MUKADE_CLAUDE_EXE` launcher and `MUKADE_DATA_DIR`, compares the whole output, and is extended to the fields Muro
     reads for the six harnesses it manages; it passes unchanged after the move;
   - Mukade's integration tests pass with only `use` paths changed, except `ADAPTER_FILES` in `tests/architecture.rs`
     and `tests/live_table.rs`, changed in the same commit and named in its message; unit tests move with their code;
     `docs/architecture.md`, "Adding a harness", is rewritten for the two repositories;
   - Shinatama builds and passes its tests at the new Mukade revision;
   - after Mukade's release, a `dev-<commit>` pre-release of Muro is started by hand and its `request discover` run
     once on Windows, recorded in Muro (no CI runs Muro's Windows test of the released Mukade).
3. **Boxes for Claude Code and Codex.** `vago new` (system and own program), `describe`, `list`, `env`, `run`, the
   ACL and path checks, Codex's `home_files`; and Mukade's change above, released first. Gate, a manual Windows run
   with pre-releases, recorded under Vago's `docs/verification`:
   - make a box of each on another drive; the folder's ACL lists only the current user (icacls);
   - sign in per box, restart, check `auth status` / `login status`, and list Credential Manager entries before and
     after;
   - add each to the released, unchanged Muro by hand (root and executable) and apply one plugin, with `muroctl`
     started from a shell holding `vago env` without the home variable;
   - hop a session in with Mukade and resume it;
   - run `codex update` from the box: `%LOCALAPPDATA%\Programs\OpenAI\Codex`, `~\.codex` and the global npm prefix
     stay unchanged;
   - diff `%USERPROFILE%`, `%LOCALAPPDATA%`, `%TEMP%` and the global npm prefix around `vago run` and around Muro's
     apply separately.

   Stop, or keep boxes without own updates, on an unknown write outside the folder, or any write that touches
   credentials, sessions or the user's configuration. Known leaks are recorded and shown, and the box stays usable
   (Shinatama INV-011): Claude Code's MCP logs under `%LOCALAPPDATA%\claude-cli-nodejs\Cache` (D19), Claude's
   fswatch probe without `TEMP`, Codex's `~\.sbx-denybin`.
4. **Updates, and more harnesses.** `versions`, `update`, `rollback`, `remove`, services stopped first. OpenCode once
   its service and its `XDG_*` plugin are handled (its native launch is settled); Pi as `node` and its script (D16);
   DeepSeek Harness likewise. Hermes needs uv, a Python kept in the folder (`UV_PYTHON_INSTALL_DIR`),
   `HERMES_DISABLE_LAZY_INSTALLS=1` and its gateway stopped: the live runner's recipe (git tag + `uv sync --frozen
   --no-dev`, Python 3.14) is verified on Linux only. Antigravity CLI waits for one recorded run: Mukade (verified)
   and Muro (a probe of agy 1.5.19) disagree on whether `USERPROFILE` moves its store, and a box made by `USERPROFILE`
   also hides the user's git, ssh and npm configuration from the programs agy runs.
5. **The window.** Vago's desktop. Mukade drops its Install dialog, its sandbox operations, `sandbox_install` and
   `system_install_command`, and corrects `docs/usage.md:72-73`.
6. **Muro and Shinatama.** Starts once a production release of Vago answers `vago.installations/1`: Muro and Shinatama
   as described above.

## Risks

- **Releases in a chain.** A change to where a harness lives reaches Muro after a Vago release and Muro's next build;
  where Mukade is affected, after Mukade's pin move and release too. Recipes and tested versions move within weeks
  (Claude Code 2.1.312 in D16, 2.1.332 in Mukade's live pins, 2.1.322 tried in Shinatama).
- **Mukade builds against another repository.** A breaking change of `vago-core` stops Mukade's build until Mukade
  adapts; the pin moves by hand for that reason.
- **Three windows for one task**: a box in Vago, plugins in Muro, sessions in Mukade. Accepted by the owner.
- **Node.** Installing and updating need npm (Node 22 or later). Claude Code, Codex and OpenCode then run their native
  binary without Node; Pi needs Node 22.19.0 or later at run time, DeepSeek Harness `^22.19.0 || >=24`.
- **Self-updates.** Claude Code is off only with both `DISABLE_AUTOUPDATER` and `DISABLE_UPDATES` (D16). Codex has
  three channels (a startup check, `codex update`, the daemon's loop) and none is proven off. A Codex run without its
  `codex.js` wrapper may take the standalone update route [unverified]. OpenCode's switch is uncertain: D16 saw
  `OPENCODE_DISABLE_AUTOUPDATE=1`, the live runner writes `"autoupdate": false`; one is chosen and the runner matched.
- **Leaks.** Known writes outside a box are listed in phase 3. Pi, OpenCode and DeepSeek Harness read the user's
  skills unless their switches are set (Shinatama D15). Codex's elevated Windows sandbox is never offered in a box.
- **Store migration.** A newer version may migrate the home's store on first open (OpenCode 2.x migrates its v1
  tables once); D16 proved rollback only between adjacent versions of Claude Code, Codex and Pi.
- **Supply chain.** The vendor's installers run with `irm | iex` and `ExecutionPolicy Bypass`, and npm runs install
  scripts (Claude Code's postinstall is needed). Boxes install exact versions only, and record the package's
  integrity from the lockfile; nothing updates without a user action.
- **Names.** Muro's tagline "Harness manager" names what Vago now is.

## Open decisions for the owner

1. A security sandbox later (what an agent may touch on the system), or boxes only?
2. Must a Pi or DeepSeek Harness box run on a computer without Node (Vago would bundle a Node runtime)?
3. Updates only on request, or a background check (Vago then needs a tray and autostart, or Muro's tray asks `vago`)?
4. Muro's AI runs inside a box (AI settings per target), or on the system installation only?
5. More than one box per agent in Shinatama (reopening ADR-0012's per-agent rule)?
6. Muro's tagline once Vago exists.
