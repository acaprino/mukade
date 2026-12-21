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

## Write and continue

```powershell
mukade write deepseek_harness .\session.json --cwd 'D:\work\modules'
```

Supply a project path that is absolute on this machine, particularly when moving between operating systems. A reserved UUID becomes `session-UUID`. The destination chooses its own path. Native compaction is unavailable. Shell calls need a matching dialect and a description to translate.

Start from the recorded directory with `dsh --profile headless --session-id NEW_ID "Continue the review"`. The task and answer are appended to the log. Mukade offers the command for copying because this harness has no interactive resume screen.

## Ask or join

`mukade ask deepseek_harness --provider PROVIDER --model MODEL "Summarize the task"` requires both values together if either is specified. Configure effort through the profile. Each run persists. There is no model-list command or source summary mode. A [chat launch](../chat.md) loads a temporary room patch. For a headless task, pass the harness's own task arguments after `--`.
