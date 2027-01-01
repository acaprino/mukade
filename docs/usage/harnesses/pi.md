# Pi

[Compare harnesses](README.md) · [Native format](../../harnesses/pi.md)

Pi is a convenient destination for a [trial hop](../getting-started.md). Mukade can write the JSONL file and read it back without starting a model. Running the new session still requires Pi and its configured provider.

```powershell
$env:PI_CODING_AGENT_DIR = Join-Path $HOME '.pi\agent'
mukade list pi
$session = Read-Host 'Full Pi session ID'
mukade dump pi $session --all-branches --output .\tree.json
```

## Quick launch

Press **Alt+4** to open `pi` in the selected folder. Choose at most one project trust option. The session and tool options are independent. Open **CLI settings** to edit the options below. Use **Save as defaults** for all copies or **Pin setup** for a single folder and installation.

| Vago option | Native arguments | Effect |
| --- | --- | --- |
| `no-approve` | `--no-approve` | Ignore project-local files that require trust. |
| `approve` | `--approve` | Trust project-local files for this run. They may include executable extensions. This is a project trust decision, separate from tool permissions. |
| `no-session` | `--no-session` | Keep this session in memory. It will be absent from the saved session list. |
| `no-tools` | `--no-tools` | Start with tools disabled. |

See the [Pi command-line reference](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/cli.md). Checked with `pi --help` in 1.12.0.

[Choose recent folders and save defaults](README.md#quick-launch) · [Use these options in Vago](../vago.md#launch-in-a-project-folder)

## Find the right file

Mukade looks in `sessions/` under the selected agent directory. Pi sessions saved elsewhere with `--session-dir`, `PI_CODING_AGENT_SESSION_DIR` or `sessionDir` can be absent. Read a known standalone log with `mukade dump pi x --from-file PATH`. Pi also supports source-model summaries from a file.

## Resume in Pi

The receipt's headless form is `pi -p --session FILE "What remains?"`. Pass the session **file path**. The project path inside the transcript matters. Moving a portable folder does not rewrite it. Restore the original checkout location when necessary.

Pi can retain a branch tree and native compaction. A branch that would change the active leaf can be dropped. Set `--dest-protocol` only when you know what Pi's provider uses for reasoning replay.

## Ask or join a room

`mukade models pi` lists configured choices. Select a model ID with `mukade ask pi --model MODEL_ID "Explain this design"`. A separate agent directory can still share resources such as user skills. With `--no-tools`, Pi must support the required switches and the selected history must be compatible. [Chat launch](../chat.md) loads a temporary extension for the session.
