# Claude Code

[Compare harnesses](README.md) · [Native format](../../harnesses/claude-code.md)

Use `claude_code` for sessions saved by the Claude Code CLI. Point Mukade at the configuration folder above `projects/`. A project directory name on disk may replace punctuation with dashes or include a hash. Use the listing's `cwd` to identify the actual checkout.

## Quick launch

Press **Alt+1** to choose a folder and a Claude Code installation. The base command is `claude`. Choose one permission mode and optionally enable verbose output. Open **CLI settings** to edit the options below. Use **Save as defaults** for all copies or **Pin setup** for a single folder and installation.

| Vago option | Native arguments | Effect |
| --- | --- | --- |
| `plan` | `--permission-mode plan` | Explore and plan before making changes. |
| `accept-edits` | `--permission-mode acceptEdits` | Accept file edits automatically. Commands can still require approval. |
| `dangerously-skip-permissions` | `--dangerously-skip-permissions` | Skip permission prompts. Use only in an isolated, trusted environment. |
| `verbose` | `--verbose` | Show detailed turn output. |

See the [Claude Code CLI reference](https://code.claude.com/docs/en/cli-reference) and [permission modes](https://code.claude.com/docs/en/permission-modes) for managed restrictions.

[Choose recent folders and save defaults](README.md#quick-launch) · [Use these options in Vago](../vago.md#launch-in-a-project-folder)

## Find a parent and its agents

```powershell
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
mukade list claude_code --children
$session = Read-Host 'Full parent ID'
mukade dump claude_code $session --children --output .\team.json
```

A child can have a qualified ID such as `PARENT.AGENT`. A history entry or agent metadata file may survive without a transcript. Wait for a live session to finish writing, then refresh. A subagent transcript can be inspected separately even when Claude Code cannot open it as an interactive root session.

## Continue here

```powershell
mukade write claude_code .\session.json --cwd 'D:\work\modules'
```

From that folder, run `claude --resume NEW_ID` using the receipt. The writer supports native compaction, linked children and forks when their origin is available. To transfer an edited or rewound path, see [branches](../what-travels.md#a-session-that-was-rewound-or-branched).

## Ask or coordinate

`mukade models claude_code` lists catalog aliases. Provider selection comes from Claude Code's configuration. `mukade ask claude_code --ephemeral "Explain a Git worktree"` requests a turn without saving a new session. [Tool restrictions](../ask-and-models.md) can refuse a managed policy that reintroduces tools. A [chat launch](../chat.md) loads a session plugin. Use `connect` for persistent access.
