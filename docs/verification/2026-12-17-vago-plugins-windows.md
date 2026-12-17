# Vago and plugin sync on native Windows, 17 December 2026 (partial)

A functional check of how Mukade manages harnesses with Vago and keeps the selected plugins in sync, with the real
programs, real processes and the real file system. It only observes: no source file was changed. This record holds what
is finished; what is still running is listed at the end.

Windows 11 Home 26H2, build 26300.9974, AMD64; PowerShell 7.7.0; WebView2 158.0.4370.61 and 159.0.4402.55; Node 24.14.1;
npm 11.11.0. Mukade and Vago 0.1.8 are the portable zip of the release GitHub Actions built, its SHA-256 checked against
the asset's digest; the tree of its commit `1faeb91` is that of `develop` at `0df4b70`. Nothing was compiled on the
machine. Codex 0.178.0, Claude Code 2.1.351, OpenCode 2.5.1 and Pi 1.10.0 were installed with npm into a prefix of the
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

## Still running

- Automatic sync from the tray while a manual review is open, with the app's own 3600-second timer.
- Portable copies moved to another folder.
- Sessions of Codex and Claude Code, paths that only the command line shows, and files held open.
- Where a plugin lands when the harness is a portable launcher found on `PATH`, and Vago's own npm install.

Not possible on this machine: the vendors' installers, which write outside the test folder, and a computer with no Codex or
Claude Code process at all.
