# Troubleshooting and recovery

[Command reference](commands.md) · [Storage locations](configuration.md) · [Supported harnesses](harnesses/README.md)

**If a write may have started, inspect the destination before trying again.** Keep stdout, stderr, any receipt and the selected profile paths. A failed follow-up step can leave a complete native session.

## Exit codes

Read `$LASTEXITCODE` in PowerShell or `$?` in Bash immediately after the command. In the desktop app you can open **Help** with **F1** even when the CLI is unavailable.

| Code | Meaning in the main CLI | What to do |
| --- | --- | --- |
| 0 | Completed, sometimes with a warning | Inspect the result. A list can be empty, Git can return a note and a partial output pipe can close early. |
| 1 | Invalid usage | Check the subcommand, positional arguments and supported flags with `--help`. |
| 2 | Refused or missing | Resolve the named profile, ID, capability or configuration conflict. Repeating unchanged arguments will usually repeat the refusal. |
| 4 | Operation failed | Inspect the failing stage, executable, provider response status or deadline. Earlier tool actions may already have run. |
| 5 | Read failure, uncertain import, partial transfer or cleanup needed | Inspect the named ID, file, child, resume result or `leftover` before writing or asking again. |

`vago` reports 0 or 1. `mukade factory` has command-specific meanings such as `baseline` returning 1 for an outdated source and `repin` returning 2 for required AI review. `chat launch` and `handoff --run` can return the launched process's exit status. For [host requests](automation.md), read the individual reply.

## The window or command cannot find a program

Use `Get-Command mukade -All` in PowerShell or `type -a mukade` in Bash to identify other copies. In the Windows release directory, run `.\mukade.exe --version` to check the local one.

Run `mukade --identity`, `mukade harnesses --json` and `vago list --json`. Compare the resolved executable with **Settings → About** and **Harnesses**. A recognized history can outlive an installation. Restore a complete, matching release if chat, plugin or Vago commands are missing. Check WebView2 if the Windows UI fails to open.

A terminal's environment changes affect processes started from that terminal. Restart the window from the configured environment. For a portable copy, launch it after moving, scan the new path and check for **Repair**. [Installation recovery](managing-harnesses.md).

## Finding a session

| Symptom | Next check |
| --- | --- |
| The inventory shows sessions but `list` needs a root | Pass `--root PATH` or set the [store variable](configuration.md). Verify the same profile and machine. |
| No matching installation or several matches | Run `mukade detect PATH` and `mukade scan DIRECTORY`. Narrow to the actual store and give the explicit harness ID. |
| Empty or ambiguous result | Use the full ID including any parent prefix. Include `--children` and archived rows. Check another profile or installation. |
| A hosted or unreadable row | Inspect `unreadable`. For a surviving checkout use [Work on disk](work-and-handoff.md). A local index cannot reconstruct a cloud chat. |
| A transcript is huge or unfinished | Wait for a live turn to finish. Use [overview, clip or stream](../reading-large-sessions.md) for inspection. Export a full document for import. |
| Antigravity IDE appears as CLI | Specify `antigravity_ide`. The layout is shared. Legacy encrypted conversations cannot be converted. |

## Moving a session

