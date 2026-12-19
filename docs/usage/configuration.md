# Choose the right profile, program and data folder

[User manual](README.md) · [Find sessions](finding-sessions.md) · [Installation inventory](vago.md)

Four paths answer four different questions. **Store** selects the history, **executable** selects the agent program, **working directory** selects the project and **data folder** selects Mukade's own state.

## Stores and executables

The desktop and `mukade harnesses` look at a nonempty environment variable first and otherwise try the standard path. Session commands generally require you to name a store even when inventory found one. In the table, `~` means the user's home directory.

| CLI ID | Store variable | Usual path | Executable override |
| --- | --- | --- | --- |
| `claude_code` | `CLAUDE_CONFIG_DIR` | `~/.claude` | `MUKADE_CLAUDE_EXE` / `--claude-exe` |
| `codex` | `CODEX_HOME` | `~/.codex` | `MUKADE_CODEX_EXE` / `--codex-exe` |
| `opencode` | `OPENCODE_DB` | `~/.local/share/opencode/opencode.db` | `MUKADE_OPENCODE_EXE` / `--opencode-exe` |
| `pi` | `PI_CODING_AGENT_DIR` | `~/.pi/agent` | `MUKADE_PI_EXE` / `--pi-exe` |
| `hermes` | `HERMES_HOME` | `~/.hermes` or Windows `%LOCALAPPDATA%\hermes` | `MUKADE_HERMES_EXE` / `--hermes-exe` |
| `deepseek_harness` | `DSH_HOME` | `~/.dsh` | `MUKADE_DSH_EXE` / `--dsh-exe` |
| `antigravity` | `MUKADE_AGY_HOME` | `~/.gemini/antigravity-cli` | `MUKADE_AGY_EXE` / `--agy-exe` |
| `antigravity_ide` | `MUKADE_AGY_IDE_HOME` | `~/.gemini/antigravity` | `MUKADE_AGY_IDE_EXE` for inventory |
| `vscode_copilot` | `MUKADE_VSCODE_COPILOT_HOME` | VS Code's [User directory](harnesses/vscode-copilot.md) | `MUKADE_VSCODE_EXE` for inventory |

### Stores

- `--root` selects the source for reads, `hop` and `document`. On `write` it selects the destination. On a local `ask` or `models` it selects the profile used for the run.
- `--dest-root` selects the destination of a hop, including between two copies of the same harness. A parent folder is usable when the scan identifies a single matching installation. An empty store needs an explicit harness name.
- `--cwd` selects a project folder. Use a full path. The default for transfers is the recorded source folder when available. A local `ask` defaults to the current directory.
- OpenCode uses a database path. A directory passed as `--root` means its `opencode.db`. Respect `XDG_DATA_HOME` and the other XDG settings. Listing, overview, work and handoff need a named database. Native export and import can fall back to OpenCode's configured database. `:memory:` cannot provide persistent history.
- The three `MUKADE_*_HOME` variables point Mukade at stores. The native programs can still use their own paths. In particular, `agy` cannot resume from a redirected store.

### Executables

Mukade checks a command-specific executable flag, then the override variable, PATH, known installation paths and finally the program name. A scanned destination can supply its own executable unless you override it explicitly. An executable flag applies only to a program that the command can start. For an OpenCode **source** export, set `MUKADE_OPENCODE_EXE`.

```powershell
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
$env:PI_CODING_AGENT_DIR = 'D:\Agents\Pi\agent'
$env:MUKADE_PI_EXE = 'D:\Agents\Pi\pi.cmd'
mukade harnesses pi --json
mukade list pi
```

### Resume

A command run later does not inherit overrides passed as flags to an earlier invocation. Select the destination profile again and start from the destination project. The desktop sets the store variables for its terminal. [Per-harness resume forms](harnesses/README.md#how-each-destination-is-written) show whether the command expects an ID, a file or a task.

## Where its files go

The shared default is `mukade-data` beside each executable. To choose another directory, set an absolute path **before** launching the window, service and CLI. Use the same value in every terminal.

```powershell
$env:MUKADE_DATA_DIR = Join-Path $env:LOCALAPPDATA 'Mukade\Data'
```

```sh
export MUKADE_DATA_DIR="$HOME/.local/share/mukade"
```

Changing the variable selects a different set of files. It does not migrate an installation. Stop background sync, close the window and stop chat before backing up or moving data.

| Location | Contents and precautions |
| --- | --- |
| `cache/`, `tmp/` | Probes, working files and temporary imports. A read-only folder can prevent operations that need scratch files. |
| `registry/` | Recent transfer mappings and fingerprints, up to 32 records per source. Set `MUKADE_REGISTRY=off` to disable this history. |
| `exports/`, `manifests/`, `handoffs/` | Default desktop exports, transfer reports and saved handoff notes. CLI output and manifest paths are explicit. |
| `bus/`, `endpoints.json`, `endpoints.vault` | Room state, service credentials and endpoint profiles. Protect the entire folder. `endpoints.json` references API key variables by name; `endpoints.vault` seals profiles and their keys with `MUKADE_VAULT_PASSPHRASE` and opens on any computer with it. A lost passphrase cannot be recovered. [Profile vault](remote-models.md#keep-profiles-and-keys-in-the-vault). |
| `models/registry.db` | Local models.dev catalog and prior snapshot. [Refresh and restore](model-registry.md#refresh-offline-use-and-recovery). |
| `plugins/` | Registry, builds, source copies, activity and installation records. Some agents load plugin files directly from here. |
| `portables.json` | Registered portable folders. `VAGO_PORTABLES_FILE` overrides this list. |

Editable `intent-prompts/` and `handoff-prompts/` normally sit beside the executable. Use an absolute `MUKADE_INTENT_DIR` for a separate summary prompt folder. [Model snapshots](model-registry.md) have their own refresh controls.

> [!WARNING]
> Keep chat data out of project trees and synchronized directories. Deleting Mukade's folder does not undo changes made to native stores, plugin profiles, MCP configuration, installed programs or startup registrations. Review those separately.
