# Make your first session copy

Start with a short, finished Claude Code session. You will copy it into a fresh Pi folder and read it back without asking a model to do any work. You can also [use the desktop app](../desktop.md) for the entire transfer.

## Get it

On Windows x64, download the installer or portable ZIP from [GitHub Releases](https://github.com/acaprino/mukade/releases/latest). Extract the whole ZIP to a writable local folder. The desktop app uses WebView2. Keep the programs and the supplied resources together.

| Program | Use it for |
| --- | --- |
| `mukade-ui.exe` | Desktop app |
| `mukade.exe` | Sessions and local prompts. Hands `mukade plugins` and `mukade factory` to `mukade-plugin-cli.exe` |
| `mukade-chat.exe` | Chat service, endpoint profiles, registry and direct API requests delegated by the release CLI |
| `vago.exe` | Installation inventory and maintenance |
| `mukade-plugin-cli.exe` | [Plugin profiles, plans and sync](plugin-cli.md#plugin-management), [project authoring and package commands](plugin-cli.md#plugin-synthesis) |
| `muro.exe` | Compatibility alias for `mukade-plugin-cli.exe` used by existing scripts |
| `mukade-plugins.exe`, `mukade-synthesis.exe` | The commands of 0.1.13, each limited to half of `mukade-plugin-cli`'s actions |

On Linux or macOS see [Build from source](../development.md). To follow the PowerShell examples below, open a shell in the release directory. These first commands identify your copy and show the detected programs and stores.

```powershell
.\mukade.exe --version
.\mukade.exe harnesses
```

Use [Harnesses](managing-harnesses.md) if you need to install an agent. Sign in through the agent before asking it to continue a conversation. A local transcript is enough to try the file conversion below.

## Quick start

### 1. Pick a source

This example assumes the usual Claude Code folder. Change it if the inventory shows a different one. The list prints one JSON object per line. Pick a row with a project you recognize and an empty `unreadable` field.

```powershell
$source = Join-Path $HOME '.claude'
.\mukade.exe list claude_code --root $source
$session = Read-Host 'Paste the full id from one row'
.\mukade.exe overview claude_code $session --root $source
```

Check the title and `cwd`. Stop if the project does not match. If the source is hosted or missing, see [Continue from the project folder](work-and-handoff.md).

### 2. Write to a new folder

Enter the full path of your existing checkout. The next commands create a separate Pi store under your user folder. The `--cwd` argument tells Pi which project this history belongs to. No project files are copied.

```powershell
$project = (Resolve-Path -LiteralPath (Read-Host 'Project folder') -ErrorAction Stop).Path
$trial = Join-Path $HOME ("mukade-trial-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $trial | Out-Null
$result = .\mukade.exe hop claude_code $session pi --root $source --dest-root $trial --cwd $project
$exitCode = $LASTEXITCODE
$result
```

A successful run prints a receipt and returns zero. If `$exitCode` is nonzero, save the output and [check the destination before retrying](troubleshooting.md#exit-codes). A write may already have succeeded.

### 3. Read the copy back

```powershell
$receipt = $result | ConvertFrom-Json
$receipt.manifest.losses
.\mukade.exe overview pi $receipt.id --root $trial
.\mukade.exe dump pi $receipt.id --root $trial --clip 4096
```

The title should be recognizable, the project should match your selection, and the new session should be under `$trial`. Check the final user request and response. A tool call may appear as readable text. [Interpret the receipt](moving-sessions.md#reading-the-receipt-and-the-manifest) before relying on the copy.

### 4. Continue in your usual Pi profile

When you are satisfied, make a **new copy** in your normal store. Confirm the profile path first. Keep the original Claude Code session until you have checked the result.

```powershell
$env:PI_CODING_AGENT_DIR = Join-Path $HOME '.pi\agent'
.\mukade.exe hop claude_code $session pi --root $source --dest-root $env:PI_CODING_AGENT_DIR --cwd $project
```

Change to the project folder. Use the new receipt's `resume` arguments and append a prompt. For Pi, the form is `pi -p --session 'FULL_PATH_FROM_RECEIPT' 'What remains to do?'`. This step runs the agent and can incur charges. The trial folder is independent of this profile.

## Try the same conversion from a checkout

This shell example uses the repository's [small Claude Code fixture](../../fixtures/claude_code/subagents/). Run it from the repository root with `mukade` on PATH. It needs no personal session or API key.

```sh
trial=$(mktemp -d) || exit 1
export MUKADE_DATA_DIR="$trial/data"
mkdir "$trial/pi" "$trial/project"
source_id=5ab1c0de-0000-4000-8000-000000000001
mukade hop claude_code "$source_id" pi \
  --root fixtures/claude_code/subagents --dest-root "$trial/pi" \
  --cwd "$trial/project" --manifest "$trial/manifest.json"
mukade list pi --root "$trial/pi"
```

Look for **What do modules A and B export?** and compare the ID with the receipt. The manifest reports two `Agent` calls converted to text. The subagent sessions stay in the source unless you request [children](what-travels.md#carry-the-subagent-sessions). Use a new shell afterward or restore your previous `MUKADE_DATA_DIR`.

[User manual](README.md) · [Other harnesses](harnesses/README.md) · [Data and privacy](configuration.md)
