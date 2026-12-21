# Vago and plugin sync on native Windows, 17 December 2026

A functional check of how Mukade manages harnesses with Vago and keeps the selected plugins in sync, with the real
programs, real processes and the real file system. The native observations below refer to the released
0.1.8 binaries. The follow-up checks of the fixes have a separate scope at the end.

Windows 11 Home 26H2, build 26300.9974, AMD64; PowerShell 7.7.0; WebView2 158.0.4370.61 and 159.0.4402.55; Node 24.14.1;
npm 11.11.0. Mukade and Vago 0.1.8 are the portable zip of the release GitHub Actions built, its SHA-256 checked against
the asset's digest; the tree of its commit `1faeb91` is that of `develop` at `0df4b70`. Nothing was compiled on the
machine. Codex 0.178.0, Claude Code 2.1.351, OpenCode 2.5.1 (2.6.0 in the portable copy) and Pi 1.10.0 were installed with npm into a prefix of the
test; the portable copies were made by Vago. Requests went to the mock of `tests/live/mock-model.mjs`: no credentials.

The run had neither a virtual machine nor an account of its own. The home, configuration, data and npm folders of every
process pointed to a test folder with spaces, parentheses and non-ASCII letters; `HKCU` and the Credential Manager stayed
those of the account. The person's own sessions were left running and untouched.

| Check | Result |
|---|---|
| Codex and Claude Code from npm: the `.cmd` and `.ps1` launchers and the executable start, `vago list` and `vago describe` recognize them | pass |
| The same two added to Mukade with the launcher it proposes, then a plugin selected | **fail**: the inventory refuses the launcher |
| Their native executables: install 1.0.0, update to 2.0.0, a second sync that changes no file; the harness lists the plugin and its skill reaches the model | pass |
| npm and native copies together, native first on `PATH` | pass |
| npm and native copies together, npm first on `PATH` | **fail**: only the npm launcher is proposed |
| A portable launcher on `PATH` | **fail**: listed with the wrong version and the wrong profile |
| A session of the copy being cleaned, reset or uninstalled (`--dry-run`), Pi and OpenCode | pass: refused 18 times of 18, ready again when it ends |
| A session of an unrelated copy or of another profile, Pi and OpenCode | **fail**: refused 38 times of 38 |

## npm launchers

`mukade plugins discover` and the dialog that adds a harness propose `codex.cmd` and `claude.cmd`. Saving the harness and
selecting the plugin succeed. The first inventory then answers `complete: false` with "Choose a native executable (for npm
harnesses use a verified Node launcher)", and the plan is empty. Nothing is written to the profile.

`native::command` refuses `.cmd`, `.bat` and `.ps1` (`crates/plugin-registry/src/native.rs:48`), but `discover` proposes
the executable Vago found (`src/plugins.rs:92`) and `validate_target` accepts it
(`crates/plugin-registry/src/service.rs:740`). Once the plugin is selected, the window says only that the harness cannot be
read. Choosing by hand the `codex.exe` inside the npm package works. Pi is not affected: its plugins are written to its
settings, without starting it.

With npm first on `PATH`, `discover` keeps one row for each harness and configuration folder, that of the active copy
(`src/plugins.rs:106`), so the native copy that would work is not offered.

## Portable launcher on `PATH`

`vago list` shows it, beside the portable copy, as a system copy of version 0.1.8, which is Vago's version, with the profile
of the environment as its home. Mukade proposes that pair. The launcher always uses the profile in its own folder.

## Running sessions

The mock held real sessions open, started through npm, the executable and the portable launcher, also from another folder,
while `vago clean`, `reset` and `uninstall` ran with `--dry-run --json` on the npm copy and on the portable one.

