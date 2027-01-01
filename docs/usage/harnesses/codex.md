# Codex CLI

[Compare harnesses](README.md) · [Native format](../../harnesses/codex.md)

Point `CODEX_HOME` at the folder containing `sessions/`, `archived_sessions/` and the Codex state database. A thread may span several rollout files. Use the thread ID to read its active path.

```powershell
$env:CODEX_HOME = Join-Path $HOME '.codex'
mukade list codex --archived false --children
$thread = Read-Host 'Full thread ID'
mukade overview codex $thread
```

## Quick launch

Press **Alt+2** to start `codex` in a recent or new project folder. Choose one sandbox or bypass mode. You can combine it with inline terminal output. Open **CLI settings** to edit the options below. Use **Save as defaults** for all copies or **Pin setup** for a single folder and installation.

| Vago option | Native arguments | Effect |
| --- | --- | --- |
| `read-only` | `--sandbox read-only` | Run commands in the read-only sandbox. |
| `workspace-write` | `--sandbox workspace-write` | Allow writes within the workspace and other permitted roots. |
| `yolo` | `--yolo` | Bypass both approval prompts and the sandbox. Only use this in an externally isolated environment. |
| `no-alt-screen` | `--no-alt-screen` | Run inline and keep terminal scrollback. |

The [Codex CLI reference](https://developers.openai.com/codex/cli/reference/) also calls `--yolo` by its full name, `--dangerously-bypass-approvals-and-sandbox`. It cannot be combined with a sandbox selection.

[Choose recent folders and save defaults](README.md#quick-launch) · [Use these options in Vago](../vago.md#launch-in-a-project-folder)

## Chats hosted by ChatGPT

If the row says **hosted by ChatGPT**, the local project can still be available. Run `mukade work codex $thread` and review [the handoff procedure](../work-and-handoff.md). Mukade reads local records only. A missing rollout can also leave an unreadable index row.

For a readable rollout, `mukade dump codex $thread --all-branches --output .\thread.json` includes recoverable rollback history. Encrypted compaction summaries may have no readable text. Use a full transfer when portable compaction is refused.

## Write and resume a thread

`mukade write codex .\session.json` creates a rollout. Codex requires a CLI version. If the executable probe fails, check `codex --version` and pass that value with `--dest-version`. Mukade uses the top-level `model_provider` from the destination's `config.toml`, falling back to `openai`. Use `--model-provider` to override it.

Run `codex resume NEW_ID` interactively or follow the headless command in the receipt. Check the target folder first. Historical tools without an equivalent Codex command become text.

## Run without a terminal UI

Use `mukade models codex --offline` to inspect the local catalog. `mukade ask codex --no-tools` has **partial** coverage. Inspect `no_tools.remaining` in `mukade harnesses codex --json` before relying on it. For [rooms](../chat.md), review `mukade chat trust codex --dry-run` and trust the current launch hooks before starting an agent.
