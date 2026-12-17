# Manage harness installations

Open **Harnesses** in Mukade. Choose **Install** on a missing harness or select an existing copy
under **Copies on this computer**. Check the program, profile, login and other apps that use it.
**Open terminal** launches that copy. **History** shows the last 100 maintenance events.

## Choose an operation

| Action | What changes |
|---|---|
| Install | Runs the chosen installer. Review its source and any changes it can make to your shell. |
| Update | Uses the detected method. Where supported, you can choose an exact release. |
| Repair | Reinstalls the selected release where available or runs the vendor's repair command. |
| Clean | Removes the listed disposable files. Sessions, logins, settings and Claude plans stay in place by default. |
| Reset | Permanently erases the selected profile, including sessions, settings, plugins and local logins. Keeps the program. |
| Uninstall a system copy | Removes the selected program. The profile stays on disk. |
| Uninstall a portable copy | Deletes the whole portable folder, including its profile. |
| Roll back | Switches a portable launcher to its previous program version. Profile data stays at its current revision. |

For Claude Code, you can explicitly include plans, todos, backups and downloads in **Clean**
with the extra checkbox or `vago clean claude_code --deep`. Review the paths before confirming.

Close any sessions using that profile. For a copy installed with npm, close the sessions that use
other profiles too before **Update**, **Repair** or **Uninstall**: they run from the same files.
On Windows, Vago checks the running program's
profile settings. A process with its working directory inside the profile can also block Clean or Reset.
If Vago cannot identify the profile safely, close the process named in the message.
A service that the plan lists for shutdown stays stopped. If shutting it down changes the files
selected for removal, preview the operation again.
Review the paths and warnings before approving changes. A shared profile affects every program
that uses it. Reset of a default Claude Code profile also removes its adjacent `.claude.json`.
OpenCode uses its own subfolders for data, configuration, state and cache. Check all the paths.
Credentials in an operating system keychain can survive a reset. Back up anything you want to keep.

Mukade checks the plan again before applying it. If files changed or the profile is busy,
close the other program and preview again. If a reset was interrupted, choose **Recover reset**
and review whether it will return the original profile or finish erasing the old data.
Recovery cannot undo a completed reset.

## Available installers

| Harness | System installation | Portable copy |
|---|---|---|
| Codex | Standalone or npm | Yes |
| Claude Code | Native or npm | Yes |
| OpenCode | npm or vendor script on macOS and Linux | Yes |
| Pi | npm | Yes |
| DeepSeek Harness | npm | Yes |
| Hermes | Vendor script | No |
| Antigravity CLI | Vendor script or WinGet on Windows | No |

Use the original installer for bundled programs and unknown installation methods. A global npm
installation requires npm on PATH and a writable global prefix. Reset is unavailable for Hermes,
DeepSeek Harness and unverified managed Pi installations on Windows.

For a **portable copy**, choose a new absolute folder under an existing directory. On x64 and
ARM64 Windows, macOS and Linux, Vago uses curl and tar to download and unpack a pinned Node.js
release. It verifies the archive against the published SHA-256 digest and keeps a local copy
for future installs. Set `VAGO_USE_SYSTEM_NODE=1` to use your own Node.js and npm instead.

Launch the program from the portable folder and sign in there. Keep this folder private.
Before moving an older copy, use **Repair** to refresh its launcher. Close the program,
move the entire folder, then launch it from its new location and use **Scan folder**.
The launcher updates internal paths in supported configuration files and in the Codex and
OpenCode session databases. External projects and transcripts stay unchanged. Check custom
scripts and settings that may still refer to the old location. If migration fails, close
the harness and try opening it again. The launcher records the new location after migration.
If you start the program several times right after a move, the first launch updates the paths and
the others wait for it.

If you already moved a copy with the 0.1.8 launcher, scan its new folder. When the copy
shows **Moved folder**, open its details and use **Repair** on the computer that created
it. This also covers a launcher that recorded the new location without migrating paths.
Then refresh the plugin inventory. A scan retires the missing location of a recognized
managed copy and keeps any other installation that now occupies the old folder.

OpenCode updates internal project and session directories, including the 2.6 session
format. Pi stores the working directory in the transcript. A Pi session for a project
inside the moved folder cannot reopen while the original directory is missing. To resume
it, restore the original location. Sessions for external projects keep their paths.

Management requires the receipt on the computer that created the copy. If an installation
fails, inspect the destination before retrying. It can contain files added during setup.

## From the command line

Use the `vago` executable beside Mukade. The examples below only preview changes.

```powershell
vago install codex --dry-run
vago install codex --method npm --dry-run
vago install codex --portable 'D:\Tools\My Codex' --dry-run
vago update codex --dry-run
vago repair codex --dry-run
vago clean codex --dry-run
vago reset codex --dry-run
vago rollback 'D:\Tools\My Codex' --dry-run
vago uninstall codex --dry-run
vago recover codex --dry-run
```

Use `vago list --json` to find the exact target if several copies are installed. For a specific
release, add `--to-version X.Y.Z` to install or update. Omit `--dry-run` for interactive confirmation.
For scripts, preview with `--dry-run --json`, review the returned plan and repeat the same request
with `--confirm <id>` in place of `--dry-run`. A changed plan requires another review. The shortcut
`--yes` cannot approve deletion or downloaded installer scripts.

Use `vago history` for recent events. The full journal lives in `journal.jsonl` in Vago's data folder.
To keep selected plugins up to date, [configure plugin sync](plugins.md). Automatic sync can
reinstall selected plugins after a reset. Disable it first if you want to keep the profile empty.
