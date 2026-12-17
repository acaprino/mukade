# Harness regression plan

What to test on Codex, Claude Code, Pi and OpenCode so that a change in Mukade, or a new version of a harness, does not
bring back a solved problem. It covers Vago and plugin sync on native Windows.

The results are those of 17 December 2026, on the official 0.1.9 and on the pre-release `dev-d3a79bc`, with Codex
0.178.0, Claude Code 2.1.351, Pi 1.10.0 and OpenCode 2.5.1 and 2.6.0. The
[record of 0.1.8](2026-12-17-vago-plugins-windows.md) has the earlier ones. Both zips were checked against the asset's
digest and their identity: 0.1.9 is commit `8a7bbd5a10eb`, SHA-256 `dd982ae3…2514631`; the pre-release is commit
`d3a79bccc86f`, SHA-256 `17a696a3…7be2ad4`.

## When to run what

| When | What |
|---|---|
| Every push to `develop` | Verify. Nothing by hand |
| Before the pull request of a version | On its pre-release, the [minimum round](#minimum-round) of the four harnesses, then every case of the area that changed |
| A harness publishes a new version | Its [upgrade checks](#when-a-harness-publishes-a-new-version), then its minimum round |
| `rusqlite` changes | 4.6 and 4.7 on Codex and OpenCode |
| The tray, the timer or Tauri change | The [tray and window cases](#tray-window-and-concurrency), with the real interval of 3600 seconds |

## When a case passes

- The skill of the plugin reaches the [mock model](../live-tests.md) in a real session. An exit code of 0 is not enough.
- One version is left. The model, the disk and Mukade's list agree on it.
- A second sync right after has no operations.
- Sentinel files in the profiles that were not selected are unchanged, byte by byte.
- The programs come from an official build whose identity and SHA-256 were checked. Homes, data and npm folders are test
  folders with spaces, parentheses and non-ASCII letters in the path. Personal profiles and sessions are left alone.

## Results by harness

| Mark | Meaning |
|---|---|
| Passed | Passed on 0.1.9 |
| Fixed | Failed on 0.1.9, passed on `dev-d3a79bc` |
| To confirm | Failed on 0.1.9 and corrected on `develop`. Not yet tried on an official build |
| **Open** | Fails on `dev-d3a79bc` |
| New | Never run |
| n/a | Does not apply |

The round on `dev-d3a79bc` was stopped after its first block. Most cases marked Passed have no result on that build.

| ID | Case | Codex | Claude Code | Pi | OpenCode |
|---|---|---|---|---|---|
| 1.1 | The npm launcher starts. Vago names its version and profile | Passed | Passed | Passed | Passed |
| 1.3 | Vago installs the npm copy in an empty folder and Mukade uses it. Uninstall keeps the profile | Passed | Passed | Passed | Passed |
| 1.4 | A plugin goes to 1.0.0 and then to 2.0.0 through the npm launcher | Passed | Passed | Passed | Passed |
| 1.4b | A program that cannot be run is refused when the harness is saved | Fixed | Fixed, except [an empty file](#open-points) | New | New |
| 1.5 to 1.7 | Native program alone, and beside npm in both orders of `PATH` | Passed | Passed | New | New |
| 1.8 to 1.10 | A portable launcher on `PATH` is listed as portable and the plugin goes to its own profile | Passed | Passed | Passed | Passed |
| 1.11 | The profiles that were not selected do not change | Passed | Passed | Passed | Passed |
| 1.I | Two profiles have the plugin and one is left out of the update: its model still receives the old version | Passed for a deselected profile | **Open**, seen in 4.Q | New | New |
| 1.V | A saved profile whose folder or program is gone can be renamed and turned off | Fixed | To confirm | Fixed | New |
| 1.X | A plugin is removed from the list and added again: the copy left is adopted, never doubled | Passed | Fixed | Fixed | Fixed |
| 1.Y | A copy turned off in the harness stays off when the plugin is updated | Fixed | Fixed | n/a | n/a |
| 2.1, 2.2 | A session blocks the maintenance of its own copy and profile, and of no other | Passed | Passed | Passed | Passed |
| 2.11, 2.12 | Maintenance is ready again when the session ends | Passed | Passed | Passed | Passed |
| 2.C | Clean after Repair leaves one version, and it works | Passed | Passed | Fixed | Passed |
| 2.R | Reset and Clean carried out after their preview | Passed | Passed | Passed | Passed |
| 2.U | Update, Repair and Uninstall of an npm program in use with another profile are refused before any file changes | To confirm | To confirm | To confirm | To confirm |
| 4.2 | First start after the folder was moved | Passed | Passed | Passed | Passed |
| 4.2b | Three starts together after the folder was moved | To confirm | To confirm | To confirm | To confirm |
| 4.3, 4.4 | Scan folder and Repair of a moved copy leave one entry in the list | Passed | Passed | Passed | Passed |
| 4.6, 4.7 | Sessions reopen with their history after a move | Passed | Passed | Passed for projects outside the copy. Those inside are not rewritten, by choice | Passed |
| 4.8, 4.9 | The plugin is updated after a move and one version is left | Passed | Passed | Passed | Passed |
| 4.11 to 4.13 | The old folder exists again, with other files or with a new copy | Passed | Passed | Passed | Passed |
| 4.A | A second Mukade data folder adopts the copies and updates them | Passed | To confirm | To confirm | To confirm |
| 4.P | The profile folder was moved by hand | Passed | Fixed | Fixed | Fixed |
| 4.Q | The profile folder was copied: updating the copy leaves the original alone | Passed | **Open** | Fixed | Fixed |
| 5.4 | Mukade is killed during an update: after recovery one whole version is left | Passed | Passed | Passed | Passed |
| 5.5 | As 5.4, on an adopted copy that holds a file of the person | n/a | New | n/a | n/a |

Rules the four harnesses share:

| ID | Case | Result |
|---|---|---|
| 1.U | Add harness does not offer a saved profile again and shows plain paths | Fixed |
| 2.3 to 2.8 | A program that uses the profile blocks maintenance: spaces, Unicode, parentheses and `\\?\` in the path, or its working directory inside the profile. A similar prefix does not | Fixed |
| 2.9 | A script or a program that only has the name of a harness does not block | Passed, with [one refusal to explain](#open-points) |
| 2.10 | A file held open stops the operation | Passed |
| 4.R | 0.1.8 is opened on data already used by 0.1.9 | It changes nothing by itself. Sync pressed there adds a second copy on Pi and OpenCode. Going back needs a backup of the data folder |

## Corrections after 0.1.9

| ID | Severity | Cause | Commit | On `dev-d3a79bc` |
|---|---|---|---|---|
| 1.X, 4.P, 4.Q | P1 | A copy installed for an earlier row or folder was not recognized: a second one was added, or the update was held | `c740853` | Passed, except 4.Q on Claude Code |
| 2.U | P1 | The check on running programs compared the profile and not the npm program being replaced | `07a26a6` | Not run |
| 4.A | P2 | An adopted Claude Code copy had no rollback copy, so it was not updated. On Pi and OpenCode a second copy was proposed without a warning | `c740853` | Not run |
| 4.2b | P2 | The first start after a move held a lock that the other starts did not wait for | `c740853` | Not run |
| 1.Y | P2 | These harnesses switch a plugin on when they update it | `d3a79bc` | Passed |
| 2.C | P2 | The preview opened every file for reading | `07a26a6` | Passed |
| 2.3, 2.4 | P2 | A path written with `\\?\` was not recognized among the arguments of a program | `07a26a6` | Passed |
| 1.V | P2 | Saving checked the program and the folder even to rename a profile or turn it off | `8faf72a` | Passed on Codex and Pi |
| 1.4b | P3 | Saving did not check that the program exists | `8faf72a` | Passed |
| 1.U | P3 | Saved and found paths were compared as text, one of them with `\\?\` | `1d30fad` | Passed |

## Tray, window and concurrency

| ID | Case | Result on 0.1.9 |
|---|---|---|
| 3.A to 3.C | The timer with the window visible, minimized or in the tray: one sync, on the selected plugin and profile only | Passed |
| 3.D, 3.Dc, 3.4b | The timer with an open review or with a change that needs approval: nothing is applied | Passed on Pi and Claude Code |
| 3.E, 3.F | Sync turned off, or Quit: nothing changes afterwards | Passed |
| 3.5, 3.7 | The window opened again shows the real state, and a deselected copy as still installed | Passed |
| 3.6 | A second start with the same data folder leaves one window | Passed |
| 3.W | A review that is out of date is not applied, five ways | Passed |
| 5.1 to 5.3 | Requests at the same instant, two data folders on one profile, a change during a review | Passed |

They ran with the real interval. The code of the tray has not changed since 0.1.9. On `dev-d3a79bc` the hour was not
completed.

## Minimum round

About 12 minutes for each harness when its programs are already installed, from the times of 17 December.

1. 1.4 and 1.11: the plugin arrives, and only where it was asked.
2. 1.I: the profile left out stays at its version.
3. 1.X and 1.Y: no second copy, and a copy turned off stays off.
4. 2.1, 2.2, 2.11, 2.12 and 2.U: running sessions.
5. 4.2, 4.2b and 4.6 to 4.9: the moved copy, its sessions and its plugin.

## What Mukade relies on, by harness

Each row is a behavior of the harness that Mukade does not control. After an upgrade the case in the second column
says whether it still holds.

With two versions of a plugin configured, Claude Code, Pi and OpenCode gave the model the older one. This is why one
version must be left (1.X and 4.9).

### Codex

| Mukade relies on | Check |
|---|---|
| `@openai/codex` starts with Node and accepts `--no-daemon`, which the portable launcher adds | 1.1, 4.2 |
| `CODEX_HOME` moves the whole profile | 1.11 |
| `codex plugin list --json --disable remote_plugin` answers with `installed`. When the switch is refused, the plain list is read | 1.4 |
| `codex plugin add` and `remove`, and `codex plugin marketplace add`, `remove` and `list --json` with `name` and `root` | 1.4, 4.P |
| A marketplace that cannot be loaded is refused with "failed to load marketplace" or "failed to load configured marketplace". Only then `config.toml` is read instead | U.C |
| A plugin is loaded from `plugins/cache` of its own profile | 1.I, 4.Q |
| `enabled` in `config.toml` says whether a plugin is on | 1.Y |
| Sessions are in `state_<number>.sqlite`, table `threads`, columns `rollout_path` and `cwd` | 4.6 |

### Claude Code

| Mukade relies on | Check |
|---|---|
| `@anthropic-ai/claude-code` names a native program in `bin` | 1.1, 4.2 |
| `CLAUDE_CONFIG_DIR` moves the whole profile | 1.11 |
| `claude plugin list --json` says whether a plugin is on. `plugins/installed_plugins.json` has its version, folder and scope `user` | 1.4, 1.Y |
| `claude plugin install`, `uninstall` and `enable` with `--scope user`, and `claude plugin marketplace add`, `remove`, `update` and `list --json` with `path` or `installLocation` | 1.4, 4.P |
| Where a plugin of a local marketplace is loaded from. On 2.1.351 the model received the version of the marketplace folder, not the one in the cache of the profile (seen once, in 4.Q) | 1.I, 4.Q |
| `DISABLE_AUTOUPDATER` and `DISABLE_UPDATES` stop the updates of a portable copy | U.6 |
| A session in `projects` reopens after a move without being rewritten | 4.7 |
| An ordinary session is told apart from a background one | 2.1: the message names the program to close |

### Pi

| Mukade relies on | Check |
|---|---|
| `@earendil-works/pi-coding-agent`, installed with `--ignore-scripts`, starts with Node | 1.1, 4.2 |
| `PI_CODING_AGENT_DIR` moves the whole profile | 1.11 |
| `packages` in `settings.json` holds a path, or an object with `source` and its filters. Mukade edits the file and runs no command of Pi | 1.4, with filters on the entry |
| `PI_OFFLINE` and `PI_SKIP_VERSION_CHECK` stop the version check | U.6 |
| A session keeps the folder of its project | 4.7 |
| A copy has about 16,300 files. The preview of Clean took 6.8 s in the window, which gives up after 60 s | 2.C |

### OpenCode

| Mukade relies on | Check |
|---|---|
| `@opencode/cli` names a native program in `bin` | 1.1, 4.2 |
| The four `XDG_*` folders move data, configuration, state and cache | 1.11 |
| `plugins` in `opencode.json` holds an address `file:///…/`. A profile with `opencode.jsonc` is refused with a message | 1.4 |
| `opencode.db` has `session.directory`, `session_v2.directory` and `project.worktree`, written with `/` | 4.6, 4.7 |
| `OPENCODE_DISABLE_AUTOUPDATE` stops the updates of a portable copy | U.6 |
| The background service can outlive the command | U.O |

## When a harness publishes a new version

1. Install it in a test folder, beside the version in use.
2. Run the [lifecycle](../live-tests.md#cross-application-lifecycle) with `--latest --harness <name>` and the
   [hops and chat](../live-tests.md#after-a-harness-update) with `--latest`.
3. Go through the table of that harness above.
4. Run the cases below, then the minimum round.
5. When everything passes, raise the pin in `tests/live/harnesses.json` and record the version in
   [Harness compatibility](harness-support.md). When something fails, keep the old pin and add the case to the open points
   with both versions.

None of these cases has been run yet.

| ID | Harness | Case | Expected |
|---|---|---|---|
| U.1 | All | Update the harness from the Harnesses page with plugin 1.0.0 installed | Same copy, same version, still on or still off. The next sync has no operations and the model receives 1.0.0 |
| U.2 | All | Publish plugin 2.0.0 right after the update | The model receives 2.0.0 only |
| U.3 | All | Reopen the sessions created before the update, then move the portable folder and reopen them again | The answer has the earlier messages |
| U.4 | All | Roll back the portable copy | The previous version starts. The profile stays as the new version left it, so U.1 and U.3 are repeated |
| U.5 | All | Update the harness outside Mukade | The next check shows the new version and the plugin stays |
| U.6 | All | Leave a portable copy open with the network available | Its version does not change |
| U.7 | All | Update a copy while one of its sessions is open | Refused, and nothing changes |
| U.C | Codex | Delete the folder of one marketplace and open Plugins | The page names that marketplace and lists the other plugins |
| U.O | OpenCode | Uninstall a copy while its background service runs | The service is named or stopped, and no file is left half removed |

## What CI covers

Verify runs these tests on Linux with fixtures in place of the vendors' programs. They protect Mukade's side, not the
behavior of a new harness version. Most of them use one harness only.

| Case | Harness in the test | Test |
|---|---|---|
| 1.3, 2.R | Codex | `system_npm_install_update_repair_reset_and_uninstall`, `reset_requires_the_exact_review_and_preserves_programs` |
| 1.4b | Codex, Claude Code | `unsupported_shims_are_refused_before_saving_any_profile` |
| 1.4b, 1.V | All four | `a_chosen_program_must_exist_and_its_profile_is_turned_off_after_it_is_uninstalled` |
| 1.6, 1.7 | Claude Code | `finds_multiple_path_copies_shadowing_bundled_and_portables` |
| 1.8 to 1.10 | Codex | `portable_on_path_is_never_a_system_copy_and_recovery_initializes_it` |
| 1.11 | Pi | `changed_files_are_detected_and_repaired_without_touching_other_profiles` |
| 1.U | None | `a saved Windows profile is the one found again, and is shown without its prefix` |
| 1.V | Pi | `a_profile_whose_folder_is_away_is_turned_off_without_losing_its_plugins` |
| 1.X, 4.P | Pi | `a_copy_left_by_an_earlier_row_or_folder_is_adopted_and_never_doubled` |
| 1.Y, 4.A, 4.P | Claude Code | `an_adopted_claude_copy_stays_off_is_updated_comes_back_on_failure_and_follows_a_moved_profile` |
| 2.1 to 2.4 | All four | `same_harness_different_windows_profile` |
| 2.3 | None | `windows_argv_preserves_quoted_paths`, compiled for Windows only: Verify does not run it |
| 2.5 | None | `unrelated_program_working_under_the_profile_blocks_maintenance` |
| 2.9 | Pi | `node_does_not_own_pi_just_because_of_a_filename_or_an_argument` |
| 2.U | Codex | `a_system_program_in_use_with_another_profile_is_not_replaced` |
| 3.E | Pi | `a_tray_request_needs_both_settings_at_the_time_of_the_write` |
| 4.2, 4.2b, 4.3 | Codex | `moved_portable_runs_before_rescan_and_refuses_deleting_unrelated_files`, `launches_started_together_after_a_move_all_run`, `old_launcher_move_keeps_repair_visible_and_retires_the_missing_location` |
| 4.6, 4.7 | Codex | `portable_move_rebases_internal_paths_and_preserves_outside_projects` |
| 4.6, 4.7 | OpenCode | `opencode_v2_moves_only_internal_projects_and_keeps_forward_slashes` |
| 4.8, 4.9 | Pi, OpenCode | `legacy_portables_keep_their_receipts_across_save_scan_and_upgrade` |
| 4.A | Codex, Claude Code | `an_unowned_native_copy_can_be_adopted_on_codex_then_claude_without_replacing_the_row` |
| 4.A | Pi | `a_second_adoption_preserves_the_original_profile_and_row` |
| U.4 | Codex | `portable_launcher_updates_rolls_back_and_rejects_a_broken_build` |

For a case or a harness that is not in this table, the check by hand is the only one known. 1.I is the first test to add.

## Open points

1. **Claude Code, isolation of profiles (P1).** In 4.Q on `dev-d3a79bc` a plugin updated on one profile also reached the
   other. The files of that profile and Mukade's list said 1.0.0, and its model received 2.0.0. The two profiles share
   one marketplace folder, `native-markets/claude-code/<row>`, and the only 2.0.0 available to the second profile was
   there. 0.1.9 uses the same folder, but the minimal case was not run on it. A folder for each profile is the fix to try,
   with 1.I as its test.
2. **The cases marked To confirm**, on the next official build.
3. **2.9, one refusal (P3).** With an unrelated `pi.exe` running, the preview of Reset answered "Cannot check running
   harnesses" in its one run on `dev-d3a79bc`: the list of processes of Windows could not be read. Nothing was changed. The
   case is to be repeated with no other test running.
4. **Pi, spelling of the data folder (P3).** The same data folder written with `/` in place of `\` registers the copy again:
   one more operation, and still one copy.
5. **Empty program file (P3).** An empty `.exe` is accepted when the harness is saved, by choice. The check that follows
   says that it cannot be run.

Not run: the vendors' native installers, which change the user's `PATH`; a test folder without spaces; the move between two
drives (4.14); a second hour in 3.Dc.

## Scripts

The scripts are in the test folder, outside the repository. A harness is named `codex`, `claude_code`, `pi` or `opencode`.
`PROGRAMMA` is the folder of the build under test. Windows open on a separate, invisible desktop (`nascosta.py`). The tray
cases need the desktop in use.

| Cases | Script |
|---|---|
| 1.1 to 1.11 | `s1.py npm`, `s1.py invalidi`, `s1.py nativo`, `s1.py portabili` |
| 1.3, 2.U | `s1_vuoto.py <harness>` |
| 1.I | `isolamento.py <harness>` |
| 1.V | `cartella_assente.py` |
| 1.X, 4.Q | `tolta_rimessa.py <harness>`, `tolta_rimessa.py copiato <harness>` |
| 1.Y | `spenta.py <harness>` |
| 2.1, 2.2, 2.11, 2.12 | `s2.py npm <harness>`, `s2.py portabile <harness>` |
| 2.3 to 2.10 | `s2.py limiti` |
| 2.C, 2.R | `s4_clean.py <version> <harness>`, `s2_reset.py <harness>` |
| 3.A to 3.F | `caso.py`, `tick.py` |
| 4.2 to 4.13 | `s4_giro.py a`, `b`, `c` and `d`; `s4_extra.py gemelli`, `riuso`, `secchi` and `doppia` |
| 4.A, 4.R | `s4_extra.py adozione`, `s4_extra.py ritorno` |
| 4.P | `profilo_spostato.py <harness>` |
| 5.1 to 5.5 | `concorrenza.py` |
