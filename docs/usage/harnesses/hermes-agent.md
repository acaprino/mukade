# Hermes Agent

[Compare harnesses](README.md) · [Native format](../../harnesses/hermes-agent.md) · [Import verification](../../verification/2026-11-12-hermes-writer-live.md)

Select the directory holding `state.db`. The standard Windows folder is under Local AppData. On macOS and Linux use `~/.hermes`. A named profile has its own database under `profiles/NAME/`.

```powershell
$env:HERMES_HOME = Join-Path $env:LOCALAPPDATA 'hermes'
mukade list hermes --children
$session = Read-Host 'Full Hermes session ID'
mukade dump hermes $session --output .\hermes.json
```

The default list hides several internal runs, subagents and superseded compaction segments. Use `--children` for the wider listing. Reading the latest segment of a rotated chain can join earlier segments. Schemas older than 32 are refused. For a single-session Hermes JSONL export use `mukade dump hermes x --from-file export.jsonl`.

## Quick launch

Press **Alt+5** to launch `hermes` in the chosen folder. These options can be combined. Open **CLI settings** to edit the options below. Use **Save as defaults** for all copies or **Pin setup** for a single folder and installation.

| Vago option | Native arguments | Effect |
| --- | --- | --- |
| `tui` | `--tui` | Start the modern terminal interface instead of the classic prompt. |
| `yolo` | `--yolo` | Bypass approval prompts for dangerous commands. Only use this in a trusted, isolated environment. Approval of new shell hooks is a separate setting. |

See the [Hermes CLI argument definitions](https://github.com/NousResearch/hermes-agent/blob/main/hermes_cli/_parser.py) and the selected installation's `hermes --help`.

[Choose recent folders and save defaults](README.md#quick-launch) · [Use these options in Vago](../vago.md#launch-in-a-project-folder)

## Import and resume

`mukade write hermes .\session.json` stages a Claude-shaped transcript and invokes `hermes sessions import`. Hermes allocates the ID and can start its gateway. It retains text, merges adjacent turns of the same role and may filter leading context tags. Historical tools travel as text. Use an existing local directory for `--cwd`.

Allow time for gateway startup. If the result is uncertain, check `hermes sessions list` in the same profile first. Resume with `hermes chat -Q --resume NEW_ID -q "What remains?"`. Reserved IDs, explicit destination paths and native compaction are unavailable.

## Models and chat

Hermes records prompts. It supports `ask` with provider, model and reasoning settings, but lacks ephemeral runs, source-model summaries and a Mukade model listing. For [swarm chat](../chat.md), preview `mukade chat trust hermes --dry-run`. The trust command installs and enables the plugin. Repeat after changing Mukade versions or executable paths.
