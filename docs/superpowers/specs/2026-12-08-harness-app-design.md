# Vago: find, install and keep the coding-agent harnesses

Status: proposed, nothing is built.

- 2026-12-08, the owner decided on a separate app ("Io farei proprio un altro applicativo invece") and named it
  **Vago**, after Vago Biotech in Oni, the lab where the simulated-life dolls are built, repaired and recycled.
- 2026-12-08, the owner narrowed the first version: no security sandbox for now; "un semplice installer e finder di
  sistema delle harness, a riga di comando ma anche interfaccia grafica, che permette di installare, ripristinare,
  pulire, resettare o installare in un formato portable con un launcher suo, un ambiente autonomo, isolato, dove per
  isolato intendo non a livello di sistema ma in una cartella portable". This document is that version.
- 2026-12-08, the owner settled three of its open decisions ("Sì alle prime 3"): reset keeps the login by default;
  portable copies of Pi and DeepSeek Harness carry their own Node; a portable Codex is offered only if phase 5's gate
  passes. They are recorded under "Decided" at the end.
- 2026-12-08, the owner changed the first of them: "il reset cancella tutto subito, no backup". Reset deletes the
  home, login included, with no copy kept and no undo.
- The facts per harness (install methods, how to tell them apart on disk, uninstall, repair, updates and their
  switches, what a home holds and what of it is disposable, portable recipes, open questions) are in
  [2026-12-08-vago-harness-facts.md](2026-12-08-vago-harness-facts.md), collected on 2026-12-08 from the vendors' pages
  and from Mukade's, Muro's and Shinatama's records. A rule below that names a harness's file or switch takes it
  from there; a fact marked [U] there is unverified, and Vago does not act on it until a recorded run verifies it.
