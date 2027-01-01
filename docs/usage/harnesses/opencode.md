# OpenCode

[Compare harnesses](README.md) · [Native format](../../harnesses/opencode.md)

Mukade lists sessions directly from the SQLite database. Full transfers use OpenCode's standalone export and import commands, so a successful listing can be followed by an executable error.

## Quick launch

Press **Alt+3** to open the interactive `opencode` interface in the selected folder. These options can be combined. Open **CLI settings** to edit the options below. Use **Save as defaults** for all copies or **Pin setup** for a single folder and installation.

| Vago option | Native arguments | Effect |
| --- | --- | --- |
| `standalone` | `--standalone` | Use a private server for the session instead of the background service. |
| `auto` | `--auto` | Approve permission requests automatically unless explicitly denied. Only use this in trusted projects. |

Checked against the top-level `opencode --help` in [OpenCode CLI 2.7.0](https://www.npmjs.com/package/@opencode/cli/v/2.7.0). Older versions may support a flag only on a subcommand such as `run`. Check the interactive command of the copy you chose.

[Choose recent folders and save defaults](README.md#quick-launch) · [Use these options in Vago](../vago.md#launch-in-a-project-folder)

## Select the database

```powershell
$env:OPENCODE_DB = Join-Path $HOME '.local\share\opencode\opencode.db'
mukade list opencode
$session = Read-Host 'Full ses_ ID'
mukade dump opencode $session --output .\session.json
```

For a custom installation, match `OPENCODE_DB` to its data directory, `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME` and any `OPENCODE_CONFIG`. Select the source binary with `MUKADE_OPENCODE_EXE`. A destination can use `--opencode-exe`. Without a database override, a native process can use its own configured store.

## Import into a new project

The import needs a project ID, provider and model. Existing sessions and configuration can supply them. For the first session in a checkout, supply the missing IDs explicitly.

```powershell
mukade write opencode .\session.json --cwd 'D:\work\modules' --project-id PROJECT_ID --model-provider PROVIDER_ID --model MODEL_ID
```

Use a persistent database for reserved IDs or custom metadata. If confirmation fails, list that database before retrying. Continue with `opencode run --standalone --session NEW_ID "What remains?"`. The writer supports native compaction and child links. Alternate branches are omitted.

## Models and chat

`mukade models opencode` lists provider/model choices. For `ask`, select a model before adding a provider or effort. An ephemeral run can create a temporary session or fork that must be deleted afterward. Check any cleanup warning. A [room launch](../chat.md) starts a standalone instance that joins on its first prompt. Do not pass an external `--server`.
