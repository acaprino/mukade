# Antigravity IDE

Google's Antigravity IDE (`~/.gemini/antigravity`). mukade reads its conversations from the local
SQLite databases (sharing the schema-1 protobuf reader with [Antigravity CLI](antigravity.md)) and
hops them into every supported destination. Verified on Windows 11 (2026-11-30): store at
`~/.gemini/antigravity/conversations/*.db` (`user_version = 1`, same 7 tables, `step_format = 0`)
and launcher `%LOCALAPPDATA%\Programs\Antigravity IDE\bin\antigravity-ide.cmd` (`--version` → `1.107.0`).

## Status in mukade

| | |
|---|---|
| **Read** (`list`, `dump`) | ✅ `conversations/<id>.db`, opened read-only with its WAL; schema 1, seven tables, `step_format` 0. Legacy `.pb` files are listed as unreadable |
| **Write / Hop as destination** | ❌ source-only (refused, exit 2; gated on live IDE writer verification) |
| **Hop as source** | ✅ into all supported destinations |
| **Resume / Handoff / Summary / Chat** | ❌ refused (open conversations directly in Antigravity IDE) |
| **Ask, models** | ❌ no headless run: refused (exit 2) |
| **mukade name** | `antigravity_ide` |

## Quick start

```powershell
$env:MUKADE_AGY_IDE_HOME = "$HOME\.gemini\antigravity"
mukade list antigravity_ide
mukade dump antigravity_ide YOUR_CONVERSATION_ID
mukade hop antigravity_ide YOUR_CONVERSATION_ID claude_code --cwd 'C:\work\my-project'
```
