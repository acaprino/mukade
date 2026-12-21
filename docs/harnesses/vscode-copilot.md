# VS Code Copilot

GitHub Copilot Chat in Visual Studio Code. mukade reads local sessions from VS Code's `User`
directory (`workspaceStorage/<hash>/chatSessions/*.{jsonl,json}` paired with `workspace.json` for
project folders, plus `globalStorage/emptyWindowChatSessions/*.{jsonl,json}`) and hops them into
every supported destination. Verified on Windows 11 (2026-11-30): 23 workspaces, 121 v3 `.jsonl`
delta-log sessions + 2 empty-window sessions.

## Status in mukade

| | |
|---|---|
| **Read** (`list`, `dump`) | ✅ v3 append-only `.jsonl` delta logs (`kind: 0/1/2`, including splice index `i`) and legacy `.json` snapshots. Prompts, markdown answers, thinking blocks, tool calls/results, models, folders and errors |
| **Write / Hop as destination** | ❌ source-only (refused, exit 2) |
| **Hop as source** | ✅ into all supported destinations |
| **Resume / Handoff / Summary / Chat** | ❌ refused (open chats directly in VS Code) |
| **Ask, models** | ❌ no headless run: refused (exit 2) |
| **mukade name** | `vscode_copilot` |

## Quick start

```powershell
$env:MUKADE_VSCODE_COPILOT_HOME = "$env:APPDATA\Code\User"
mukade list vscode_copilot
mukade dump vscode_copilot YOUR_SESSION_ID
mukade hop vscode_copilot YOUR_SESSION_ID claude_code --cwd 'C:\work\my-project'
```
