# A separate app for the harnesses themselves

Status: proposed. Decided by the owner on 2026-12-08: "Io farei proprio un altro applicativo invece", after the
question "an app only to install and identify the harnesses on the system, install them also as portable copies,
or start them in a sandbox". Nothing is built. The app's name is open: **Kago** (籠, a basket or a cage, where the
agents are kept) is a working name only, and `kago` stands for its command line in this document.

## Problem Statement

Three apps of the suite each hold a part of what a computer's coding-agent programs are, and none of them owns it.

- Mukade identifies harnesses (`catalog/harnesses.json`, `src/exe.rs`, `src/detect.rs`, `src/detect/`) because it
  must find their stores to move sessions. Its desktop app also installs them (`src/serve/sandbox.rs`: the
  vendor's installer in a terminal, or an npm "sandbox" with a home of its own), although its guide says it
  installs none (`docs/usage.md:72-73`) and the installs were never run for real (`next.md:64`). Nothing pins a
  version, turns a self-updater off, updates or uninstalls.
- Mukade's live runner (`tests/live/run.mjs`, `tests/live/harnesses.json`) is the only tested install engine of the
  suite: exact versions, side by side, every home variable redirected. It is test tooling and ships to nobody.
- Muro manages plugins and calls itself "Harness manager", but installs no agent (Muro `README.md:102`). It finds
  harnesses and resolves Claude Code's executable only through the `mukade.exe` it bundles
  (Muro `crates/muro-desktop-runtime/src/cli.rs:108-131`).
- Shinatama designs its own copies of the agents (ADR-0012 v2, `program = own`, `home = box`: npm `--prefix` side
  by side, rollback, self-update blocked) and proved part of it on Windows (D16, 2026-10-28). It is not built.

So the knowledge of where a harness lives, how it is installed and how it is kept apart from the user's own copy
exists in three designs with no test that keeps them equal, and the feature a user asks for ("install Claude
Code as a portable copy, keep it updated, put my plugins in it, move my sessions into it") has no home.

## Solution

A new app of the suite, with one purpose: **the coding-agent programs on this computer**. It tells which harnesses
there are, where, in which version and with which home; it installs them on the system (through the vendor's own
installer) or as portable copies in a folder of their own; it updates, rolls back and removes the portable copies;
and it starts any of them in a box, a home of its own.

The suite then splits by what each app is about:

| app | about | one sentence |
|---|---|---|
| Kago | programs | which agents you have, and portable copies of them you can install, update and run apart |
| Mukade | sessions | continue a coding-agent session in a different harness |
| Muro | plugins | one plugin list for all your coding agents |
| Shinatama | work | run the agents side by side in tiled terminals |

Like Mukade and Muro, Kago is a library, a command line and a desktop window, in that order of importance: the
window is a client of the command line, and the command line of the library.

## What a portable copy is

An **instance** is a folder that describes itself, so that any app, and any copy of an app with its own data
folder, can use it from its path alone. Muro runs its bundled tools with a data folder of its own
(`MUKADE_DATA_DIR=<muro data>/mukade`), so a registry kept in one app's data folder is invisible to the others; the
folder itself is the handoff.

```
D:\Agents\claude-work\
  kago-instance.json        what this is: harness, current version, paths, variables (relative)
  versions\2.1.332\         the program, one folder per version (npm --prefix, or the vendor's binary)
  versions\2.1.340\
  home\                     the box: store, configuration, login, plugins
  cache\  tmp\              npm cache, NODE_COMPILE_CACHE, TEMP and TMP
  claude.cmd  (claude)      the launcher: sets the variables, runs the current version
```

`kago-instance.json` (schema `kago.instance/1`) holds relative paths only, so the folder can be moved or copied to
another drive, and is read forward-compatibly: an older reader ignores keys it does not know.

```json
{
  "schema": "kago.instance/1",
  "harness": "claude_code",
  "name": "claude-work",
  "current": "2.1.340",
  "versions": ["2.1.332", "2.1.340"],
  "executable": "versions/2.1.340/node_modules/@anthropic-ai/claude-code/bin/claude.exe",
  "home": "home",
  "env": {
    "CLAUDE_CONFIG_DIR": "home",
    "DISABLE_AUTOUPDATER": "1",
    "npm_config_cache": "cache/npm",
    "NODE_COMPILE_CACHE": "cache/node",
    "TEMP": "tmp", "TMP": "tmp"
  }
}
```

The executable is the native program where the package ships one (Claude Code's `bin\claude.exe` and Codex's
`codex.exe`: Shinatama D16), because Muro refuses `.cmd`, `.bat` and `.ps1` (Muro
`crates/muro-registry/src/native.rs:44-46`). A host that runs the instance sets `env` itself, or runs the launcher.

**Box** means a home of its own (store, configuration, login, caches), the meaning Mukade's "sandbox" and
Shinatama's "box" already have. It does not mean a security sandbox: confining what an agent may read, write or
reach on the network (AppContainer, a restricted token, Windows Sandbox, a container) is a later decision of its own
(see Open decisions).

## The command line

| command | what it does |
|---|---|
| `kago list [--json] [--scan <dir>]…` | every installation: the system's (catalog locations, variables, `PATH`), the instances it knows or finds, the stores a scan finds; one record each, with harness, kind (`system`, `instance`, `found`), executable, version, home, config, the variables a host must set |
| `kago describe <dir> [--json]` | one instance from its folder alone |
| `kago versions <harness> [--json]` | the versions the source offers (npm registry, release tags) and the one Kago has tested |
| `kago install <harness> --system` | shows the vendor's install command and, asked, runs it in a terminal; Kago never replaces or updates a system install |
| `kago install <harness> --into <dir> [--version <v>]` | a new instance; the tested version by default |
| `kago update <dir> [--to <v>]` | installs the version beside the others, checks that it starts, then switches `current` |
| `kago rollback <dir>` · `kago remove <dir> [--version <v>]` | back to the previous version · delete a version, or the whole instance after a confirmation |
| `kago run <installation> [-- <args>]` | starts it in a terminal with its variables (an instance in its box) |
| `kago env <installation> --json` | the variables a host sets to run it |

`list --json` answers `kago.installations/1`. A new key is not a breaking change; a removed or renamed one is a new
schema.

## The library and who uses it

The repository has one Cargo workspace with three crates.

- `kago-core`: the catalog of programs and homes (binary names and locations per OS, the home's variables and
  default, how a home is recognized on disk, the vendor's install command, the npm package, the tested version, the
  variables that turn a self-updater off), executable resolution and version reading, scanning, and reading an
  instance folder. No network, no install, a small dependency set.
- `kago-install` (or a feature of the core): installing, updating, rolling back and removing instances, writing the
  launcher and the marker, looking up versions.
- `kago` (the command line) and `apps/desktop` (the window).

| consumer | takes | how |
|---|---|---|
| Mukade | `kago-core` | a Cargo dependency on Kago's git tag. Mukade keeps what is about sessions: the store's layout inside a home, the lineage, the resume commands, the readers and writers. `mukade harnesses --json` keeps answering `mukade.harnesses/1`, now from `kago-core`; Mukade's window lists instances as hop destinations and installs nothing |
| Muro | the `kago` command line | bundled as it bundles `mukade.exe` today (the latest release, taken when Muro is built, Muro ADR-0023); `kago list --json` replaces `mukade harnesses --json` for discovery and executable resolution; a target gains `env`. Muro then bundles no Mukade |
| Shinatama | `kago-core` and `kago-install` | its `program = own` and `home = box` (ADR-0012 v2) become Kago instances, through an amendment of that ADR |

`.github/scripts/suite.mjs`, the same file in every app, moves Mukade's pin of `kago-core` to Kago's latest release,
as it moves `imago-shell` today.

## What moves out of Mukade

| Mukade today | where it goes |
|---|---|
| `catalog/harnesses.json`: `binary`, `store.env`, `store.default`, `config` | Kago's catalog |
| the same file: `store.layout`, `lineage`, `resume`, `interactive_*` | stays in Mukade (sessions), keyed by the same harness ids; a Mukade test checks that every Kago harness has a session entry or is declared unsupported |
| `src/exe.rs`, `src/detect.rs`, `src/detect/` (layout recognition becomes the catalog's "how a home is recognized") | `kago-core`; ADR-0001 is superseded |
| `src/serve/sandbox.rs`, `SandboxInstall`, `system_install_command` | `kago-install` |
| the install half of `tests/live/run.mjs` and `tests/live/harnesses.json` (pins) | Kago: its manual live install check; Mukade's live runner installs through `kago install --into` |
| the desktop's Install dialog, Scan this computer, Forget sandbox | Kago's window; Mukade's Harnesses page lists, runs and picks destinations |
| `src/serve/inventory.rs` | stays, reading `kago-core` |

The harness ids stay Mukade's (`claude_code`, `codex`, …); Muro keeps its own names and its mapping.

## The window

An Imago app on Sigrid's components only, like every app of the suite. A grid of harness cards (the system
installation, the instances, the copies a scan found), an inspector (executable, version, home, variables, the
versions installed, Update, Roll back, Remove, Run, Open folder), Install (system: the vendor's command, shown and run
on request; portable: harness, folder, version), Scan folder and Scan this computer. Updates are looked up when the
user asks; a background check and a tray are a later decision.

## Phases

Each phase ends with something usable and a check; none adds a heavy job to Verify.

1. **The repository.** The owner names the app and creates the repository. Kago gets the suite's files from Mukade:
   `AGENTS.md` rules, `.github/` (release, suite, verify with a Linux `checks` job and a Windows clippy job), the
   Imago and Sigrid pins. `suite.mjs` learns the `kago-core` pin.
2. **`kago-core`, no behaviour change.** The catalog's program half, `exe` and `detect` move to `kago-core`;
   Mukade depends on it. Gate: Mukade's whole Rust suite passes unchanged, `mukade harnesses --json` answers byte for
   byte as before, and Muro's test against the released Mukade still passes.
3. **Instances for Claude Code and Codex.** `kago install --into`, `describe`, `list`, `env`, `run`. Gate: a manual
   Windows proof with a pre-release, recorded under Kago's `docs/verification`: install both into a folder on another
   drive; add each to the released, unchanged Muro by hand (home and native executable) and apply one plugin; hop a
   session in with Mukade (`--dest-root`) and resume it; diff `%USERPROFILE%`, `%LOCALAPPDATA%`, `%TEMP%` and the
   global npm prefix before and after. Stop, or keep install without update, if a write lands outside the folder or
   Codex's self-update cannot be turned off (D16 left three channels open).
4. **Updates.** `versions`, `update`, `rollback`, `remove`; OpenCode, Pi and DeepSeek Harness instances once their
   launch without a `.cmd` is settled.
5. **The window.** Kago's desktop; Mukade drops its Install dialog, its sandbox operations and its own scan of the
   computer, and corrects `docs/usage.md:72-73`.
6. **Muro and Shinatama.** Muro bundles `kago` instead of `mukade`, reads `kago.installations/1`, adds an instance
   by its folder, and keeps `env` per target. Shinatama's ADR-0012 v2 is amended to use Kago's instances.

## Risks

- **Releases in a chain.** A change to where a harness lives reaches Muro after a Kago release, Mukade's pin move
  and release where Mukade is affected, and Muro's next build. Recipes and tested versions move within weeks
  (Claude Code 2.1.312 in D16, 2.1.332 in the live pins).
- **Mukade builds against another repository.** Its core depends on `kago-core`'s API; a breaking change there
  stops Mukade's build until Mukade adapts.
- **Three windows for one task**: install in Kago, plugins in Muro, sessions in Mukade. Accepted by the owner.
- **Portable is partial.** npm instances need the system's Node 22 or later at run time; Claude Code writes MCP logs
  under `%LOCALAPPDATA%` (D16); Antigravity CLI has no home variable and needs `USERPROFILE` redirected; Hermes has
  no verified install.
- **Supply chain.** The vendor's installers run with `irm | iex` and `ExecutionPolicy Bypass`, and npm runs
  install scripts. Instances install exact versions only and record the package's integrity value from the lockfile;
  nothing updates without a user action.
- **Names.** Muro's tagline "Harness manager" names what Kago now is.

## Open decisions for the owner

1. The name, and whether the repository is public like Mukade and Muro.
2. Box only, or also a security sandbox later (what the agent may touch on the system)?
3. Must an instance run on a computer without Node (Kago would bundle a Node runtime)?
4. Updates only on request, or a background check (Kago then needs a tray and autostart, or Muro's tray asks
   `kago` for them)?
5. Muro's tagline once Kago exists.