On Windows the guard recognizes a harness by the name of its program or package, and `same_profile` is always true
(`crates/vago/src/manage/guard.rs:235` and `:464`). One session anywhere on the computer therefore stops every copy of that
harness, and `vago install` into an empty profile too ("Close codex.exe (PID …) before continuing").
[Managing harnesses](../usage/managing-harnesses.md) asks only to close the sessions that use that profile.

## Final native observations on 0.1.8

The final report supersedes the earlier preparation note and partial run. It covers the same
source tree as 0df4b70. No native run in this report used a085626 or a later build.

| Cases | What was observed |
|---|---|
| 1.4, 1.7–1.9 | The proposed npm launchers failed at inventory. A portable launcher on PATH could install into its own, unselected home while Mukade reported zero changes. Explicitly choosing the correct portable profile worked. |
| 2.1–2.3, 2.5–2.9 | Same-profile sessions blocked all 18 plans. Other profiles blocked 38 unrelated plans. Paths with spaces or Unicode, a working directory inside the profile and a portable Node runtime could be missed. A similar prefix or unrelated Node script could trigger a refusal. |
| 2.10–2.14 | A locked file prevented maintenance. Pi and OpenCode were ready again after the process ended. An ordinary Claude session was described as a background service. Existing Codex and Claude sessions prevented isolated controls. |
| 3.A–3.C, 3.E, 3.F | The visible cases and hidden sync without review behaved as expected. Disabling sync or quitting stopped changes. No duplicate sync was observed for a single instance. |
| 3.D, 3.Dc, 3.5 | After a real 3,600-second interval both Pi and Claude Code advanced to 2.0.0 behind an open review. Applying the stale review was refused. |
| 3.E2, 3.6, 3.7 | After external disable the window was seen open without a tray icon. The exact transition was not observed. Relaunching created a second instance. Deselected copies remained installed without a visible indication. |
| 3.1–3.4, 3.4b | Other profiles and personal settings stayed unchanged. A change needing approval was held at startup. The corresponding tray timer case was not run. |
| 4.1–4.5, 4.10–4.13 | The launchers started after a move. The warning disappeared and four missing entries remained. Reusing the old directory for unrelated files blocked maintenance. Those files stayed intact. |
| 4.6, 4.7 | Codex could not resume two sessions. Claude Code resumed four. OpenCode and Pi reopened sessions for external projects only. |
| 4.8, 4.9 | After editing the profile paths, Codex and Claude Code were blocked. Adoption worked on only one profile. Pi and OpenCode kept two entries. Pi sent the old version to the model. |

Vendor installers and cross-volume moves (4.14) were outside this run.

## Regression coverage after a085626

On Linux the CLI tests exercised the old root-based receipt format for Pi and OpenCode,
including a stationary profile, an explicit move and a scan after repair. Each case applied
one update, left one entry at 2.0.0 on disk and produced an empty next plan. Simulated
Codex and Claude Code inventories verified adoption of both copies into one row and two
updates without ownership conflicts. These fixtures did not run the vendors' models.

The Linux binaries from Verify for 0df4b70 and bc200d1 also completed the forward
upgrade for both configuration adapters, with the original folder and after a move.
The artifact digests and CLI identities were checked first. In a separate mixed-version
trial, switching back to the old binary on an already upgraded registry caused an
extra operation after a move. Keep comparison data separate.

The Vago tests exercised a launcher that had already changed the recorded location,
the Repair warning and recovery, removal of the obsolete registry entry, and the
OpenCode session_v2 and project paths in a temporary SQLite database. The desktop
tests cover the data-folder key, the review exclusion and the paused icon decision.

The Windows release check runs the staged executables with isolated fixture packages
and temporary profiles. Its log records the commit identity, npm entry points, the
two configuration adapters and dry-run refusals tied to the helper process IDs.
These checks do not certify a full upgrade from the published archive, vendor sessions,
WebView2, notifications or the real one-hour tray interval. The native run on 0.1.9,
3.4b included, and what is left to test are in the [harness regression plan](harness-regression-plan.md).
