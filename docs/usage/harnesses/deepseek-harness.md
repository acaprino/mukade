# DeepSeek Harness

[Compare harnesses](README.md) · [Native format](../../harnesses/deepseek-harness.md) · [Writer verification](../../verification/2026-11-12-dsh-writer-live.md)

Use the ID `deepseek_harness` for the `dsh` executable. The session header supplies the project path, session ID and relationships. Avoid deriving these from the folder name.

```powershell
$env:DSH_HOME = Join-Path $HOME '.dsh'
mukade list deepseek_harness --children
$session = Read-Host 'Full session ID'
mukade dump deepseek_harness $session --output .\dsh.json
```

The reader handles version 4 compressed logs. An older-only format can appear as unreadable. A damaged final frame may be omitted with a warning. A saved log can also be opened with `--from-file`.

## Quick launch

Press **Alt+6** to start `dsh web` with the selected working directory. Vago opens the browser interface through the web profile. Both switches belong to that profile and can be combined. Open **CLI settings** to edit the options below. Use **Save as defaults** for all copies or **Pin setup** for a single folder and installation.

| Vago option | Native arguments | Effect |
| --- | --- | --- |
| `no-open` | `--no-open` | Start the server without opening the default browser. Use the URL in the terminal. |
| `free-port` | `--port 0` | Ask the operating system for an available port. Useful when another session is running. |

Checked with `dsh web --help` in [DeepSeek Harness 0.4.0-rc.2](https://www.npmjs.com/package/@deepseek-ai/dsh/v/0.4.0-rc.2). See the [web profile arguments](https://github.com/deepseek-ai/deepseek-harness/blob/main/packages/bundle/web-app/src/startup.ts). Neither switch grants tool permissions.

[Choose recent folders and save defaults](README.md#quick-launch) · [Use these options in Vago](../vago.md#launch-in-a-project-folder)

## Write and continue

```powershell
mukade write deepseek_harness .\session.json --cwd 'D:\work\modules'
```

Supply a project path that is absolute on this machine, particularly when moving between operating systems. A reserved UUID becomes `session-UUID`. The destination chooses its own path. Native compaction is unavailable. Shell calls need a matching dialect and a description to translate.

Start from the recorded directory with `dsh --profile headless --session-id NEW_ID "Continue the review"`. The task and answer are appended to the log. Mukade offers the command for copying because this harness has no interactive resume screen.

## Ask or join

`mukade ask deepseek_harness --provider PROVIDER --model MODEL "Summarize the task"` requires both values together if either is specified. Configure effort through the profile. Each run persists. There is no model-list command or source summary mode. A [chat launch](../chat.md) loads a temporary room patch. For a headless task, pass the harness's own task arguments after `--`.
