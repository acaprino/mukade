# Choose what travels

[Move a session](moving-sessions.md) · [Compatibility](harnesses/README.md) · [Conversion rules](../session-interchange-spec.md)

Start with a plain hop when you need the conversation as the source would resume it. Mukade reads entries in native order. The CLI starts with the active path, keeps interrupted turns and omits separate subagent sessions unless requested. The desktop shows its current selections in the plan. Check them before confirming.

## Make a long session smaller

| Mode | History at the destination | Model request | Commands |
| --- | --- | --- | --- |
| `none` | Full selected history, subject to conversion rules | No | Default |
| `portable` | The source's most recent readable compaction summary and its retained tail | No | `dump`, `hop` |
| `summary` | A new source-model summary, optionally followed by recent turns | Yes | `dump`, `hop` |
| `native` | Full history with a destination compaction boundary when needed | No | `hop`, `document opencode` |

### Reuse a saved summary

```powershell
$session = Read-Host 'Full Claude Code ID'
mukade dump claude_code $session --root "$HOME\.claude" --compaction portable --output .\short.json
```

This requires a readable summary. A session that never compacted, a provider-encrypted summary or a source with no recognized boundary will be refused. Antigravity CLI, Antigravity IDE and VS Code Copilot have no readable portable boundary. Use the full conversation or add a native boundary at the destination.

### Ask the source model for a summary

```powershell
mukade intents
mukade dump claude_code $session --root "$HOME\.claude" --intent continue --keep-turns 2 --output .\brief.json
```

`--intent` selects the prompt and implies `--compaction summary`. The last two user turns in this example remain verbatim. The default keeps zero. Use `--summary-model ID` to choose another source model or `--summary-timeout SECONDS` to change the 300-second deadline.

The source harness uses its configuration, credentials and provider. Review the content and potential cost first. Claude Code, Codex, OpenCode and Pi support this mode. Only Pi can summarize a native file via `--from-file`. An OpenCode run uses a temporary fork. If cleanup fails, the receipt identifies the leftover fork and the removal command. Review the ID before removing it.

### `mukade intents`

The command lists available names, paths and whether each prompt is built in. Use `generic` for the default brief, `continue` for a handoff, or choose `analyze`, `brainstorm`, `execute`, `plan` or `review`. Read the actual Markdown prompt before using it. Custom prompts live alongside the built-ins in [the intent directory](configuration.md#where-its-files-go).

### Keep history with a native boundary

```powershell
mukade hop claude_code $session pi --root "$HOME\.claude" --dest-root "$HOME\.pi\agent" --compaction native --context-window 128000 --max-output-tokens 8192
```

Use the receiving model's actual window and output allowance. The example values are illustrative. The window is required. The output allowance defaults to 16,000 tokens. To increase the default estimate of one token per three characters, set `--text-token-factor` to a number at least one.

Claude Code, Codex, Pi and OpenCode support native compaction. When the history fits the budget, the writer skips the boundary. Otherwise it keeps a recent tail and summarizes earlier user requests deterministically. Older entries remain in the history. Check the original replies for decisions that a list of requests may miss.

## A session with interrupted turns

`--interrupted keep` preserves recorded work. `--interrupted drop` keeps the user's request but removes agent steps and tool results from turns recognized as interrupted. Use it on `hop`, `write` or `document`. It cannot undo changes on disk.

Prefer a direct hop for this filter. A native interruption marker can be missing from an export, and a hard stop can leave no marker at all. The filter cannot revise work already condensed into a summary. Check `dropped_interrupted_steps` and the last destination turn.

## A session that was rewound or branched

A branch is an alternate route through a single conversation. Use `--all-branches` on `dump`, `hop` or `document` for Claude Code, Codex and Pi. On import, `write` uses branches already in the document.

- Claude Code stores parent links. Pi can preserve a branch when it can keep the active leaf last.
- Codex can replay and roll back branches that begin with a user turn.
- OpenCode, Hermes, DeepSeek Harness and Antigravity CLI take one conversation. Check `branches_kept`, `branches_dropped` and `dropped_off_branch`.
- Model summaries refuse `--all-branches`. Native compaction leaves alternate branches out. Save a full branched export separately when those alternatives matter.

### A fork

A fork has a session ID of its own. Copy its origin first, then the fork to the same destination store. Claude Code and Pi can link it to the earlier copy when the [registry](moving-sessions.md#the-hop-registry) can identify the relationship. Other destinations receive an independent copy. Later transfers cannot repair an earlier missing link.

## Carry the subagent sessions

Use `list --children` to distinguish `spawn` from `fork`. A spawned child can have its own transcript and children. A report in the parent's history may contain only a fraction of that work.

```powershell
mukade dump claude_code $session --root "$HOME\.claude" --children --output .\team.json
mukade write pi .\team.json --root "$HOME\.pi\agent" --children
```

For a direct transfer, add `--children` to `hop`. It needs the source store to locate related sessions. Readers follow descendants and writers create parents first. Claude Code and OpenCode support native child links. Other destinations receive standalone sessions. Check the receipt for skipped children, missing transcripts and failed writes before retrying.

## Tool calls and reasoning

Historical calls describe earlier work. Converting them does not execute those commands. Compatible calls and results become destination records. A call with no matching tool, incompatible arguments or no result can become text. Duplicate or orphan results may be dropped. IDs can change to match a provider's requirements. Images and other attachments depend on the receiving format.

| Option | Choose it when |
| --- | --- |
| `--without-tools` | Omit calls and results. Sensitive text may remain elsewhere in the conversation. |
| `--dest-shell pwsh` or `--dest-shell bash` | Correct the target shell when automatic detection is wrong. `none` disables dialect-dependent translation. |
| `--tool-map FILE` | Bind tools explicitly using the [conversion tables](../tool-conversion-tables.md). |
| `--reasoning drop_foreign` | Default. Replay compatible reasoning only when protocol and stored payload permit it. |
| `--reasoning as_text` | Include readable reasoning as labelled text. This can expose extra content to the receiving model. Encrypted-only reasoning has no visible text. |
| `--reasoning drop` | Exclude reasoning even when replay would be possible. |

Set `--dest-protocol` only if you know the destination's wire protocol. It cannot decrypt a payload or restore a missing signature. Check `manifest.losses` after the transfer.