1. Read the [receipt](moving-sessions.md#reading-the-receipt-and-the-manifest). Look for a new ID, destination location, earlier transfer, warnings and losses. Refresh the destination listing. If the parent exists and children failed, inspect each child separately.
2. If only resume failed, use the saved resume command in the correct project and profile. If only the manifest file failed, preserve the receipt. Another hop normally creates another copy.
3. For an uncertain OpenCode or Hermes import, inspect the exact database or profile used by the native program. Check provider, project and model IDs. Avoid an in-memory database for persistent work.
4. An occupied `--dest-id` protects a previous write. A `source changed` message protects a different capture. Compare the original hash and review the new history before authorizing a new copy. See [retry controls](automation.md#retrying-safely).

A clipped preview or a stream cannot be imported. Export again without either option. For a failed portable summary, check whether a readable summary exists. For a long history, [choose a supported compaction mode](what-travels.md). A model-generated summary may create billable requests.

## Ask and models

If **Ask** is unavailable for a session, check for an installed harness with ephemeral sessions and full tool suppression. See [Ask about a session](../desktop.md#ask-about-a-session).

- **No model list.** Check `models` in `mukade harnesses --json`. A harness can answer without providing a list. A direct endpoint can support generation without a discovery route. Try a documented deployment ID.
- **Unexpected provider.** Check the profile, model and provider together. `remote` means API access, even for localhost. Confirm the URL and the server's own forwarding settings before sending private text.
- **Unsupported options.** Review [harness restrictions](ask-and-models.md#what-each-harness-takes). Read `no_tools.partial` on Codex. Investigate plugins or policy conflicts before relaxing restrictions.
- **Empty or incomplete answer.** Check `ok`, `truncated`, token budget and timeout. Reasoning may consume the reply budget. Inspect usage even after failure. Verify `structured_via` and parse `text` separately from the outer JSON.
- **Tool or image error.** Check the actual route, MCP server, [file limits](mcp-vision.md#bounds-and-failures) and `tool_calls`. Confirm any external effects before rerunning.
- **A saved profile is missing, or every profile fails.** A profile in the [vault](remote-models.md#keep-profiles-and-keys-in-the-vault) needs `MUKADE_VAULT_PASSPHRASE` in the calling terminal, and a wrong passphrase stops every saved profile. See [endpoint errors](#remote-members).
- **No registry snapshot.** Run `mukade models status`. Refresh with `mukade models sync`, or restore a previous accepted snapshot with `--previous`. Saved profiles stay fixed.

## Chat

| Symptom | Recovery |
| --- | --- |
| `data_folder_refused` | Use an absolute, private, local `MUKADE_DATA_DIR` outside repositories and synchronized locations. Point every participant at the same directory. |
| Service stopped, unreachable or outdated | Check `mukade chat status`. Start it before manual room commands. For an old version, stop and start after coordinating with other participants. If the port is busy, omit `--port` or select a free one. |
| Agent never joins | Check [launch requirements](chat.md#launch-an-agent). Review trust for Codex or Hermes. Prompt OpenCode once. Restart sessions after a persistent MCP change. |
| Member reads but cannot answer | Check its role and tools. A worker signals against a lead instruction. Antigravity CLI needs a connection for replies. |
| Role change refused | Check that the room is open. Use the host handle and the target member ID. Only active non-host members can change roles. [Try a local example](swarm.md#try-a-room-without-a-model). |
| Invalid RFC 3339 timestamp | Pass a timestamp such as `2026-01-01T00:00:00Z` to `ledger --since` or `--until`. [Filter the ledger](swarm.md#filter-and-export-the-ledger). |
| No wake or repeated events | Address the current member name. Check listen time and wake count. A custom MCP reader must acknowledge batches. |
| `stale_member` | Rejoin by member ID and use the new handle. The host can retire an abandoned member. |
| Configuration conflict | Preview `connect` or `disconnect` with `--dry-run`. Inspect the existing entry and `bus/backups`. Keep unrelated user settings. |

## Remote members

`unknown_endpoint` means the profile is missing from this data folder. When the message adds that `endpoints.vault` is sealed, the profile may be in the [vault](remote-models.md#keep-profiles-and-keys-in-the-vault): set `MUKADE_VAULT_PASSPHRASE` in the calling terminal. For `key_missing` or `key_unusable` check the named variable in the calling terminal without printing the secret. For `invalid_endpoint` review the protocol, URL, deployment name, context window and output field; a new vault also needs a passphrase of at least 12 characters. For `endpoints_unreadable` back up the profile file and check permissions and executable versions before editing. When it says a name is also in `endpoints.vault`, remove one of the two copies with `mukade endpoints remove NAME`.

`vault_locked` means `MUKADE_VAULT_PASSPHRASE` is not set, is set but empty, or is wrong. A wrong passphrase stops every saved profile, `endpoints.json`'s included: correct it, or unset it to use the plain profiles alone. After `mukade endpoints passphrase`, the old passphrase no longer opens this vault, but it still opens any copy made before the change. `vault_unreadable` means the vault is damaged, written by a newer Mukade, or refused by its folder's rules. Keep a backup copy of `endpoints.vault`: a damaged vault cannot be repaired, and a lost passphrase cannot be recovered.

A reviewer answers addressed messages only. Read its `joined` name, `failed` or `withheld` status and final `done.reason`. On `provider_failure` check access and route limits. A server warning about low prompt counts can indicate silent truncation. [Remote member diagnostics](chat-remote.md#read-the-report).

## Plugins and factory

- **Unavailable source.** Verify Git access, local paths and the selected stable release, tag or commit. Keep the existing installation until the source resolves.
- **Pending or stale plan.** Review the changed profile, source or artifact and run **Check now** again. An open review pauses automatic changes. Inspect **Activity** for warnings and unowned installations. [Adopt a copy](plugins.md#adopt-a-copy-or-change-profiles) only when its identity matches.
- **Missing variant.** Back up the project and consider **Rebuild (no AI)** for an older exporter. Changed source decisions need **Harmonize again**. Inspect the latest run before starting a second job.
- **Unexpected reinstall.** Pause sync and inspect selected cells, restoration and removal policy before resetting or moving a profile.
- **Factory unavailable.** Keep the release resources with the executables. For a source build verify Python, Git and curl. Review MCP registrations after moving Mukade.

## Report a reproducible problem

Include the operating system, Mukade and harness versions, exact operation, exit status, expected result and a minimal sanitized reproduction in a [GitHub issue](https://github.com/acaprino/mukade/issues/new). Remove tokens, handles, personal paths, private code and transcript data. Avoid uploading an entire profile, room export, archive or data directory.
