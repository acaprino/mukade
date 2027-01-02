# Install and maintain a harness

[Harness inventory](vago.md) · [Supported capabilities](harnesses/README.md) · [Plugin sync](plugins.md)

Open **Harnesses** and choose **By harness** to see which executable Mukade would use. Select **All copies** to manage a specific installation. A newer copy may use the same profile as an older one. Compare the program path, version, profile, login status and other users of that profile before making changes.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/screenshots/harnesses-dark.png">
  <img src="../assets/screenshots/harnesses-light.png" alt="Example Harnesses inventory showing the active program, installed versions and missing programs.">
</picture>

## Launch a copy

Choose **Launch in…** on the selected installation to open [Quick launch](harnesses/README.md#quick-launch) with its profile. Select a recent project, enter a full path or browse. Review any saved flags before launching. **Open terminal** still starts the copy with its normal settings. On Windows it starts in your home folder.

## Install or update

1. Choose **Install** on a missing harness, or select an existing copy for **Update**. **Check for updates** reads upstream feeds. If a feed fails, the latest version remains unknown.
2. Select a supported method and version. For a portable copy choose a new absolute folder under an existing directory. Read all planned downloads, commands, affected paths and shell changes.
3. Close the processes listed in the plan. For npm updates, repairs and removals, close sessions from other profiles using the same installed files too. A service stopped by the operation stays stopped.
4. Confirm the current plan. If files changed or the program is busy, inspect the new preview. On Windows, even a process with its working directory inside the profile can block maintenance.
5. Check **History** for the last 100 events. Launch the selected copy with **Open terminal** and sign in to that profile. If setup failed, inspect the destination for files already created before retrying.

## Available installers

| Harness | System installation | Portable copy |
| --- | --- | --- |
| Codex | Standalone or npm | Yes |
| Claude Code | Native or npm | Yes |
| OpenCode | npm or vendor script on Linux and macOS | Yes |
| Pi | npm | Yes |
| DeepSeek Harness | npm | Yes |
| Hermes Agent | Vendor script | — |
| Antigravity CLI | Vendor script or Windows WinGet | — |

Use the original installation method for a bundled or unknown copy. Global npm installs need npm on PATH and a writable global prefix. On Windows, macOS and Linux x64 or ARM64, portable setup uses curl and tar to obtain a pinned Node.js build, checks its published SHA-256 digest and caches the archive. Set `VAGO_USE_SYSTEM_NODE=1` to use your installed Node.js and npm.

## Choose an operation

| Goal | Action | What changes |
| --- | --- | --- |
| Fix a broken program or launcher | **Repair** | Reinstalls the selected release where possible or runs the vendor repair command |
| Return to an earlier portable release | **Roll back** | Switches the program version. Profile data stays at its current revision. |
| Free space | **Clean** | Removes listed disposable files. Sessions, settings, logins and Claude plans normally stay. Deep clean can include Claude plans, todos, backups and downloads. |
| Start with a blank profile | **Reset** | Permanently erases the selected profile, including sessions, settings, local logins and plugins. The executable remains. |
| Remove a system installation | **Uninstall** | Removes the program and leaves the profile |
| Remove a portable copy | **Uninstall** | Deletes the whole portable directory, including its profile |
| Stop tracking a path | **Forget copy** | Removes the portable registration. Files stay where they are. |

> [!WARNING]
> Back up the entire profile before reset or removal. Pause [automatic sync](plugins.md#choose-when-to-sync) to prevent selected plugins returning after reset. Every installation sharing that profile can be affected.

A default Claude Code reset also removes the adjacent `.claude.json`. OpenCode can use separate configuration, data, state and cache directories. Check all of them. Credentials in the OS keychain may survive. Reset is unavailable for Hermes, DeepSeek Harness and unverified managed Pi installations on Windows.

After an interrupted reset, choose **Recover reset**. Check whether the preview would restore the original profile or finish erasing old data. Recovery cannot undo a completed reset.

## Move a portable copy

1. Keep the installation receipt on the original computer. For an older launcher, run **Repair** before the move. Close the program, back up and move the entire private folder.
2. Launch from the new location. The first launch updates supported configuration paths and Codex and OpenCode session database paths. Concurrent launches wait. If migration fails, close the program and retry.
3. Use **Scan → A folder…** in the new location. A missing former path is retired for a recognized managed copy. Another installation occupying the old path stays registered.
4. A copy already moved with the 0.1.8 launcher can show **Moved folder**. Open its details and **Repair** on the original computer. Refresh the plugin inventory.
5. Inspect custom scripts and the last session's project directory. External project paths and transcript contents stay unchanged. Pi records paths in the transcript. A session referring to a project inside the moved folder may require restoring the original path.

## From the command line

Use [Vago](vago.md) with the exact target from `vago list --json`. These examples only request plans. Availability depends on the selected installation.

```powershell
vago install codex --portable 'D:\Tools\My Codex' --dry-run
vago update codex --dry-run
vago repair codex --dry-run
vago rollback 'D:\Tools\My Codex' --dry-run
vago clean claude_code --deep --dry-run
vago reset codex --dry-run
vago recover codex --dry-run
vago uninstall codex --dry-run
```

Omit `--dry-run` for interactive confirmation. For scripts, [review and confirm the exact plan](vago.md#confirm-a-maintenance-plan).
