# Find and read a session

[User manual](README.md) · [Store paths](configuration.md) · [Move a session](moving-sessions.md)

Start with the program and profile that produced the conversation. The same agent can appear several times on one computer. A portable copy can have a completely separate history.

## In Sessions

Select an installation, then a project or **All**. The filter matches titles, IDs and folders. Expand a parent to see related sessions. **Overview** shows the recorded folder, the location under **Technical details**, parent and child relationships, Git work and any linked chat rooms. Select a relative in **Lineage** to follow it. **In rooms** takes you to the corresponding member.

Use the **Conversation** tab to read it and **Raw** for the saved records behind an entry. Expand a tool to see its input or result. **T** switches the turn range. **Reload** refreshes the stores. A live conversation can change while you are reading it.

## `mukade harnesses`

Run `mukade harnesses` to see which executable would run, its version, the default or configured store, and session and fork counts. This can start discovered programs with `--version`. A recognized store can exist without an executable. A version alone says nothing about whether you selected the right history.

### `mukade harnesses --json`

```sh
mukade harnesses --json
mukade harnesses codex --json
```

This form skips session enumeration. In `mukade.harnesses/1`, read each item's `executable`, `version`, `config`, `ask`, `models` and `no_tools`. Check for a null executable even if the adapter supports the operation. For all installed copies and shared profiles, use [Vago](vago.md).

## `mukade detect`

Use `mukade detect PATH` on a particular folder or OpenCode database. Inspect `candidates` and the evidence for each match. An empty directory gives no evidence. Both Antigravity products use the same layout, so explicitly name `antigravity_ide` for an IDE store.

## `mukade scan`

```powershell
mukade scan 'D:\Agents' --depth 5
mukade detect 'D:\Agents\team\agent'
```

Scan searches below a directory and reports stores, evidence and nearby executables. It skips links and common dependency, build and system directories. The default depth is eight levels. If `truncated` is true, narrow the starting folder or increase the depth. Use the specific store path if a parent has several matches.

The desktop's **Scan folder** (**+** above the list of sessions, or **Scan** in Harnesses) also registers portable copies through Vago. The session CLI's `scan` only locates installations. [Register or forget a portable copy](vago.md).

## `mukade list`

The desktop, inventory and `resume` can find standard paths automatically. For `list`, name the store explicitly or set its [environment variable](configuration.md#stores-and-executables).

```powershell
$store = Join-Path $HOME '.codex'
mukade list codex --root $store
mukade list codex --root $store --children --archived false
```

By default, archived entries are included and subagents are hidden. Forks can have their own rows. For an unambiguous layout, `mukade list --root PATH` infers the harness. If the result is empty, check both the path and the profile. A missing store can return an empty list successfully.

### The list output

Each line is one JSON object. Use the entire `id`, including any parent qualification. To filter in PowerShell, parse one line at a time.

```powershell
mukade list codex --root $store |
  ForEach-Object { $_ | ConvertFrom-Json } |
  Where-Object { $_.cwd -like '*modules*' } |
  Select-Object id, title, timestamp, unreadable
```

| Field | How to use it |
| --- | --- |
| `title`, `cwd`, `timestamp` | Distinguish similarly named sessions. Some records lack one or more values. |
| `location` | Find the transcript or database record. A database reference can identify a row inside a file. |
| `archived`, `live` | Check archive state and possible activity. A null live flag means the reader cannot tell. |
| `parent`, `kind` | Identify a fork or spawned session where recorded. |
| `unreadable` | Inspect the reason. An index can outlive a transcript. [Work on disk](work-and-handoff.md) may still be available. |

## `mukade overview`

```powershell
$session = Read-Host 'Full Codex thread ID'
mukade overview codex $session --root $store
```

Expect one listing row. Resolve a missing or ambiguous ID by selecting a more specific installation and copying the full ID again.

## `mukade resume`

Use the full ID from **Sessions** or `mukade list`. To reopen a Codex thread in the current terminal, run

```powershell
mukade resume codex $session
```

Mukade uses the harness's profile variable or, if unset, its standard location. To open a session from a different profile, use the same `--root` as for `list`. If the folder identifies one harness, you can omit its name. If the installation includes a launcher, Mukade uses it unless you specify an executable such as `--codex-exe PATH`.

```powershell
mukade resume $session --root $store
```

The harness starts in the recorded project folder if it exists, otherwise in the current folder. You continue the original conversation. Mukade sends no prompt and returns the harness's exit status. To open a separate terminal from the desktop, select the session and press **F9**.

If a session cannot open interactively, Mukade explains why and exits with code 2. For a Claude Code subagent, use the parent ID shown in the message to reopen the parent.

## `mukade dump`

```powershell
mukade dump codex $session --root $store --output .\session.json
```

A plain dump writes an importable UTF-8 document with metadata and ordered entries. Omit `--output` to print it. Avoid putting the export in a tracked project. For a supported native file outside a store, keep the ID position, for example `mukade dump claude_code x --from-file history.jsonl`. A [Mukade export](moving-sessions.md#mukade-write) goes to `write`.

### A session of any size

Use `--clip 4096` for a preview or `--stream` to process complete entries one line at a time. Neither form can be imported. Memory behavior depends on the adapter. See [Large sessions](../reading-large-sessions.md) before processing a large collection.
