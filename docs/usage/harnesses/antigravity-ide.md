# Antigravity IDE

[Compare harnesses](README.md) · [Database notes](../../harnesses/antigravity-ide.md)

Use the explicit ID `antigravity_ide`. Store detection reports `antigravity` because both products share a database layout. The IDE directory normally ends in `antigravity`, while the CLI directory ends in `antigravity-cli`.

## Copy an IDE conversation into Pi

```powershell
$ide = Join-Path $HOME '.gemini\antigravity'
mukade list antigravity_ide --root $ide
$session = Read-Host 'IDE conversation UUID'
mukade overview antigravity_ide $session --root $ide
mukade hop antigravity_ide $session pi --root $ide --dest-root "$HOME\.pi\agent"
```

For repeated use set `MUKADE_AGY_IDE_HOME` to the directory above `conversations/`. The reader supports schema-1 SQLite databases. A legacy encrypted `.pb` is listed as unreadable. If the original is still open, let it finish writing before making a copy.

## Limits

Mukade reads the IDE as a source only. Reopen an original in the IDE itself. Choose another harness for writing, resuming, asking or joining a room. For a long history, keep the full export or use [native compaction](../what-travels.md) at a compatible destination. If a folder is known but the transcript is unavailable, inspect [local Git work](../work-and-handoff.md).

## Quick launch

This integration reads saved IDE conversations. Its project folders can appear under **All recent**. Use **Ctrl+Shift+N** to start an [installed CLI](README.md#quick-launch) there. The IDE has no launch shortcut or CLI flags in Mukade.
