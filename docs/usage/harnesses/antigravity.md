# Antigravity CLI

[Compare harnesses](README.md) · [Native format](../../harnesses/antigravity.md) · [Writer verification](../../verification/2026-11-29-agy-writer-live.md)

Choose `antigravity` for Google's `agy` command line. The [IDE](antigravity-ide.md) has a separate store with a similar layout.

```powershell
$env:MUKADE_AGY_HOME = Join-Path $HOME '.gemini\antigravity-cli'
mukade list antigravity --children
$session = Read-Host 'Conversation UUID'
mukade dump antigravity $session --output .\conversation.json
```

The reader opens local conversation databases. A legacy encrypted `.pb` without a matching database can appear in the list but cannot be copied. Inspect the reason with `overview`.

## Quick launch

Press **Alt+7** to start Google's `agy` CLI in the chosen folder. Choose one execution mode and optionally restrict the terminal. Open **CLI settings** to edit the options below. Use **Save as defaults** for all copies or **Pin setup** for a single folder and installation.

| Vago option | Native arguments | Effect |
| --- | --- | --- |
| `plan` | `--mode plan` | Start in planning mode. |
| `accept-edits` | `--mode accept-edits` | Accept file edits automatically. |
| `dangerously-skip-permissions` | `--dangerously-skip-permissions` | Approve all tool permission requests without prompting. Use only in an isolated, trusted environment. |
| `sandbox` | `--sandbox` | Enable sandbox restrictions on terminal commands. |

Checked with `agy --help` in 1.6.7. See Google's [CLI reference](https://antigravity.google/docs/cli/reference/) and [execution modes](https://antigravity.google/docs/cli/modes/). The [IDE](antigravity-ide.md) is a separate installation.

[Choose recent folders and save defaults](README.md#quick-launch) · [Use these options in Vago](../vago.md#launch-in-a-project-folder)

## Resume in the correct store

`mukade write antigravity .\session.json` creates a conversation database. Historical tool calls travel as text. From the project folder run `agy --conversation NEW_ID` interactively, or append `--output-format json -p "What remains?"` for a headless turn.

`MUKADE_AGY_HOME` tells Mukade where to look. It cannot redirect `agy`. You can inspect a scratch copy, but launching or asking against that foreign store is refused. Native compaction and source-model summaries are unavailable.

## Prompts and rooms

`mukade ask antigravity "Explain this project"` passes the prompt as an argument and saves a conversation. The prompt cannot start with a dash. Model listing, ephemeral mode and tool-free runs are unavailable.

For a [room](../chat.md), review `mukade chat connect antigravity --dry-run` before connecting the tools. Launch adds a persistent `mukade` entry in the project's `.agents/hooks.json`. Check the file before committing project changes. A launch without the MCP connection can receive messages but cannot send with those tools.