- An earlier draft (boxes with the system program, Shinatama's placement, `vago-box.json`) was reviewed by four
  readers against Mukade, Muro and Shinatama; what still applies (the extraction from Mukade, Muro's bundling, the
  repository's rules) is kept below.

## Problem Statement

Four places in the suite each hold a part of what a computer's coding-agent programs are, and none of them owns it.

- Mukade finds harness programs and their stores (`catalog/harnesses.json`, `src/exe.rs`, `src/detect/`) because it
  must find the stores to move sessions. Its desktop app also installs them (`src/serve/sandbox.rs`: the vendor's
  installer in a terminal, or an unpinned npm "sandbox" with a home of its own), although its guide says it installs
  none (`docs/usage.md:72-73`) and the installs were never run for real (`next.md:64`). Nothing pins a version, turns a
  self-updater off, repairs, cleans, resets or uninstalls.
- Mukade's live runner (`tests/live/run.mjs`) is the only tested install engine of the suite: exact versions, side by
  side, on Linux. It is test tooling and ships to nobody.
- Muro manages plugins and calls itself "Harness manager", but installs no agent (Muro `README.md:102`). It finds
  harnesses only through the `mukade.exe` it bundles (Muro `crates/muro-desktop-runtime/src/cli.rs:108-131`).
- Shinatama has its own program discovery (`crates/adapter/src/catalog.rs`, `KNOWN_PROGRAMS`) and a designed, not
  built, private copy of a program (ADR-0012 v2, `program = own`).

What a user asks for ("which agents do I have and where", "install Codex", "Claude Code is broken, fix it", "free the
space its logs take", "start Pi from zero", "give me a Claude Code in a folder of its own, with its own login, that
never touches my main one") has no home.

## Scope of the first version

In:

- **Find** every harness installation on the computer: the copies on the system (each with its install method,
  version, executable and home) and the portable copies Vago knows or finds.
- **On the system**, through the vendor's own method: install, update, repair, clean, reset, uninstall.
- **Portable**: install a harness into one folder that holds its program, its runtime when it needs one, its home and
  a launcher; then update, roll back, repair, clean, reset and remove it. The folder works without Vago.
- A command line and a window, the window being a client of the command line.

Out, each a later decision:

- A security sandbox (confining what an agent may read, write or reach). A portable copy is kept apart by its
  variables, not confined: the programs the agent runs (git, ssh, the shell, npm) see the user's real profile.
- A portable copy that runs the system program with a private home (Shinatama's "System + Box").
- Shinatama's use of Vago.
- Moving a portable folder to another place or computer: Vago detects it and says what breaks (below).
- Background update checks: updates are looked up when the user asks.

## Words

- **Harness**: a coding agent known to the catalog (Claude Code, Codex, OpenCode, Pi, Hermes, DeepSeek Harness,
  Antigravity CLI), by Mukade's ids (`claude_code`, `codex`, `opencode`, `pi`, `hermes`, `deepseek_harness`,
  `antigravity`).
- **Installation**: one copy of a harness's program, with the home it uses. A **system** installation was put there by
  a vendor method (native installer, npm global, WinGet, Homebrew, a package repository, a vendor's managed or source
  installer); several can exist for one harness and share one home. A **portable** installation is a folder made by
  Vago.
- **Home**: the folder (and for Claude Code the `.claude.json` beside it) where a harness keeps its login,
  configuration, sessions, plugins, caches and logs.
- **Repair** is what the owner called "ripristinare": the program is reinstalled at the same version, the home is not
  touched. Going back to the previous version of a portable is `rollback`. A reset cannot be undone.

## Operations

| operation | on a system installation | on a portable installation |
|---|---|---|
| install | the vendor's method for this OS (a choice when there are several), at the latest or a given version | a version folder in a new folder, plus runtime, home, launcher and marker |
| update | the vendor's update for the method found (`claude update`, `npm install -g <package>@latest`, the standalone script again, `pi update`, `hermes update`, `agy update`, `winget upgrade`, `brew upgrade`) | the new version beside the current one, checked, then switched |
| repair | the same version again by the same method | the current version reinstalled into a fresh folder, checked, then swapped |
| rollback | no: the vendor keeps no previous version Vago can name | back to the previous version folder |
| clean | delete what the catalog marks disposable and verified, in the home and outside it | the same, plus the portable's caches, temporary folder and versions older than the previous one |
| reset | delete the home, login included, and leave a fresh one; no copy is kept | the same inside the folder |
| uninstall | the vendor's uninstall for the method found; the home stays | delete the folder |
| run | start it in a terminal | start its launcher in a terminal |

Every operation that changes something follows the same rules:

- **A plan first.** The command computes what it will run, write, move and delete, with sizes, and prints it;
  `--dry-run` stops there, `--json` prints it as JSON for the window. Without `--yes` it asks before acting.
- **Not while it runs.** It refuses while a process of that installation is running (its executable path, or under a
  portable's folder; Claude Code's `sessions/<pid>.json`; a shared home in use by another program, such as the Codex
  desktop app or the Antigravity IDE) and names the processes.
- **One at a time.** A lock per system harness in Vago's data folder, and one per portable in its `.vago\` folder.
- **User data is deleted only by three operations**, each after its plan is shown and confirmed: `clean` (verified
  disposable entries only), `reset` (the whole home, no copy kept) and removing a portable. Nothing else deletes.
- **No elevation.** Vago runs nothing as administrator or with sudo. A method that needs it (apt, dnf) is shown as a
  command for the user to run.
- **The vendor's command is shown before it runs.** Installers run as `irm … | iex` or `curl … | sh` with whatever the
  vendor serves that day; Vago shows the command and the address and runs it in a terminal the user sees.
- **A journal.** Each operation is appended to `journal.jsonl` in Vago's data folder (what, when, plan, outcome), which
  the window shows as its history.

## Finding the harnesses

For each harness of the catalog, `vago list` gathers:

- every copy on `PATH` (`where.exe` / `which -a` semantics, in order), the catalog's known locations that are not on
  `PATH`, and the copies a vendor bundles elsewhere (the VS Code extension's Claude Code, the agy the Antigravity IDE
  starts), shown as "bundled, not managed";
- the **method** of each copy, from its signature on disk: for example Claude Code's native launcher is a byte-equal
  copy of `~/.local/share/claude/versions/<version>` (a symlink on macOS and Linux); a path under the npm global
  prefix's `node_modules` is npm; `WinGet\Links` or `WinGet\Packages` is WinGet; a Caskroom or Cellar path is
  Homebrew; Codex's standalone install is a junction (a symlink on Unix) into `<CODEX_HOME>\packages\standalone`; Pi's
  managed install has `install/managed-install.json`; a Hermes script install is a git checkout in its home. The
  rules per harness are in the facts reference, and a copy no rule matches is shown with method `unknown`;
- the **version** (the package's `package.json` for npm copies, without running anything; otherwise `--version` with a
  timeout), and whether a newer one exists when the user asks (`--check-updates`: the npm registry, the vendor's
  release feed or manifest);
- the **home** it uses (the catalog's variable if set in Vago's environment, else the default), the home's size and
  whether a login is present (by file, never read);
- the **status**: `ok`; `shadowed` (an earlier copy on `PATH` wins); `broken` (the executable fails `--version`, or is
  the placeholder npm 12 leaves when it skips Claude Code's postinstall), with repair offered; `running`.

The portable copies are the folders in Vago's list (in its data folder), and those `vago scan <folder>` finds by their
marker. Mukade's sandboxes (`mukade-data/sandboxes/<harness>-<name>`) are found too and shown as "made by Mukade",
until Vago adopts them (phase 8).

Detection opens no database and needs no login: it reads paths, links, `package.json` files and version output.

## What a home holds, and what clean and reset do

The catalog lists each harness's home as entries (a path, its kind: `login`, `config`, `sessions`, `plugins`,
`program`, `state`, `cache`, `log`, `temp`, `old-version`, `history`; whether it is disposable; its source), and the
disposable places outside the home. They come from the facts reference.

- **Clean** deletes the disposable entries of kinds `cache`, `log`, `temp` and `old-version` whose fact is verified.
  `--deep` adds `history` (for Claude Code `plans/`, `todos/`, `backups/`, `downloads/`, which the vendor calls
  disposable but a user may still want). Where the vendor has its own command for a part, Vago runs it (Hermes's
  `hermes pm gc` for its dependency environments: the vendor says never to delete them by hand). Clean shows each
  entry with its size before it deletes.
- **Reset** deletes every entry of the home, the login included, and writes what the catalog puts into a new home.
  No copy is kept and it cannot be undone (the owner's decision). It keeps only the `program` entries, because they are
  the installed program and not data: deleting them would uninstall it (Codex's standalone `packages\standalone`, Pi's
  managed `bin`, `install` and `win-git-bash`, Hermes's `hermes-agent`, `bin` and `installs`). Where the vendor has a
  logout that also clears a keyring, reset runs it first (`codex logout`, which removes a login kept in the OS
  credential store; its MCP OAuth tokens need `codex mcp logout <name>` per server). A login kept only in a keyring
  with no such command (Claude Code's on macOS, Antigravity's) is not touched, and the plan says so.

| harness | login (deleted by reset) | program inside the home (kept by reset) | clean (verified, default kinds) | reset notes |
|---|---|---|---|---|
| Claude Code | `.credentials.json` (macOS: the Keychain, not touched) | none | `debug/`, `shell-snapshots/`, `child-logs/`, `session-env/`, `logs/`, `image-cache/`, the plugin and skill `.trash/`, stale `sessions/<pid>.json`; outside: `%TEMP%\claude\`, the MCP logs in `%LOCALAPPDATA%\claude-cli-nodejs\Cache` | the system home is two places: `~/.claude/` and `~/.claude.json`, both deleted |
| Codex | `auth.json` and `.sandbox-secrets/`, or the OS credential store, cleared by `codex logout` | `packages\standalone` | `log/`, `.sandbox/`, standalone releases other than the current one, `.staging.*` | the Codex desktop app shares the home: refused while it runs |
| OpenCode | `auth.json`, and the credential table of `opencode.db` | none | `log/`, the cache folder | the four `XDG_*` folders are one home |
| Pi | `auth.json`, `mcp-auth.json` | `bin/`, `install/`, `win-git-bash/` | `tmp/extensions/`, `install/staging/`, releases other than the current one | the managed install's `shellPath` in `settings.json` is written into the new one [U] |
| Hermes | `.env`, `auth.json` | `hermes-agent/`, `bin/`, `installs/` | `logs/`, `cache/`, `hermes pm gc` | the gateway is stopped first |
| DeepSeek Harness | `.credentials.yaml`, `.env` | none | nothing: no part of the home is known to be disposable, so clean refuses | a running dsh is not detectable yet [U]: reset asks the user to close it |
| Antigravity CLI | none in the home: the login is in the OS keyring, shared by every copy, not touched | none | `cache/`, `updater/`, plugin `.install-<n>/` staging | only `~/.gemini/antigravity-cli` is deleted; `~/.gemini/antigravity` and `~/.gemini/config` are shared with the Antigravity IDE and app |

## The portable copy

A **portable copy** is one folder that holds everything the harness needs to run apart from the system installation:

```
D:\Agents\claude-work\
  claude.exe                  the launcher (Vago's, named after the harness's command)
  vago-portable.json          what this is: program, versions, variables, guards
  versions\2.1.332\           one folder per installed version (npm --prefix, or the vendor's binary)
  versions\2.1.340\
  runtime\node-v24.x\         only when the harness needs Node or Python at run time
  home\                       login, configuration, sessions, plugins
  cache\  tmp\                npm cache, NODE_COMPILE_CACHE, TEMP and TMP
  .vago\                      lock, database copies taken before an update
```

### The launcher

`vago-launch` is a small native program of the Vago repository, copied into the folder under the harness's command
name (`claude.exe`, `codex.exe`, `opencode.exe`, `pi.exe`, `dsh.exe`, `hermes.exe`, `agy.exe`; without `.exe` on macOS
and Linux). It reads `vago-portable.json` beside it, clears the inherited variables the marker lists (names and
prefixes), sets the marker's variables with paths resolved against its own folder, refuses the guarded subcommands,
then starts the current version's program with the arguments it was given, passes the console through, and exits with
its exit code (on Windows the child is in a job object, so closing the launcher ends it).

- It is native and not a `.cmd` because Muro refuses `.cmd`, `.bat` and `.ps1` as a harness executable, `cmd.exe`
  caps a command line at 8,191 characters, and batch quoting breaks arguments.
- The folder needs no Vago to run: adding it to `PATH` gives a `claude` that is the portable one. Vago is needed to
  install, update, repair, clean, reset and remove.
- Hosts start the launcher as the harness's executable (Mukade's resume, Muro's plugin commands), so they need not
  compose the variables themselves; `vago env` remains for a host that must start the program directly.
- **Guards** are the second line against self-updates, after the variables: the launcher refuses `claude update` and
  `claude install`, `codex update`, `opencode upgrade` and `opencode uninstall`, `pi update` for Pi itself,
  `hermes update`, `agy update`, and prints `vago update <folder>` instead. Run from a portable npm copy, `codex update`
  installs into the user's global npm prefix, and an unguarded OpenCode updater finds the user's global copy with
  `npm list -g` and updates that.

### The marker

`vago-portable.json`, schema `vago.portable/1`:

```json
{
  "schema": "vago.portable/1",
  "requires": ["env", "unset", "guards"],
  "harness": "claude_code",
  "name": "claude-work",
  "made_by": "vago 0.1.0",
  "last_location": "D:\\Agents\\claude-work",
  "home": "home",
  "program": {
    "source": "npm",
    "package": "@anthropic-ai/claude-code",
    "current": "2.1.340",
    "previous": "2.1.332",
    "versions": {
      "2.1.332": { "argv": ["versions/2.1.332/node_modules/@anthropic-ai/claude-code/bin/claude.exe"] },
      "2.1.340": { "argv": ["versions/2.1.340/node_modules/@anthropic-ai/claude-code/bin/claude.exe"] }
    },
    "runtime": null
  },
  "env": {
    "CLAUDE_CONFIG_DIR": { "path": "home" },
    "CLAUDE_CODE_TMPDIR": { "path": "tmp" },
    "TEMP": { "path": "tmp" },
    "TMP": { "path": "tmp" },
    "NODE_COMPILE_CACHE": { "path": "cache/node" },
    "npm_config_cache": { "path": "cache/npm" },
    "DISABLE_AUTOUPDATER": { "value": "1" },
    "DISABLE_UPDATES": { "value": "1" }
  },
  "unset": ["CLAUDE_SECURESTORAGE_CONFIG_DIR", "ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_OAUTH_TOKEN"],
  "unset_prefixes": ["CLAUDECODE", "CLAUDE_CODE_"],
  "guards": [
    { "args": ["update"], "say": "vago update <folder>" },
    { "args": ["install"], "say": "vago update <folder>" }
  ],
  "login": ["home/.credentials.json"],
  "services": []
}
```

- The variables are written from the catalog's recipe when the folder is made, so the folder runs without Vago.
  `vago repair <folder>` rewrites them from the current catalog.
- `env` values are typed: `{"path": …}` is resolved against the folder, `{"value": …}` is literal.
- `argv` is kept per version, because where a version puts its executable can change (Codex's native binary inside
  the npm package is found after the install and recorded then).
- Credential variables that outrank the portable's own login are cleared, so a key exported in the user's shell does
  not silently replace it. `vago describe` lists what is cleared.
- A reader refuses a marker whose `requires` names a key it does not know; other new keys are ignored.

### What making one does

`vago install <harness> --portable <folder> [--version <v>]`:

1. Refuses a folder that is not empty, or whose path is longer than the harness's `home_path_limit` (Codex's daemon
   socket must stay under about 108 characters; Shinatama D15 saw a 163-character path break it).
2. Creates the folder with an owner-only ACL (0700 on macOS and Linux) before it writes anything: the login is a
   plain-text file in `home\`. `describe`, `list` and the launcher report a broader ACL, and the launcher refuses to
   start until it is fixed.
3. Installs the runtime when the harness needs one at run time (Node for Pi and DeepSeek Harness, and for Codex until
   its native binary is started without `codex.js`; Python through uv for Hermes), from the vendor's official archive,
   checked against the vendor's published checksums.
4. Installs the program: npm with `--prefix versions\<v>`, the folder's `npm_config_cache`, exact versions only, run
   by the Node of Vago's tools folder so that no system Node is needed (Claude Code's postinstall is allowed by name:
   npm 12 skips it by default and leaves a placeholder); or the vendor's binary or archive where that is the source
   (Antigravity's manifest, checked against its SHA-512).
5. Writes the home files the recipe needs (Codex's `config.toml` with `cli_auth_credentials_store = "file"` and
   `check_for_update_on_startup = false`; OpenCode's `opencode.json` with `"update": "disable"`; the empty folders
   some harnesses want before their first start), the marker and the launcher.
6. Runs `<launcher> --version` and checks that it names the version.

Login happens at the first start, inside the portable, with the harness's own command.

### Rules and limits

- **Updates.** `vago update <folder> [--to <v>]` installs beside the current version, checks it, copies the databases
  the harness migrates (`opencode.db`, Codex's `state_*.sqlite`, Hermes's `state.db`) into `.vago\`, then switches
  `current`. `rollback` switches back; `--restore-data` also puts the copied databases back (losing what was written
  since), for a harness whose older version cannot open a migrated store. Two versions are kept; older ones are left
  to `clean`. A running version is never replaced (Windows locks a running `claude.exe`: npm over it exits 0 and
  leaves it half written, Shinatama D16).
- **Not movable.** The marker's paths are relative, but the harnesses write absolute ones into their homes: Claude
  Code records each plugin's folder and a local marketplace's path, Hermes's dependency key comes from its checkout
  path, a Pi fork names its parent session by path. The launcher compares `last_location` with where it is and, when
  they differ, says what may break and starts anyway; `vago describe` reports `"moved": true`. A `vago relocate`, per
  harness, comes after a test of plugins, resume and login. A copied folder holds a copy of the login.
- **What stays outside.** Known writes and reads outside the folder are recorded per harness and shown by `describe`
  and in the window: Claude Code's MCP logs under `%LOCALAPPDATA%\claude-cli-nodejs\Cache` (its switch is untested)
  and its macOS Keychain login; Codex's MCP OAuth tokens in the keyring unless the file store is chosen, and its
  `~\.sbx-denybin`; Antigravity's login in the keyring, shared with every copy; the user skills Pi, OpenCode and
  DeepSeek Harness read unless their switches are set; and the user's git, ssh and shell configuration, which every
  harness's tools read.
- **Services.** What a harness leaves running after its command exits (OpenCode's `serve --service` on a fixed port,
  the same for every copy; Codex's app-server daemon and its own update loop; Hermes's gateway) is named in the
  marker, stopped before an update, repair, reset or removal, and avoided where a flag allows it (the launcher adds
  `--standalone` to OpenCode's commands that accept it).

## Support per harness in the first version

| harness | find | system install / update / uninstall | repair | clean | reset | portable |
|---|---|---|---|---|---|---|
| Claude Code | yes | native installer, npm, WinGet, Homebrew | same version: native script with the version, npm `@<v>` | yes | yes | yes: proved on Windows 2.1.311 and 2.1.312 (Shinatama D15, D16, D19), npm on Linux 2.1.332 |
| Codex | yes | standalone script, npm, Homebrew; uninstall of the standalone by Vago's steps [U] (the vendor has none) | `CODEX_RELEASE=<v>` script, npm `@<v>` | partial list | yes | behind its gate: no switch turns all three update channels off |
| OpenCode | yes | npm, script, Homebrew | npm `@<v>` | yes | yes | phase 7: the service's fixed port, the update switch, 1.1 GB per version |
| Pi | yes | managed installer, npm | npm `@<v>`; managed: only the latest | yes | yes | phase 7, with its own Node (22.19 or later) |
| DeepSeek Harness | yes | npm | npm `@<v>` | refused | yes | phase 7, with its own Node (24.9 or later) |
| Hermes | yes | vendor script; `hermes update`, `hermes uninstall` | `hermes pm repair` for its dependencies | yes | yes | later: the recipe (git tag + `uv sync`) is verified on Linux only |
| Antigravity CLI | yes | script, WinGet; `agy update` | no: the manifest serves only the current build | yes | `antigravity-cli` only | later: whether `USERPROFILE` moves its store is disputed, and its login cannot be per copy |

## The command line

| command | what it does |
|---|---|
| `vago list [<harness>] [--check-updates] [--json]` | every installation: the system copies of every harness of the catalog (one record per copy, and one per harness when none is found), and the portable copies |
| `vago describe <target> [--json]` | one installation: program, method, version, home and its parts with sizes, login present, what stays outside, services, status |
| `vago scan <folder>... ` | finds portable copies by their marker and adds them to the list |
| `vago versions <harness> [--json]` | the versions the source offers, and the one Vago's own install check last passed |
| `vago install <harness> [--method <m>] [--version <v>]` | on the system, by the vendor's method |
| `vago install <harness> --portable <folder> [--version <v>]` | a portable copy |
| `vago update <target> [--to <v>]` | |
| `vago repair <target>` | |
| `vago rollback <folder> [--restore-data]` | |
| `vago clean <target> [--deep]` | |
| `vago reset <target>` | deletes the home, login included; no copy, no undo |
| `vago uninstall <target>` | a system copy by its method, or a portable folder |
| `vago run <target> [-- <args>]` | in a terminal |
| `vago env <target> --json` | the variables a host sets to start the program itself, absolute |
| `vago --identity [--json]` | `{name, version}`, as Muro's build checks a bundled tool |

A `<target>` is a harness id (its system installation; `claude_code@npm` when there are several), or a portable's
folder or name. Commands that change something take `--dry-run`, `--yes` and `--json` (the plan, then progress events,
one JSON object per line).

`list --json` answers `vago.installations/1`: per installation `harness`, `kind` (`system` or `portable`), `method`,
`name` (e.g. "Claude Code (claude-work)"), `folder` (a portable's, or null), `executable` {path} (a portable's
launcher), `version`, `home`, `config` {path, source, default} (the plugin configuration folder: for Antigravity
`<home>/.gemini/config`), `active` (first on `PATH`), `status`. A new key is not a breaking change; a removed or
renamed one is a new schema.

## The library and who uses it

One Cargo workspace:

- `vago-core`: the catalog (programs, methods and their signatures, homes and their parts, the portable recipes,
  `home_path_limit`, services), finding installations, reading versions, reading a marker. No network, no install, no
  database, a small dependency set. Harnesses are keyed by string ids, and an unknown id parses.
- `vago-ops`: the operations, with their plans, process runner, locks, journal and downloads.
- `vago-launch`: the launcher. It depends only on the marker reader of `vago-core`, and stays small.
- `vago` (the command line) and `apps/desktop` (the window, `vago-ui`).

| consumer | takes | how |
|---|---|---|
| Mukade | `vago-core` | a Cargo dependency pinned by tag, moved by hand on `develop` once Mukade has adapted. Mukade keeps `HarnessId`, `mukade::catalog` (its store half), `mukade::harnesses`, `harness_json` and `mukade.harnesses/1`, and re-exports the `vago-core` it was built with as `mukade::vago` |
| Muro | the `vago` command line | bundled as it bundles `mukade.exe` today (Muro ADR-0023), in place of Mukade |

The repository is public, like Mukade and Muro: Mukade's Verify fetches `vago-core` from git without credentials, and
Muro's build downloads `vago.exe`. `vago-core` is not a suite library: `.github/scripts/suite.mjs` stays as it is (it
moves Sigrid, Imago and `imago-shell` only, and is the same file in every app), and Mukade moves its pin by hand.

## What moves out of Mukade

| Mukade today | where it goes |
|---|---|
| `catalog/harnesses.json`: `display`, `binary.name`, `binary.locations`, `binary.beside_store`, `config`, plus the home variables (today `SandboxInstall.env`), the npm package and the update switches | Vago's catalog |
| the same file: `store.*`, `binary.flag`, `binary.env`, `lineage`, `resume`, `interactive_*` | stays in Mukade; `mukade::catalog` reads both halves. A Mukade test checks that each store default lies inside Vago's home default, and both directions of the ids |
| `src/exe.rs`: `binary_name`, `on_path`, `spawnable`, `is_batch`, `first_version`, npm `package_version`, `resolve_source` | `vago-core`, with the override variable as a parameter (`MUKADE_*_EXE` stays Mukade's) |
| `src/exe.rs`: `run_*`, `stop_on_signals`, `kill_tree`; `src/cache.rs`, `src/portable.rs` | stay in Mukade |
| `src/detect/`, `scan`, `locate`, ADR-0001 | stay in Mukade: recognising a store needs its sessions. A scan counts `vago-portable.json` as evidence |
| `Harness::sandbox_install`, `system_install_command`, `src/serve/sandbox.rs`, the desktop's Install dialog | leave Mukade in phase 8. Its sandboxes are adopted by Vago (`vago adopt`: the marker, the full recipe, `app\` moved to `versions\<v>\`) |
| the live runner's install half and its pins | stay in Mukade: the pins are the versions its readers and writers were proved against |

## Mukade, Muro and a portable copy

- **Mukade.** A hop into a portable must write into its store and resume with its program. `locate_root` and the hop
  destination first ask `vago-core` to describe the path; when it is a portable copy, the store is the harness's store
  inside `home` and the engine is the launcher. Mukade's Harnesses page keeps the portable folders the user added.
- **Muro.** Muro reads `vago list --json` for Add harness and its discovery. A target of a portable copy stores the
  folder; before each operation Muro takes the launcher, root and variables from `vago describe <folder> --json`, so
  an update or a rollback is followed without editing the target. Muro never reads the marker itself. A target whose
  folder no longer exists is shown as missing and skipped by the overlap check (today one missing root makes
  `save_target` fail for every target, Muro `service.rs:1016-1038`). Muro's release takes
  `Vago-<version>-windows-x64.zip` (`vago.exe`, `vago-launch.exe`, `vago-ui.exe`, `LICENSE`) and probes
  `vago list claude_code --json`.

## The window

An Imago app on Sigrid's components only. One card per harness, listing its installations (system copies with their
method and status, portable copies); an inspector for the selected installation (program, method, version, home and
its parts with sizes, login present, what stays outside, versions kept); actions Install (system or portable), Check
for updates, Update, Repair, Roll back, Clean, Reset, Uninstall, Run, Open folder. Every action that changes
something shows the command line's plan first (what runs, what is deleted, the sizes) and runs after the user
confirms, with the progress events streamed. Reset's confirmation names what is lost for good (sessions,
configuration, plugins, the login) and the sizes. A History view lists the journal.

## Phases

Each phase ends with something usable and a check. None adds a heavy job to Verify: Verify runs the catalog, finder,
plan and marker tests on fixture homes and fixture `PATH`s, without network; what only Windows or a real install can
prove is a manual run recorded under Vago's `docs/verification`. Operations that change a real home are tried on a
separate Windows user account, not the owner's daily one.

1. **The repository.** The owner creates `acaprino/vago`, public, with the suite's release and verify workflows,
   `suite.yml` and `suite.mjs` byte-identical from any app, `main` and `develop` and `main`'s ruleset, the `imago`
   block and `sigrid-check.config.json`. v0.1.0 is published from `main` before anything pins or bundles Vago.
2. **`vago-core`, no behaviour change in Mukade.** The program half of the catalog and of `exe.rs` move; Mukade depends
   on it. Gate: a golden test in Mukade's `tests/cli.rs` runs `harnesses --json` with a fixed environment and passes
   unchanged after the move; Mukade's tests pass with only `use` paths changed; Shinatama builds at the new Mukade
   revision; a Muro `dev-<commit>` runs `request discover` once on Windows.
3. **The finder.** `list`, `describe`, `scan`, `versions` for all seven harnesses, read-only. Gate: fixtures for every
   method signature in the facts reference; one run on the owner's Windows computer, its output checked by hand and
   recorded.
4. **System operations for Claude Code and Codex.** install, update, repair, clean, reset, uninstall,
   run, the journal. Gate, on the separate account: each operation by each method Vago offers, with the plan compared
   to what changed on disk (a listing of the home, the npm prefix and the install folders before and after).
5. **Portable copies of Claude Code, then Codex.** The launcher, the marker, Vago's Node, update, rollback, repair,
   clean, reset, remove; Mukade's hop into a portable, released first. Gate: make one on another drive; the ACL lists
   only the user; sign in, restart, `auth status`; hop a session in with Mukade and resume it; add it to the released
   Muro by hand and apply one plugin; diff `%USERPROFILE%`, `%LOCALAPPDATA%`, `%TEMP%` and the npm global prefix
   around a day of use. For Codex also: `codex update` refused, and the global prefix,
   `%LOCALAPPDATA%\Programs\OpenAI\Codex` and `~\.codex` unchanged after the daemon has run; if the daemon still
   updates itself or writes outside, Codex portable is not offered.
6. **The window**, over what phases 3 to 5 made.
7. **More harnesses.** OpenCode, Pi and DeepSeek Harness, system and portable (with their own Node); then Hermes and
   Antigravity CLI on the system, and as portable copies once their open questions are answered by a recorded run.
8. **Muro and Mukade.** Muro bundles Vago; Mukade drops its install dialog, its sandboxes (adopted by Vago),
   `sandbox_install` and `system_install_command`, and corrects `docs/usage.md:72-73`.

## Risks

- **Changing the user's real installation.** Reset, clean and uninstall act on the home the user works in every day,
  and a reset deletes it for good: sessions Mukade could still move, plugins Muro placed, the configuration and the
  login. The rules above (a plan, refusal while running, verified entries only, a journal) are the answer; the facts
  behind each list are recorded with their source, and an unverified one is not acted on.
- **Vendor installers change without notice.** The scripts are live URLs; their options and what they write change
  between releases (Claude Code's npm 12 postinstall, Codex's Windows asset names). Vago records the version of each
  install check and says when an installer's output no longer matches.
- **Self-updates.** Claude Code is off only with both `DISABLE_AUTOUPDATER` and `DISABLE_UPDATES`. Codex has three
  channels and none is proven off. OpenCode's switch differs between Shinatama's run and the vendor's V2 docs. Pi and
  Hermes have no switch for their own update command. The launcher's guards cover the commands, not a background
  loop.
- **Store migration.** A newer version may migrate the home's store on first open; rollback is proved only between
  adjacent versions of Claude Code, Codex and Pi (Shinatama D16).
- **Disk.** An OpenCode version takes about 1.1 GB through npm; two versions are kept per portable.
- **Supply chain.** Installers run with `irm | iex`; npm runs install scripts (Claude Code's is needed). Portable
  copies take exact versions and record the package's integrity from the lockfile; runtimes are checked against the
  vendor's checksums; nothing updates without a user action.
- **Releases in a chain.** A change to where a harness lives reaches Muro after a Vago release and Muro's next build,
  and Mukade after its pin moves.
- **Names.** Muro's tagline "Harness manager" names what Vago now is.

## Decided

Decided by the owner on 2026-12-08:

1. **Reset deletes everything at once, with no backup** ("il reset cancella tutto subito, no backup", replacing the
   earlier "keep the login by default"): the whole home, login included, except the program parts that live in it.
   No copy is kept and there is no undo.
2. **Portable copies of Pi and DeepSeek Harness carry their own Node**, in `runtime\`, so the folder runs on a
   computer without Node. Vago installs the Node release line the harness's `engines` asks for (22.19 or later for Pi,
   24.9 or later for DeepSeek Harness), from nodejs.org, checked against its published checksums.
3. **A portable Codex is offered only if phase 5's gate passes**: `codex update` refused by the launcher, and nothing
   outside the folder (the global npm prefix, `%LOCALAPPDATA%\Programs\OpenAI\Codex`, `~\.codex`) changed after a
   day of use with the daemon running. Until then Vago offers Codex on the system only.

## Open decisions for the owner

1. Moving a portable folder: detected and reported in the first version (proposed), or must it work from the start
   (a USB stick, another computer)? The second needs `vago relocate` per harness and a test of plugins, resume and
   login for each.
2. Muro's tagline once Vago exists.
