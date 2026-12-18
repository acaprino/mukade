# Continue from the project folder

[User manual](README.md) · [Find sessions](finding-sessions.md) · [Copy a readable conversation](moving-sessions.md)

A Codex desktop chat may be hosted on ChatGPT while its project is local. A deleted transcript can also leave an index entry. If the row still has a folder, Mukade can inspect Git and prepare a note for another agent. It cannot retrieve the missing dialogue, decisions or unsaved plans.

## In the window

Select the row and press **D**. Check **Work on disk** for the project path, branch, worktrees, uncommitted paths and commits absent from known remotes. A row marked **at risk** deserves attention before changing branches or replacing a checkout. A cached result can take a minute to refresh.

For an unreadable session with a local folder, press **S** or choose **Start in…**. Select a destination. Edit the note to include the goal, the last result you verified and what the next agent should avoid changing. **Start** writes the note and launches the agent in that directory.

## `mukade work`

```powershell
$store = Join-Path $HOME '.codex'
mukade list codex --root $store
$thread = Read-Host 'Full thread ID'
mukade work codex $thread --root $store --json
```

Omit `--json` for a readable summary. In JSON, check `folder`, `repositories` and `note`. Each repository contains branches, worktrees and any Git error. The command checks the containing repository or up to 20 direct child repositories when the folder is outside a repository.

- **Ahead** compares the branch to its upstream. **Commits on no remote** checks all known remote-tracking refs. It also works for a branch without an upstream. Mukade does no fetch.
- **Uncommitted** includes tracked changes and untracked paths, excluding ignored files. Git can run repository-specific filters when inspecting status. Check that you trust the directory first.
- A missing directory, unavailable Git or no repository can produce a successful report with a note. A missing recorded folder is a refusal. An unreadable worktree has an error, so a zero count there is inconclusive.

## `mukade handoff`

```powershell
mukade handoff codex $thread claude_code --root $store
```

The command prints the note, the saved path and a JSON array with the proposed launch command. Review the saved file. Add context that Git cannot supply. You can run the printed command from the project directory using that edited note.

Each invocation creates a separate file under `handoffs/` in [Mukade's data folder](configuration.md). With `--run`, Mukade creates a new note, starts the agent immediately and returns its exit status. The destination receives a first prompt pointing to that file. This can incur model charges. Only `claude_code`, `codex` and `antigravity` support this start mode.

The default text comes from `handoff-prompts/continue.md` beside the executable. Changing that template affects future notes. Keep a backup of edits when moving installations. For project-specific instructions, edit the individual note instead.
