# VS Code Copilot

[Compare harnesses](README.md) · [Storage formats](../../harnesses/vscode-copilot.md)

Select VS Code's **User** directory, one level above `workspaceStorage` and `globalStorage`. Mukade can read local Copilot Chat history in workspace and empty-window stores.

| Platform | Standard User directory |
| --- | --- |
| Windows | `%APPDATA%\Code\User` |
| macOS | `~/Library/Application Support/Code/User` |
| Linux | `$XDG_CONFIG_HOME/Code/User` or `~/.config/Code/User` |

## Move a workspace chat

```powershell
$env:MUKADE_VSCODE_COPILOT_HOME = Join-Path $env:APPDATA 'Code\User'
mukade list vscode_copilot
$session = Read-Host 'Full chat ID'
mukade hop vscode_copilot $session claude_code --dest-root "$HOME\.claude" --cwd 'D:\work\modules'
```

Check the workspace path before confirming a destination. An empty-window conversation can lack a project folder. Use an explicit `--cwd` in that case. To transfer by file, use `mukade dump vscode_copilot $session --output .\copilot.json`.

## What to expect

Mukade reconstructs chats from v3 JSONL updates and legacy JSON snapshots. It can recover recorded prompts, answers, tool history and model metadata. Check the receipt for changes in the destination format. Keep VS Code for reopening the original. This source has no Mukade writer, model runner, chat launch or portable summary.

## Quick launch

This integration reads saved IDE conversations. Its project folders can appear under **All recent**. Use **Ctrl+Shift+N** to start an [installed CLI](README.md#quick-launch) there. The IDE has no launch shortcut or CLI flags in Mukade.
