# Find the right installation with Vago

`mukade harnesses` tells you which agent Mukade resolves. `vago list` inventories copies of that agent. Use **Vago** when several versions share a machine or when the wrong profile opens. The [Harnesses view](managing-harnesses.md) uses the same program, shipped as `vago.exe` beside `mukade.exe` on Windows.

## Identify a copy

```sh
vago --identity
vago list
vago list codex --json
vago describe TARGET --json
```

Copy the exact `target` from the list into the last command. Check the executable, installer method, program version, configuration, home, other programs sharing it, login presence and services. `vago run TARGET` starts that copy. For a missing conversation, compare its home with the [store used by Mukade](configuration.md).

Vago manages `claude_code`, `codex`, `opencode`, `pi`, `hermes`, `deepseek_harness` and `antigravity`. Mukade can also read Antigravity IDE and VS Code Copilot stores.

## Launch in a project folder

Use `vago run TARGET [--cwd ABSOLUTE_FOLDER] [--flag OPTION]...`. With no folder, the child inherits Vago's working directory. With no flags, the selected CLI starts with its normal settings. DeepSeek starts its web profile. The desktop's saved defaults apply only to Quick launch.

```powershell
vago run codex --cwd 'D:\Work\My app' --flag read-only --flag no-alt-screen --dry-run
vago run claude_code --cwd 'D:\Work\My app' --flag plan
vago run 'D:\Tools\My Codex' --cwd 'D:\Work\My app' --flag workspace-write
```

Choose the **Vago option** from the [selected harness's table](harnesses/README.md#quick-launch). Repeat `--flag` for independent switches. For example, `--flag read-only` expands to the two Codex arguments `--sandbox read-only`. Vago rejects missing folders, unknown or repeated options and conflicting modes. Add `--dry-run` to see the resolved command and working folder before running it.

## Discover portable copies

```powershell
vago scan 'D:\Tools' 'E:\Portable' --json
vago list --json
```

Scan registers recognized `vago-portable.json` markers up to six levels below each folder. It skips nested contents of a recognized installation, `.git`, `node_modules` and `target`. An unreadable, unsupported or invalid marker produces a warning. Use [Mukade scan](finding-sessions.md) for a custom session store without a portable launcher.

`vago forget 'D:\Tools\old-codex'` removes the registration even if the directory still exists. Uninstalling and forgetting have [different effects](managing-harnesses.md#choose-an-operation).

Registrations live in `portables.json` under [Mukade's data folder](configuration.md#where-its-files-go). `VAGO_PORTABLES_FILE` can select a separate file. Writers use `portables.json.lock`. Set an absolute `MUKADE_DATA_DIR`. A relative directory can leave portable copies out of the list and prevent scans and edits.

On first use without a new list, Vago can copy the earlier 0.1.7 list from the user profile. The old file remains under `%LOCALAPPDATA%\Vago`, `~/Library/Application Support/Vago` or the XDG data directory's `vago` folder. Subsequent edits use the new list.

## Choose a version

| Command | What it reads |
| --- | --- |
| `vago versions pi --offline --json` | The local catalog |
| `vago versions pi --json` | The upstream feed, excluding platform-specific npm builds presented as separate versions |
| `vago list --check-updates --json` | Feeds for installed harnesses, using npm distribution tags for npm packages |
| `vago history --json` | Recent maintenance events. The full journal is `journal.jsonl` in Vago's data directory. |

## Confirm a maintenance plan

Start with `vago update TARGET --dry-run --json`. Review the paths, services, version and warnings. For supported installs and updates use `--to-version X.Y.Z` to select a release. `install` also accepts `--method npm|native|standalone|script|winget` or `--portable NEW_FOLDER` where available.

When the plan matches the intended change, repeat the same request with `--confirm PLAN_ID` in place of `--dry-run`. A stale ID requires a fresh review. `--yes` cannot approve deletions or downloaded installer scripts. [Maintenance actions and recovery](managing-harnesses.md) covers the effects of each operation.

## Script output

Use `--json`. The contracts for list, describe, scan, forget and versions are `vago.installations/1`, `vago.description/1`, `vago.scan/1`, `vago.forget/1` and `vago.versions/1`. Exit 0 indicates success. Exit 1 indicates an error with a reason on stderr. Inspect warnings even when the command succeeded.

[Harness facts](../vago/superpowers/specs/2026-12-08-vago-harness-facts.md) · [Recorded checks](../vago/verification/)
