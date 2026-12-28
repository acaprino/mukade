# Harness regression plan

The regression playbook of Mukade: what to test on each harness so that a change in Mukade, or a new version of a harness,
does not bring back a solved problem, and what to do when a case fails. It covers finding and maintaining the harnesses,
plugins and the projects they are built from, sessions, `ask` and chat.

It has 271 cases including 131 basic ones for seven harnesses, 48 on copies, profiles, moves and running sessions, 19 on the tray, the
window and concurrency, 64 on what each harness has of its own, and 9 for the upgrade of a harness.

The [chat round of 20 December](#chat-on-windows-20-december-2026) covers the seven launch adapters on 0.1.17.
It records membership before the first prompt separately from the result of a prompted turn.

The cases on maintenance and plugins ran on 17 December 2026 on native Windows, with the official 0.1.9 and the pre-release
`dev-d3a79bc`, on Codex 0.178.0, Claude Code 2.1.351, Pi 1.10.0 and OpenCode 2.5.1 and 2.6.0. The others come from earlier
records, named beside each case. Both zips were checked against the asset's digest and their identity: 0.1.9 is commit
`8a7bbd5a10eb`, SHA-256 `dd982ae3…2514631`; the pre-release is commit `d3a79bccc86f`, SHA-256 `17a696a3…7be2ad4`.

Other commits came after both builds. Of these `66c0300` brought projects, builds, cleanup and the shared rules of the built
plugins, `e508ea3` the local monitor and the start at sign-in, and `2dc4049` a plugin folder for each Claude Code profile.
All three changed the code of plugin sync, and the second the tray. They are in 0.1.10, commit `3478d29`. The new
functions have never run on a real harness, and the marks of group E and of the tray say nothing about 0.1.10: no case of this
plan has run on it, nor on the pre-release `dev-3ddc4a7`.

## When to run what

Only Verify runs by itself. Every other round is run when the owner decides, and no release waits for one. The table says what
to run once it is decided.

| When | What |
|---|---|
| Every push to `develop` | Verify. Nothing by hand |
| A case fails | The steps of [When a case fails](#when-a-case-fails) |
| Before the pull request of a version | On its pre-release, the [tests to always run](#tests-to-always-run) on Codex, Claude Code, Pi and OpenCode, then every case of the area that changed |
| A harness publishes a new version | Its [upgrade checks](#when-a-harness-publishes-a-new-version), which include the [tests to always run](#tests-to-always-run) and its [own cases](#cases-of-one-harness), then its [basic cases](#basic-cases) |
| Chat launch, hooks, tools, delivery, status or listening change | [I.1 to I.5 and I.7 to I.8](#i-chat) on all seven harnesses, including a launch from the Chat window |
| `rusqlite` changes | F.1, F.2, 4.6 and 4.7 on Codex and OpenCode, F.1 and F.2 on Hermes and Antigravity |
| Projects, builds or cleanup change | Group L, then E.15 and E.19 |
| The tray, the timer, the local monitor or Tauri change | The [tray and window cases](#tray-window-and-concurrency) with the real interval of 3600 seconds, then E.27 and E.28 |

## Tests to always run

The owner decides when, and on which harnesses. "Always" means that both rounds below are then run whole: they are the fixed
part of every round. A test that was not run is written as not run: it is not a pass.

On Windows one command runs the part of the [test kit](../../tests/live/windows-lab/README.md), one case at a time, after the
test folder has been prepared. It has not been run yet. The scripts it calls ran on 17 December, except `condivisa.py`.

```bash
cd "/d/Mukade Test/strumenti-2"
export PROGRAMMA="D:/Mukade Test/<folder of the build>/Mukade"
bash giro_dev.sh sempre                        # the four harnesses, or one: sempre claude_code
python -I tabella.py "<folder of the build>"   # the count of each case, and every FAIL
```

The kit writes 1.1 to 1.4 for the cases of groups A, B and E, 2.R for those of group C and 4.2 for 4.2b. B.1, the sessions,
`ask` and chat are outside that command: the first table says how to run them.

### First round

The basic cases to run first on any harness. When one fails, the ones after it say little.

| Step | Cases | What must be true | Command |
|---|---|---|---|
| 1 | A.1, A.4, B.1, B.2 | It starts, it answers, Mukade finds it | `s1.py npm`. B.1 by hand: `mukade harnesses` |
| 2 | E.1, E.2, E.7 to E.10 | One plugin is installed, used and updated | `s1.py npm`, `s1_vuoto.py <harness>` |
| 3 | F.1, F.2, G.1 to G.4 | Sessions are read, written and resumed | `node tests/live/run.mjs --mukade <mukade.exe>` from the repository. By hand: title, folder and date in `mukade list <harness>`, and G.4 on Pi, OpenCode and Hermes, which the runner opens without a model |
| 4 | C.1, C.7, D.2 | Maintenance touches only what it says | `s2_reset.py <harness>`, `tolta_rimessa.py copiato <harness>` |
| 5 | H.1, H.2, I.1 to I.5, I.7 and I.8 | `ask` works, a mention gets one reply, states reflect the launch and Ctrl+C leaves no process | Run [the chat and status rounds](#i-chat) on all seven harnesses. For H, use `mukade ask <harness>`, then the same with `--session <id>` where supported |

What is by hand uses the mock model and a test profile too. For a new version of a harness `run.mjs` takes `--latest`.

The kit does not know Hermes, DeepSeek and Antigravity. There [`lifecycle.py`](../live-tests.md#cross-application-lifecycle)
runs A.1, B.1, E.2, E.9 and E.10, on the disk and with no model, and the rest of steps 1, 2 and 4 is by hand. `run.mjs` leaves
out Antigravity. Run its step 3 by hand. Step 5 uses the chat adapter test and a separate check with the real CLI.

### Minimum round

About 12 minutes for each harness when its programs are already installed, from the times of 17 December.

| Step | Cases | What must be true | Command |
|---|---|---|---|
| 1 | E.2, E.7 to E.10, 1.11 | The plugin arrives, and only where it was asked | `s1.py npm` |
| 2 | 1.I, and 1.J on Claude Code | The profile left out stays at its version | `isolamento.py <harness>`, `condivisa.py` |
| 3 | 1.X, 1.Y | No second copy, and a copy turned off stays off | `tolta_rimessa.py <harness>`, `spenta.py <harness>` (Codex and Claude Code) |
| 4 | 2.1, 2.2, 2.11, 2.12, 2.U | Running sessions block the maintenance of what they use, and of nothing else | `s2.py npm <harness>`, `s2.py portabile <harness>`, `s1_vuoto.py <harness>` |
| 5 | 4.2, 4.2b, 4.6 to 4.9 | The moved copy starts, with its sessions and its plugin | `s4_giro.py d`, then `s4_extra.py gemelli`. Always the four copies together |

## When a case passes

- The skill of the plugin reaches the [mock model](../live-tests.md) in a real session. An exit code of 0 is not enough.
- One version is left. The model, the disk and Mukade's list agree on it.
- A second sync right after has no operations.
- Sentinel files in the profiles that were not selected are unchanged, byte by byte.
- The programs come from an official build whose identity and SHA-256 were checked. Homes, data and npm folders are test
  folders with spaces, parentheses and non-ASCII letters in the path. Personal profiles and sessions are left alone.

## When a case fails

1. Repeat the case alone on the same build, with a new data folder and no other test running. Keep the commands, the files
   on disk, Mukade's list and what the model received.
2. Reduce it to the smallest case that still fails, and run that one on the last release too: it says whether the defect is
   new. A case that is not in this plan gets an ID and a row.
3. Find the cause, then look for the same cause on the other harnesses and in the code beside it.
4. Correct it on `develop`, with an automatic test that fails without the correction. Verify proves it: nothing is compiled
   on the owner's computer.
5. When every correction is in and Verify is green, start one pre-release: `gh workflow run release.yml --ref develop`.
6. Download `dev-<commit>`. Check its SHA-256 against the asset's digest, and its commit with `mukade.exe --identity`.
7. On that build run the failed cases, those of the same group and the [minimum round](#minimum-round).
8. Update this plan: the mark of each case, the build, the date, the cause and the commit. A case that was not run stays
   "to confirm", and one that still fails goes to the [open points](#open-points).

## Results and marks

| Mark | Meaning |
|---|---|
| W | Passed on Windows with the real program |
| L | Passed on Linux with the real program. No run on Windows is recorded |
| R | Passed with the real program. The record does not name the system |
| W\*, L\*, R\* | The same, for a part of the case only. See [Cases proved in part](#cases-proved-in-part) |
| CI | Only automatic tests cover it, in whole or in part, with a stand-in program or a recorded session. [What each one checks](#what-ci-covers) |
| new | Never tried |
| fixed | Failed on 0.1.9 and passed on Windows with `dev-d3a79bc` |
| to confirm | Failed on 0.1.9 or on `dev-d3a79bc`, and corrected in 0.1.10. Not yet tried on it |
| **open** | Fails today |
| n/a | The harness has no such thing, or Mukade refuses it and says why |

The round on `dev-d3a79bc` was stopped after its first block. Most cases marked W on 17 December have no result on that
build.

The following counts predate the two agent status cases. See [the chat round](#i-chat) for I.7 and I.8.

| Harness | Proved with the program | Proved in part | To confirm | Only an automatic test | Never tried | The ones never tried |
|---|---|---|---|---|---|---|
| Codex | 49 of 124: 37 on Windows, 10 on Linux, 2 with no system named | 10 | 0 | 32 | 33 | A.7, B.6, B.10 to B.12, C.6, C.14, D.3 to D.6, E.3, E.4, E.11, E.12, E.14 to E.16, E.18, E.20 to E.25, E.27, F.12, I.6, K.1, K.2, L.1, L.3, L.9 |
| Claude Code | 50 of 128: 39 on Windows, 10 on Linux, 1 with no system named | 11 | 1 | 21 | 45 | A.3, A.7, B.4, B.11, B.12, C.4 to C.6, C.9 to C.14, D.3 to D.7, E.3, E.4, E.11, E.12, E.14 to E.16, E.18, E.20 to E.25, E.27, G.7, H.9, H.10, I.6, L.1 to L.5, L.9, L.10 |
| Pi | 51 of 117: 39 on Windows, 10 on Linux, 2 with no system named | 8 | 0 | 20 | 38 | A.7, A.9, B.4 to B.8, B.10 to B.12, C.4 to C.6, C.9 to C.15, D.4, D.5, E.12, E.16, E.18, E.20 to E.22, E.28, F.11, G.8, H.10, I.6, J.1, K.1, L.2, L.3, L.5 |
| OpenCode | 41 of 121: 29 on Windows, 9 on Linux, 3 with no system named | 12 | 0 | 18 | 50 | A.7, A.9, B.4 to B.8, B.10 to B.12, C.4 to C.6, C.11, C.13 to C.15, D.4 to D.7, E.3, E.5, E.6, E.15, E.16, E.18 to E.25, E.27, E.28, F.4, F.10 to F.12, H.9, H.10, I.6, J.1, K.1, K.2, L.2, L.4, L.5, L.7 |
| Hermes | 21 of 111: 13 on Windows, 8 on Linux | 9 | 0 | 17 | 64 | A.7, A.9, B.4 to B.6, B.8, B.11, B.12, C.1, C.4 to C.6, C.9, C.12, C.14, C.15, D.2 to D.7, E.1, E.3 to E.8, E.10 to E.28, F.10 to F.12, G.4, G.8, G.11, G.12, H.10, J.1, K.1, K.2, L.1 to L.3, L.5, L.7 |
| DeepSeek | 18 of 112: 11 on Windows, 7 on Linux | 9 | 0 | 14 | 71 | A.7, A.9, B.4 to B.12, C.1 to C.7, C.9 to C.12, C.14, C.15, D.2 to D.7, E.1 to E.12, E.14 to E.18, E.20 to E.28, F.12, G.8, G.11, G.12, H.9, H.10, J.1, K.1, K.2, K.4, L.1 to L.5 |
| Antigravity | 11 of 111: 11 on Windows | 8 | 0 | 24 | 68 | A.5, A.7 to A.9, B.4 to B.6, B.8, B.11, B.12, C.1, C.4 to C.9, C.12 to C.15, D.2 to D.7, E.1, E.3 to E.8, E.10 to E.28, F.4, F.5, F.12, G.11, G.12, H.2, H.9, H.10, I.2, I.5, J.1, K.1, K.2, K.4, L.2 |

## Basic cases

### A. Start and stop

| ID | Case | Codex | Claude Code | Pi | OpenCode | Hermes | DeepSeek | Antigravity | Proved by |
|---|---|---|---|---|---|---|---|---|---|
| A.1 | The launcher starts the program, and `--version` prints the installed version | W | W | W | W | W | W | W | 1.1, [lifecycle] |
| A.2 | The interactive screen opens on an empty test profile | W\* | W\* | W\* | W\* | W\* | n/a | W\* | [lifecycle], [windows checklist] |
| A.3 | It closes on its own command or on Ctrl+C, and none of its processes is left | W\* | new | W\* | W\* | W | W\* | W\* | [lifecycle], [cross-application] |
| A.4 | A prompt given on the command line prints the model's answer and exits with 0 | W | W | W | W | L\* | W | W | 1.4, [no tools], [dsh writer], [agy chat] |
| A.5 | It works when the paths of project and profile have spaces, parentheses and non-ASCII letters | W | W | W | W | W\* | W\* | new | 1.3, 1.4, [cross-application] |
| A.6 | A prompt with quotes, `&`, `$` and line breaks reaches the model unchanged | L | L | L | L | L | L | CI | [ask] |
| A.7 | Without a login it says what is missing and exits with an error | new | new | new | new | new | new | new |  |
| A.8 | With the model unreachable it ends with an error, or is stopped at the deadline | L | L | L | L | L | L | new | [ask] |
| A.9 | With its profile variable set, nothing is written in the default profile | W | W | new | new | new | new | new | 1.5 to 1.7 |

### B. Found by Mukade

| ID | Case | Codex | Claude Code | Pi | OpenCode | Hermes | DeepSeek | Antigravity | Proved by |
|---|---|---|---|---|---|---|---|---|---|
| B.1 | `mukade harnesses` names its program, version and store | W | W | W | W | W | W | W\* | [Windows, November], [lifecycle] |
| B.2 | Each copy is listed with its version, method and profile | W | W | W | W | W\* | W\* | W\* | 1.2, [lifecycle] |
| B.3 | When it is not installed, the list says so and an install is proposed | W | W | W | W | CI | CI | CI | 1.3 |
| B.4 | A program that does not start is listed with its error, and the others are still listed | CI | new | new | new | new | new | new |  |
| B.5 | Of two copies on `PATH`, the first is the one marked as active | W | W | new | new | new | new | new | 1.6, 1.7 |
| B.6 | The details of a copy show profile, login, size and the programs that use it | new | CI | new | new | new | new | new |  |
| B.7 | Check for updates names the latest published version | CI | CI | new | new | CI | new | CI |  |
| B.8 | Without a network the update check says so, and the list stays | CI | CI | new | new | new | new | new |  |
| B.9 | Scan folder lists a portable copy once, however many times it is run | W | W | W | W | n/a | new | n/a | 4.3, 4.4 |
| B.10 | Taking a portable copy off the list leaves its files where they are | new | CI | new | new | n/a | new | n/a |  |
| B.11 | Open terminal starts that copy with its own profile | new | new | new | new | new | new | new |  |
| B.12 | History has one line for each operation carried out | new | new | new | new | new | new | new |  |

### C. Install and maintain

| ID | Case | Codex | Claude Code | Pi | OpenCode | Hermes | DeepSeek | Antigravity | Proved by |
|---|---|---|---|---|---|---|---|---|---|
| C.1 | A preview changes no file | W | W | W | W | new | new | new | 2.R |
| C.2 | Installed with npm in an empty folder, it starts | W | W | W | W | n/a | new | n/a | 1.3 |
| C.3 | A portable copy installed in a new folder starts | W | W | W | W | n/a | new | n/a | 4.1, installed by 0.1.8, 4.12 |
| C.4 | Installed at an exact version, it has that version | CI | new | new | new | new | new | new |  |
| C.5 | Updated, it has the new version and keeps profile and plugins | CI | new | new | new | new | new | new |  |
| C.6 | Repair puts back a missing program file | new | new | new | new | new | new | new |  |
| C.7 | Clean removes only what it listed: sessions, login, settings and plugins stay | W | W | W | W | CI | new | new | 2.R, 2.C |
| C.8 | Reset empties the profile and leaves the program | W | W | W | W | n/a | n/a | new | 2.R |
| C.9 | Uninstall of a system copy leaves the profile | CI | new | new | CI | new | new | new |  |
| C.10 | Uninstall of a portable copy removes its folder and nothing else | CI | new | new | W | n/a | new | n/a | 4.12 |
| C.11 | Roll back starts the previous version | CI | new | new | new | n/a | new | n/a |  |
| C.12 | A plan that changed after its preview is refused | CI | new | new | CI | new | new | new |  |
| C.13 | An interrupted reset is recovered | CI | new | new | new | n/a | n/a | new |  |
| C.14 | An install that loses the network fails, says so, and leaves the copy in use as it was | new | new | new | new | new | new | new |  |
| C.15 | `--yes` alone does not approve a deletion or a downloaded installer | CI | CI | new | new | new | new | new |  |

### D. Profile and settings

| ID | Case | Codex | Claude Code | Pi | OpenCode | Hermes | DeepSeek | Antigravity | Proved by |
|---|---|---|---|---|---|---|---|---|---|
| D.1 | With no variable set, the default profile is found | CI | CI | CI | CI | W\* | W\* | CI | [Windows, November] |
| D.2 | Two profiles on one program keep their own settings and plugins | W | to confirm | W | W | new | new | new | 1.11, 4.Q |
| D.3 | Installing a plugin leaves the person's other settings as they were | new | new | W | CI | new | new | new | 3.3 |
| D.4 | A settings file that is not valid is named in the error and is not written | new | new | new | new | new | new | new |  |
| D.5 | A settings file that is read-only or held open stops the change, with nothing half written | new | new | new | new | new | new | new |  |
| D.6 | A profile turned off in Mukade is not touched by a sync | new | new | W | new | new | new | new | 3.2 |
| D.7 | A profile can be renamed without touching its plugins | W | new | W | new | new | new | new | 1.V |

### E. Plugins

| ID | Case | Codex | Claude Code | Pi | OpenCode | Hermes | DeepSeek | Antigravity | Proved by |
|---|---|---|---|---|---|---|---|---|---|
| E.1 | Add harness proposes the installed program and its profile | W | W | W | W | new | new | new | 1.3 |
| E.2 | A plugin is installed from a local folder | W | W | W | W | CI | new | CI | 1.4 |
| E.3 | A plugin is installed from GitHub, written `owner/repository` | new | new | CI | new | new | new | new |  |
| E.4 | A plugin is installed from a subfolder of a repository | new | new | CI | CI | new | new | new |  |
| E.5 | From a store with several plugins only the chosen one is installed | CI | CI | CI | new | new | new | new |  |
| E.6 | Check now shows the change and writes nothing in the profile | CI | W | W | new | new | new | new | 3.D, 3.Dc |
| E.7 | The installed plugin is listed with its version | W | W | W | W | new | new | new | 1.4 |
| E.8 | The skill of the plugin reaches the model in a new session | W | W | W | W | new | new | new | 1.4 |
| E.9 | A second sync has nothing to do | W | W | W | W | CI | new | CI | 1.4 |
| E.10 | After an update only the new version is left | W | W | W | W | new | new | new | 1.4, 4.9 |
| E.11 | A pinned version stays when the source moves on | new | new | CI | CI | new | new | new |  |
| E.12 | Pinned to an earlier version, it goes back and only that one is left | new | new | new | CI | new | new | new |  |
| E.13 | Turned off in the harness, its skill does not reach the model and Mukade says it is off | W | W | n/a | n/a | new | CI | new | 1.Y |
| E.14 | Turned on again, its skill reaches the model | new | new | n/a | n/a | new | new | new |  |
| E.15 | Deselected with cleanup off, the copy stays and is shown as still installed | new | new | W | new | new | new | new | 3.7 |
| E.16 | Removed from the harness, its files, settings entry and skill are gone, the other settings stay, and Mukade sees it | new | new | new | new | new | new | new |  |
| E.17 | Installed again on an emptied profile, there is one copy and it works | W | W | W | W | new | new | new | 2.R |
| E.18 | Two plugins installed in one sync both reach the model | new | new | new | new | new | new | new |  |
| E.19 | With cleanup off, a plugin the person installed by hand stays as it is | CI | CI | W | new | new | CI | new | 3.3 |
| E.20 | The tool of a plugin with an MCP server is offered to the model | new | new | new | new | new | new | new |  |
| E.21 | The hook of a plugin runs | new | new | new | new | new | new | new |  |
| E.22 | The command or agent of a plugin can be used | new | new | new | new | new | new | new |  |
| E.23 | A plugin with no build for this harness is said, and nothing is installed | new | new | CI | new | new | new | new |  |
| E.24 | When the source cannot be reached, the installed copy stays and the reason is shown | new | new | CI | new | new | new | new |  |
| E.25 | Files changed by hand in the installed copy are found and put back | new | new | CI | new | new | new | new |  |
| E.26 | When an update is cut halfway, the next sync leaves one version, whole | W | W | W | W | new | new | new | 5.4 |
| E.27 | With the local monitor on, a copy deleted or turned off by hand is back within a minute, and no source is asked | new | new | CI | new | new | new | new |  |
| E.28 | With the local monitor on, a session of the harness starts no sync | CI | CI | new | new | new | new | new |  |

### F. Read sessions

| ID | Case | Codex | Claude Code | Pi | OpenCode | Hermes | DeepSeek | Antigravity | Proved by |
|---|---|---|---|---|---|---|---|---|---|
| F.1 | Its sessions are listed with title, folder and date | W\* | W\* | W\* | W\* | W\* | W\* | W\* | [hosted chats], [listing], [cross-application], [hermes writer], [dsh writer], [agy writer] |
| F.2 | A session is read in full and in order | W\* | W\* | W | W\* | W | W\* | W\* | [Pi sessions], [hermes writer], [dsh writer], [cross-application] |
| F.3 | A tool call and its result are read together | W | W\* | W\* | W\* | CI | CI | CI | [Windows, November], [dsh writer], [Pi sessions] |
| F.4 | Images and attachments are read | CI | W\* | CI | new | CI | CI | new | [Windows, November] |
| F.5 | A compacted session is read, with its summary | CI | W | CI | CI | CI | CI | new | [Windows, November] |
| F.6 | The sessions of its subagents are listed under their parent | W | W | n/a | R\* | CI | CI | CI | [Windows, November], [opencode] |
| F.7 | Forks and branches are read | CI | W | W\* | CI | CI | CI | CI | [forks], [Pi sessions] |
| F.8 | Archived sessions are marked | CI | n/a | n/a | CI | CI | n/a | n/a |  |
| F.9 | A session in progress is marked as live | n/a | W | n/a | n/a | n/a | n/a | n/a | [listing] |
| F.10 | A session written while it is read gives no broken message | CI | CI | CI | new | new | CI | CI |  |
| F.11 | A record of an unknown type does not stop the reading | CI | CI | new | new | new | n/a | CI |  |
| F.12 | A very large session is read without filling the memory | new | W\* | CI | new | new | new | new | [Windows, November] |
| F.13 | With an empty store Mukade says so. With none, `list` prints nothing and exits with 0 | W\* | CI | CI | CI | CI | CI | CI | [hosted chats] |
| F.14 | Reading changes no file of the store | W | W\* | W\* | W\* | CI | CI | CI | [summary] |

### G. Move sessions

| ID | Case | Codex | Claude Code | Pi | OpenCode | Hermes | DeepSeek | Antigravity | Proved by |
|---|---|---|---|---|---|---|---|---|---|
| G.1 | A session of each other harness can be written into it | W\* | W\* | W\* | W\* | W\* | W\* | W | [cross-application] |
| G.2 | The written session is read back with the same messages | W\* | W\* | W | W\* | W | W\* | W\* | [cross-application], [Pi sessions], [hermes writer] |
| G.3 | The harness lists or opens the written session with its own command | W | W | W | W | W | W | W | [cross-application] |
| G.4 | When the written session is resumed, the model receives the earlier messages | W | W | W | R | new | W | W | [cross-application], [Pi sessions], [live hops], [agy writer] |
| G.5 | Its sessions can be written into each other harness | W\* | W\* | W\* | W\* | W\* | W\* | W | [cross-application] |
| G.6 | Tool calls are translated, or travel as text when there is no such tool | W\* | W | W | W\* | W | W | W | [Windows, November], [reasoning], [hermes writer], [dsh writer], [agy writer] |
| G.7 | Reasoning of another provider is left out, and the result says so | CI | new | W | CI | W | CI | W | [Windows, November], [hermes writer], [agy writer] |
| G.8 | The subagent sessions travel when asked | CI | W | new | R | new | new | CI | [Windows, November], [opencode] |
| G.9 | Native compaction is written, or refused with a reason | R | R | R | R | CI | CI | CI | [native compaction] |
| G.10 | An id that is already taken is refused before anything is written | CI | CI | CI | CI | n/a | CI | CI |  |
| G.11 | A session exported to a file is imported from it | R | W | R | R\* | new | new | new | [Codex reasoning], [Windows, November], [live hops] |
| G.12 | The source session stays the same, byte by byte | W | W | W | W | new | new | new | [summary] |

### H. Ask and models

| ID | Case | Codex | Claude Code | Pi | OpenCode | Hermes | DeepSeek | Antigravity | Proved by |
|---|---|---|---|---|---|---|---|---|---|
| H.1 | `mukade ask` prints the answer and names the session | L | L | L | L | L | L | CI | [ask] |
| H.2 | A session is continued by its id | L | L | L | L | L | L | new | [ask] |
| H.3 | The chosen model reaches the provider | L | L | L | L | L | L | n/a | [ask] |
| H.4 | The chosen effort reaches the provider | L | L | L | CI | L | n/a | n/a | [ask] |
| H.5 | An ephemeral question leaves the store as it was | L | L | L | L | n/a | n/a | n/a | [ask] |
| H.6 | With `--no-tools` no tool is offered to the model | L\* | L | L | L | L | L | n/a | [no tools] |
| H.7 | An option it cannot honour is refused before the harness starts | L | L | L | L | L | L | CI | [no tools], [ask] |
| H.8 | `mukade models` lists its models | L | L | L | L | n/a | n/a | n/a | [ask] |
| H.9 | At the deadline the harness and its child processes are stopped | L | new | CI | new | L\* | new | new | [ask] |
| H.10 | A missing program is reported as such | CI | new | new | new | new | new | new |  |
| H.11 | With `--system` the text reaches the model as the system's instructions, whole, and not as the user's | L | L | L | L | L | L | n/a | [system prompt] |

### I. Chat

Run the same sequence on Codex, Claude Code, Pi, OpenCode, Hermes, DeepSeek Harness and Antigravity CLI.
Use [chat_member.py on Windows](../live-tests.md#on-windows) with a fresh profile and a loopback model for each.
Record the build, harness version, trust or setup required, room members, event IDs, sender, recipients and elapsed
time. Keep member handles and credentials out of the record. The marks below include earlier runs of individual cases.
Use the dated table for the latest results and gaps.

| ID | Case | Codex | Claude Code | Pi | OpenCode | Hermes | DeepSeek | Antigravity | Proved by |
|---|---|---|---|---|---|---|---|---|---|
| I.1 | One agent has joined by its first prompt. Record the unprompted launch separately | W | W | W | W | W | W | W | [December chat], [agy chat] |
| I.2 | A line written before it started reaches the model with the prompt | W | W | W | W | W | W | new | [December chat] |
| I.3 | The agent sends a reply to the host in the room | W | W | W | W | W | W | W | [December chat], [agy chat] |
| I.4 | Launched with `--listen`, it goes on when a line addressed to it arrives | W | W | W | W | W | W | W | [December chat], [agy chat] |
| I.5 | Ctrl+C closes the listener and leaves no process | W | W | W | W | W | W | new | [December chat] |
| I.6 | Connect adds Mukade to its MCP settings, and disconnect puts them back | new | new | new | new | n/a | n/a | W\* | [agy chat] |
| I.7 | Agent state, ordinary exit, forced termination and recovery | W\* | W\* | W\* | W\* | W\* | W\* | CI | [Agent status results](#agent-status-results) |
| I.8 | No reply, late answer, retirement and a draft with a departed recipient | W\* | W\* | W\* | W\* | W\* | W\* | CI | [Agent status results](#agent-status-results) |

#### Chat round

1. **I.1, before typing.** Join a fresh room as host `pm`. Send a unique line. Launch a lead from Chat with
   `--listen 300`. Repeat in a clean room for each setting. Leave the terminal untouched. Require exactly one
   active member of the selected harness within 12 seconds in both cases. Record its ID and assigned name.
   A setup screen, an open terminal or an MCP connection alone cannot prove membership.
2. **I.1 and I.2, first turn.** Verify that **Start now** is selected by default and warns about credits.
   Its first turn must start automatically. With **Wait for an @mention**, verify zero model requests on launch,
   after a plain line and after `@pm`. Mention the assigned agent. Check the first model request for the earlier
   line and, in deferred mode, the mention. Both paths must reuse the original member ID without a second join.
3. **I.3, agent to host.** Ask `@<assigned-name> use chat_send to reply @pm READY` in the room, using this as
   the first mention in deferred mode. Look for exactly one new message from that member addressed to `pm` in the room
   ledger and in Conversation. Text printed only in the terminal fails this check.
4. **I.4, host to agent.** Once the turn ends, send a plain line and a line addressed to `@pm`. Allow three
   seconds and check for no wake or reply. Within the listen interval send `@<assigned-name> reply to @pm`.
   Check its recipient ID, delivery of both pending lines with the mention and exactly one later reply to `pm`
   from the same member. The agent must resume listening. A reply from an earlier turn cannot count.
5. **I.5, cancel.** Press Ctrl+C while it listens. Record the number of presses and elapsed time. Check that
   its process tree ends after the harness's shutdown grace period, the member leaves and the service still answers
   for the host. Repeat before the first mention. No model request may result from cancellation.

Keep the desktop check in the same terminal from launch through the first reply. The automated test uses
`--start-now` for one turn and `--wait-for-mention` for a second member through two mentions and cancellation.
It supplies explicit harness arguments for the local model. Record the desktop defaults independently.
`run.mjs` covers only a prompted join and delivery. A substitute for a harness or a pre-enabled plugin gives
partial evidence.

#### Agent status round

Repeat I.7 and I.8 on all seven harnesses with isolated profiles. Compare **Members** with the desktop
`chat_members` reply. Use the same member ID throughout each launch. Never terminate a personal process.

1. Defer the first turn. Expect **Waiting for an @mention** with no model request, then **Starting** on a direct
   message. A hook reports **Active**. After a reply, check **Listening**. With a short listen period, let it
   expire and check **Idle · listening ended**. Brief states can pass between window refreshes.
2. Quit normally. Check **Exited**, a departure time and no selectable recipient. Repeat with an error exit
   and check **Failed**. A launch that fails between refreshes must stay visible in Members.
3. Terminate only a waiting test launcher in its own job. Allow 12 seconds for **Interrupted** and a departure
   time. Verify `pm` stays active and a new mention cannot reach the departed member. Repeat with a recovered
   member handle and verify the previous launcher cannot retire the new session.
4. Hold back the mock reply to a host's direct mention or **To** selection. At 59 seconds expect no warning.
   At the first refresh after 60 seconds expect **No reply** on the agent and message. Release the reply and
   verify the warning clears. Repeat with a plain message and `@all` and check that neither starts the timer.
5. Keep a draft addressed to the agent. Cancel **Retire member** once. Confirm it as the host and verify the
   old handle stops working, history stays intact, and sending the draft requires changing its recipient.

#### Chat on Windows, 20 December 2026

Baseline before the two start options. The later development runs below use fresh profiles.
Mukade 0.1.17, commit `b8452350e7b1`. The portable archive matched SHA-256
`a7ebcfaada0d7c991c09b8edd424d918bf0678da6ebe1d6963154414bf878b7b`. The isolated runs used the packaged
programs, temporary profiles and a local mock. “Absent” only describes the first 12 seconds in that profile.

| Harness | Without a prompt | Prompt, join and reply | Quiet, mention, reply and Ctrl+C | Limits |
|---|---|---|---|---|
| Codex 0.179.0 | Absent | Passed | Passed | Three trusted hooks. Desktop also observed below |
| Claude Code 2.1.353 | Absent | Passed | Passed | Direct tools enabled for the mock |
| Pi 1.4.0 | Absent | Passed | Passed | Mock provider selected on the command line |
| OpenCode 2.2.5 | Absent | Passed | Passed | MCP tools can appear after the first model request. The mock allows one extra step |
| Hermes Agent, reported `vunknown (2026.9.24)` | Absent with plugin enabled | Passed with plugin enabled | Passed with plugin enabled | **Open** on first activation |
| DeepSeek Harness 0.2.2-rc.1 | **Open**, exits | Passed with `--profile headless` | Passed with that profile | Launch without a profile fails |
| Antigravity CLI | Unchecked | Adapter only | Adapter only | Real hooks and service, simulated CLI. No Google account or model |

**Desktop observation, Codex.** The terminal opened at 10:54:35 local time. MCP connected at 10:54:41.
At 10:55:01 the host was still alone. The first terminal prompt at 11:00:04 brought in `codex-1` and a room
reply followed at 11:00:14. Two plain lines caused no wake. A mention at 11:01:06 received a reply to `@pm`
at 11:01:13 (events 8 and 9). The other six desktop launches remain unchecked. The CLI results above cover
separate processes. Codex [queues session start](https://github.com/openai/codex/blob/rust-v0.179.0/codex-rs/core/src/session/session.rs#L2374)
and [runs the hook during a turn](https://github.com/openai/codex/blob/rust-v0.179.0/codex-rs/core/src/session/turn.rs#L390).

**Development build with both launch modes.** [Windows build of 38cefda](https://github.com/acaprino/mukade/actions/runs/50614330656),
portable ZIP SHA-256 `965cf0f5e5d1754cb130227874cc4ae4e3f0d5180b2ac2ea22f3205d9e61795b`.
The isolated CLI round passed on Codex, Claude Code, Pi, OpenCode, Hermes (including first activation)
and DeepSeek Harness. The Antigravity adapter passed with a substitute CLI. Each deferred member joined
in 0.4–1.8 seconds and stayed quiet before its first direct message. No remote model ran.
A separate Codex probe used the exact desktop arguments without a custom prompt. The immediate member
joined in 1.56 seconds, the first model request included the automatic prompt and the next mention reached
the same member. The deferred member joined in 2.58 seconds, with zero model calls before cancellation.

#### Agent status results

On 20 December 2026 the [Windows pre-release dev-2561896](https://github.com/acaprino/mukade/releases/tag/dev-2561896)
reported commit `256189653e48d8821548c440c683e0cc98f6d97a`. The portable ZIP matched the release digest
`9d5f35ea0b929e71f763b58a9ec233d23f2acd798b99c65b0a27baefc950ca62`. The harness versions were the same as
in the baseline. The runs used fresh homes, the desktop's JSON-line requests and the local mock.

Times are seconds. **Join** is the deferred launch to `waiting`. **Wake** is the second directed message
to the reply from that same agent. **Interrupted** runs from terminating the waiting launcher's isolated
Windows job until the desktop reports both `interrupted` and `left_at`. **Delayed** is a second run with
the reply held for at least 61 seconds. The first reply event is the immediate agent's `chat_send` to `pm`.

| Harness | First reply event | Join | Wake | Interrupted | Delayed |
|---|---|---:|---:|---:|---:|
| Codex | 6 | 0.6 | 0.5 | 0.6 | 65.0 |
| Claude Code | 5 | 0.6 | 0.4 | 1.7 | 63.8 |
| Pi | 5 | 0.7 | 0.3 | 0.9 | 62.5 |
| OpenCode | 6 | 0.7 | 0.8 | 1.1 | 61.7 |
| Hermes | 6 | 0.3 | 1.3 | 0.1 | 62.9 |
| DeepSeek Harness | 6 | 1.2 | 1.6 | 0.6 | 63.9 |
| Antigravity adapter, simulated CLI | 5 | 0.9 | 1.5 | 2.2 | 66.7 |

1. The first member exited normally. The second stayed quiet until addressed, replied twice, returned
   to `listening` and left on Ctrl+C. OpenCode needed two presses. A third member was forcibly terminated.
   The host retired a fourth through `chat_write` without starting a turn. In all cases `pm` stayed active.
2. The standard runner replayed the actual events at 59,999 and 60,000 milliseconds. For the delayed run,
   start `mock-model.mjs` with `--hold <file>`, create the file just before the second mention and remove it
   after 61 seconds. Pause the Antigravity substitute before its second send instead. While held, the member
   was `active` and the desktop's `unansweredMentions` returned the pending event. Each reply cleared the warning.
3. Codex with the window's exact arguments joined in 0.58 seconds on immediate start and 1.71 seconds
   on deferred start. The latter was cancelled before a model request. A two-second listen expired to `idle`.
   A separate simulated process was terminated with the service offline. Restart recovered the missed leave.
   Rejoining and leaving again did not inherit the previous interruption.

**Coverage limits.** [Verify](https://github.com/acaprino/mukade/actions/runs/50617142587) covered exit code 42,
SIGKILL, rejoin, polling, draft preservation and confirmation. The Windows tests exercised the desktop protocol
and view logic. The actual window controls, the default prompt on the other six harnesses and the real
Antigravity CLI remain unchecked on this build. The Antigravity timings measure only its adapter and substitute.

### J. Work and handoff

| ID | Case | Codex | Claude Code | Pi | OpenCode | Hermes | DeepSeek | Antigravity | Proved by |
|---|---|---|---|---|---|---|---|---|---|
| J.1 | `mukade work` reads the folder, the branch and the changed files of a session | W | CI | new | new | new | new | new | [hosted chats] |
| J.2 | `mukade handoff` prints the command that opens it with the prompt, and `--run` starts it | CI | W\* | n/a | n/a | n/a | n/a | CI | [hosted chats] |

### K. In the window

| ID | Case | Codex | Claude Code | Pi | OpenCode | Hermes | DeepSeek | Antigravity | Proved by |
|---|---|---|---|---|---|---|---|---|---|
| K.1 | Its sessions are in the sidebar, and one opens with its messages | new | CI | new | new | new | new | new |  |
| K.2 | A session is moved to another harness from the window | new | CI | CI | new | new | new | new |  |
| K.3 | The written session is opened in a terminal from the window | CI | CI | CI | CI | CI | n/a | CI |  |
| K.4 | A resume the window refuses (a subagent, a harness with no terminal resume) offers a command the harness accepts, and it continues the session | n/a | CI | n/a | n/a | n/a | new | new |  |

### L. Projects, builds and cleanup

| ID | Case | Codex | Claude Code | Pi | OpenCode | Hermes | DeepSeek | Antigravity | Proved by |
|---|---|---|---|---|---|---|---|---|---|
| L.1 | The build of a project is installed from Plugins in the chosen profiles only | new | new | CI | CI | new | new | CI |  |
| L.2 | Export writes only the chosen variant, and it installs with the harness's own command | CI | new | new | new | new | new | new |  |
| L.3 | Above 15 skills, each built plugin shows one skill. A command the person calls by name still works | new | new | new | CI | new | new | CI |  |
| L.4 | The rules of the built plugins reach the model once, and the person's own instructions stay | CI | new | CI | new | CI | new | CI |  |
| L.5 | With cleanup allowed, the plan names each plugin it removes, and only the enabled profiles change | CI | new | new | new | new | new | CI |  |
| L.6 | It writes a new project, and the package passes the checks of the factory | n/a | CI | n/a | CI | CI | n/a | n/a |  |
| L.7 | A run is cancelled: the agent ends, and the project file stays as it was | n/a | CI | n/a | new | new | n/a | n/a |  |
| L.8 | A simulated request gets its answer | CI | CI | n/a | n/a | n/a | n/a | n/a |  |
| L.9 | The factory's MCP server is added to a profile on request, answers, and is removed | new | new | n/a | n/a | n/a | n/a | n/a |  |
| L.10 | A listed plugin is adapted to the person's instructions. When the source or the instructions change, it asks for it again | n/a | new | n/a | n/a | n/a | n/a | n/a |  |

### Cases proved in part

| Case | Harness | What was seen, and what was not |
|---|---|---|
| A.2 | Codex, Pi, OpenCode, Hermes, Antigravity | Opened in an isolated home, where a plugin had been installed and removed before |
| A.2 | Claude Code | An empty profile opens its first-run setup, a session was not opened there |
| A.3 | Codex, Pi, OpenCode, Antigravity | Closed with its terminal or by SIGTERM, not by Ctrl+C |
| A.3 | DeepSeek | Ctrl+C closed it in a chat room, leftover processes are not mentioned |
| A.4 | Hermes | Through `mukade ask`, with the prompt on stdin, not as an argument |
| A.5 | Hermes, DeepSeek | Folders with spaces only |
| B.1 | Antigravity | The program is named, version and store are not recorded |
| B.2 | Hermes, DeepSeek, Antigravity | Only the program's name in `vago list` is recorded |
| D.1 | Hermes, DeepSeek | Its store was listed, the record does not say no variable was set |
| F.1 | Codex | Title and folder recorded, date not |
| F.1 | Claude Code | 303 sessions with their folders, title and date not recorded |
| F.1 | Pi, Antigravity | Listed by its id, title, folder and date not recorded |
| F.1 | OpenCode | 137 sessions with their folders, title and date not recorded |
| F.1 | Hermes | Listed with its title, folder null, date not mentioned |
| F.1 | DeepSeek | Title recorded, folder and date not |
| F.2 | Codex, Claude Code, OpenCode | Whole recorded conversation reached Pi's model request, its order is not stated |
| F.2 | DeepSeek | Read back, order and completeness not recorded |
| F.2 | Antigravity | A recorded conversation was read and moved, its messages were not compared |
| F.3 | Claude Code | Recorded session, dsh rebuilt its two calls with results |
| F.3 | Pi, OpenCode | Recorded session with two calls, their results are not named |
| F.4 | Claude Code | An image was read, other attachments not tried |
| F.6 | OpenCode | Children that Mukade wrote, not OpenCode's own, OS not named there |
| F.7 | Pi | Hand-built branches only, a fork was not tried |
| F.12 | Claude Code | 132 MB read in 1.0 s, memory not recorded |
| F.13 | Codex | Says so with no store named, an empty store was not tried |
| F.14 | Claude Code, Pi | The source file was unchanged, the rest of the store was not compared |
| F.14 | OpenCode | Rows compared, not the file, a fork was made and deleted |
| G.1 | Codex, Claude Code, Pi, OpenCode, Hermes, DeepSeek | From the five others on Linux, from Antigravity on Windows |
| G.2 | Codex, Claude Code, OpenCode, DeepSeek, Antigravity | Read back, the messages were not compared |
| G.5 | Codex, Claude Code, Pi, OpenCode | Into the five others on Linux, into Antigravity on Windows |
| G.5 | Hermes | A database seeded from a fixture, not Hermes's own session |
| G.5 | DeepSeek | A synthetic log, one that dsh itself wrote was not tried |
| G.6 | Codex | A Codex call written back into Codex, none from another harness |
| G.6 | OpenCode | JanuraCode's OpenCode, a synthetic OpenCode history |
| G.11 | OpenCode | The file came from Pi, no OpenCode session was exported |
| H.6 | Codex | None with the mock model, other models still get `apply_patch` |
| H.9 | Hermes | Stopped at the deadline, child processes not mentioned |
| I.6 | Antigravity | Connect worked, disconnect left an empty `mcpServers` in a file that was empty |
| J.2 | Claude Code | Command and note printed, `--run` was not run |

## Copies, profiles and moves

| ID | Case | Codex | Claude Code | Pi | OpenCode |
|---|---|---|---|---|---|
| 1.4b | A program that cannot be run is refused when the harness is saved | fixed | W, except [an empty file](#open-points) | new | new |
| 1.5 to 1.7 | Native program alone, and beside npm in both orders of `PATH` | W | W | new | new |
| 1.8, 1.9 | A portable launcher on `PATH` is listed once, as portable. Only its own profile is proposed, and the system profile is refused | W | W | W | W |
| 1.11 | The profiles that were not selected do not change | W | W | W | W |
| 1.I | Two profiles have the plugin and one is left out of the update: its model still receives the old version | W for a deselected profile | to confirm, seen in 4.Q | new | new |
| 1.J | Two profiles with the plugin of 0.1.9 share one folder. The first update gives its own to the profile updated, and the other stays as it was | n/a | new | n/a | n/a |
| 1.K | An update fails before it replaces the copy: the model still receives the old version | new | new | new | new |
| 1.L | Mukade's folder is moved: the plugins still load, or the next check says what is missing | new | new | new | new |
| 1.V | A saved profile whose folder is gone can be renamed and turned off | fixed | new | fixed | new |
| 1.Vb | A saved profile whose program was uninstalled can be turned off | to confirm | to confirm | new | new |
| 1.X | A plugin is removed from the list and added again: the copy left is adopted, never doubled | W | fixed | fixed | fixed |
| 1.Y | A copy turned off in the harness stays off when the plugin is updated | fixed | fixed | n/a | n/a |
| 2.1, 2.2 | A session blocks the maintenance of its own copy and profile, and of no other. An npm program used with another profile is 2.U | W | W | W | W |
| 2.11, 2.12 | Maintenance is ready again when the session ends | W | W | W | W |
| 2.C | Clean after Repair leaves one version, and it works | W | W | fixed | W |
| 2.U | Update, Repair and Uninstall of an npm program in use with another profile are refused before any file changes | to confirm | to confirm | to confirm | to confirm |
| 4.2 | First start after the folder was moved | W | W | W | W |
| 4.2b | Three starts together after the folder was moved | to confirm | to confirm | to confirm | to confirm |
| 4.3, 4.4 | Scan folder and Repair of a moved copy leave one entry in the list | W | W | W | W |
| 4.6, 4.7 | Sessions reopen with their history after a move | W | W | W for projects outside the copy. Those inside are not rewritten, by choice | W |
| 4.8, 4.9 | The plugin is updated after a move and one version is left | W | W | W | W |
| 4.11 to 4.13 | The old folder exists again, with other files or with a new copy | W | W | W | W |
| 4.A | A second Mukade data folder adopts the copies and updates them | W | to confirm | to confirm | to confirm |
| 4.P | The profile folder was moved by hand | W | fixed | fixed | fixed |
| 4.Q | The profile folder was copied: updating the copy leaves the original alone | W | to confirm | fixed | fixed |
| 5.4 | Mukade is killed during an update: after recovery one whole version is left | W | W | W | W |
| 5.5 | As 5.4, on an adopted copy that holds a file of the person | n/a | new | n/a | n/a |

Rules the harnesses share:

| ID | Case | Result |
|---|---|---|
| 1.U | Add harness does not offer a saved profile again and shows plain paths | fixed |
| 2.3 to 2.8 | A program that uses the profile blocks maintenance: spaces, Unicode, parentheses and `\\?\` in the path, or its working directory inside the profile. A similar prefix does not | fixed |
| 2.9 | A script or a program that only has the name of a harness does not block | W, with [one refusal to explain](#open-points) |
| 2.10 | A file held open stops the operation | W |
| 6.1 | A registry from an earlier installation is imported after a review. Its profiles come in turned off, and nothing is installed or removed | CI |
| 4.R | 0.1.8 is opened on data already used by 0.1.9 | It changes nothing by itself. Sync pressed there adds a second copy on Pi and OpenCode. Going back needs a backup of the data folder |

## Tray, window and concurrency

The harness is Pi, except in 3.Dc, which uses Claude Code.

| ID | Case | Result on 0.1.9 |
|---|---|---|
| 3.A | At the hour one sync runs, with the window visible or minimized | W |
| 3.B | Visible window with an open review: nothing is applied. One sync runs after it is closed | W |
| 3.C | Window in the tray: only the selected plugin is updated, on the enabled profile only | W |
| 3.D, 3.Dc | Window in the tray with an open review: nothing is applied, and the review is still there when the window is opened | W |
| 3.4b | Window in the tray and a change that needs approval: it waits | W |
| 3.E | Sync turned off, from the window or from the command line: nothing changes | W |
| 3.F | Quit: nothing changes afterwards | W |
| 3.5, 3.7 | The window opened again shows the real state, and a deselected copy as still installed | W |
| 3.6 | A second start with the same data folder leaves one window | W |
| 3.W | A review that is out of date is not applied, five ways | W |
| 3.G | Local monitor on, window visible or in the tray: a saved `.mp` file updates its plugin within a minute, and no other source is asked | new, not in 0.1.9 |
| 3.H | Start at sign-in: this copy starts in the tray and syncs at the hour. Turned off, its entry in Windows is gone. The entry of another copy is left alone | new, not in 0.1.9 |
| 3.I | A plugin operation longer than five minutes (the sync at start, Check now, an apply): the window waits for its end, with no "did not answer plugins within 300 s", and its controls come back | W on `dev-644dd6a`. Failed before `07a5b3d` |
| 3.J | Quit Mukade during a sync started from the tray: it quits at once, with no "Wait for the current operation to finish", the command line ends the sync, and the activity records it | new |
| 5.1 | Five syncs at the same instant make each change once | W |
| 5.2 | Two data folders on one profile install one copy, and one of them says so | W |
| 5.3 | Two edits of the list at the same instant: one is refused and nothing is lost | W |

They ran with the real interval. On `dev-d3a79bc` the hour was not completed, and the code of the tray changed afterwards:
all of them are to be repeated on the next build.

3.I ran on 18 December 2026 on native Windows, with `dev-644dd6a` on a real data folder with four harnesses and eleven
plugins. The sync at start took 782 s and ended with "Every source answered", the window waiting throughout. The other
operations ended within 300 s: the command line's `check` in 158 s, the sync at start in 130 s, Check now in 101 to 138 s,
one replacement in 5 s and fifteen changes in 48 s. A sync is longer than five minutes only some of the time, so 3.I passes
only on a run that crossed 300 s.

## Cases of one harness

Each row is a behavior of the harness that Mukade does not control. After an upgrade it says where to look first.

### Codex

| ID | Case | Result | Proved by |
|---|---|---|---|
| CX.1 | npm's `codex.cmd` starts `bin/codex.js` with Node, and the portable launcher adds `--no-daemon` | W | 1.1, 4.2 |
| CX.2 | `CODEX_HOME` moves the whole profile | W | 1.5 to 1.7 |
| CX.3 | `codex plugin list --json --disable remote_plugin` answers with `installed` | W | 1.4 |
| CX.4 | When Codex refuses that switch, the plain list is read | CI | `codex_unsupported_disable_matches_only_flag_rejection_refusals` |
| CX.5 | `codex plugin marketplace add`, `remove` and `list --json` work, with `name` and `root` in the list | W | 1.4, 4.P |
| CX.6 | `codex plugin add` installs a version, and `remove` takes off the one with the old id | W | 1.4, 1.X |
| CX.7 | A marketplace that cannot be loaded is named, and the other plugins are still listed. Codex says "failed to load marketplace" or "failed to load configured marketplace" | CI | U.C, `a_marketplace_codex_cannot_load_is_named_in_a_sentence` |
| CX.8 | A plugin is loaded from `plugins/cache` of its own profile | W | 1.I |
| CX.9 | `enabled` in `config.toml` says whether a plugin is on | W | 1.Y |
| CX.10 | `state_<number>.sqlite` has the table `threads` with `rollout_path` and `cwd`, and both follow a moved copy | W | 4.6 |

### Claude Code

| ID | Case | Result | Proved by |
|---|---|---|---|
| CL.1 | `@anthropic-ai/claude-code` names a native program in `bin` | W | 1.1, 4.2 |
| CL.2 | `CLAUDE_CONFIG_DIR` moves the whole profile | W | 1.5 to 1.7 |
| CL.3 | `claude plugin list --json` says whether a plugin is on. `plugins/installed_plugins.json` has its version, folder and scope `user` | W | 1.4, 1.Y |
| CL.4 | `claude plugin install` and `uninstall` work with `--scope user` | W | 1.4 |
| CL.5 | `claude plugin enable` with `--scope user` turns a plugin on again | CI | `claude_reinstall_repairs_files_and_reenables` |
| CL.6 | `claude plugin marketplace add`, `update` and `list --json` work, with `path` or `installLocation` in the list | W | 1.4 |
| CL.7 | A plugin from a local marketplace folder is read from that folder at each start, not from the copy in the profile | W | 4.Q |
| CL.8 | `claude plugin marketplace remove` uninstalls the plugins of that marketplace and leaves its folder | new | 1.J |
| CL.9 | The data folder, options and secrets of a plugin are still there after Mukade updates it | new | [open point 1](#open-points) |
| CL.10 | `DISABLE_AUTOUPDATER` and `DISABLE_UPDATES` stop the updates of a portable copy | new | U.6 |
| CL.11 | A session in `projects` reopens after a move without being rewritten | W | 4.7 |
| CL.12 | Reset of the default profile also removes the `.claude.json` beside it, and no other file | CI | `native_claude_reset_keeps_local_code_and_removes_the_previewed_sidecar` |

### Pi

| ID | Case | Result | Proved by |
|---|---|---|---|
| PI.1 | `@earendil-works/pi-coding-agent`, installed with `--ignore-scripts`, starts with Node | W | 1.1, 4.2 |
| PI.2 | `PI_CODING_AGENT_DIR` moves the whole profile | W | 4.6, 4.8 |
| PI.3 | A folder path in `packages` of `settings.json` loads the plugin. Mukade edits the file and runs no command of Pi | W | 1.4 |
| PI.4 | An entry of `packages` written as an object keeps its filters when the plugin is updated | CI | `pi_replacement_preserves_resource_filters` |
| PI.5 | `PI_OFFLINE` and `PI_SKIP_VERSION_CHECK` stop the version check | new | U.6 |
| PI.6 | A session of a project outside the moved copy reopens. One of a project inside it is not rewritten, by choice | W | 4.7 |
| PI.7 | The preview of Clean ends before the window gives up after 60 s. A copy has about 16,000 files, and it took 6.8 s | W | 2.C |
| PI.8 | The data folder written with `/` in place of `\` does not register the copy again | **open** | [open point 4](#open-points) |

### OpenCode

| ID | Case | Result | Proved by |
|---|---|---|---|
| OC.1 | `@opencode/cli` names a native program in `bin` | W | 1.1, 4.2 |
| OC.2 | The four `XDG_*` folders move data, configuration, state and cache | W | 4.6, 4.8 |
| OC.3 | An address `file:///…/` in `plugins` of `opencode.json` loads the plugin | W | 1.4 |
| OC.4 | A profile with `opencode.jsonc` is refused with a message, and the file is not written | new |  |
| OC.5 | `opencode.db` has `session_v2.directory` and `project.worktree`, written with `/`, and they follow a moved copy. These versions have no table `session` | W | 4.6, 4.7 |
| OC.6 | `OPENCODE_DISABLE_AUTOUPDATE` stops the updates of a portable copy | new | U.6 |
| OC.7 | The background service is stopped or named before maintenance | new | U.O |
| OC.8 | The service shown for a copy with its own `XDG_STATE_HOME` is its own. Mukade reads `~/.local/state/opencode/service.json` whatever that variable says | new |  |

### Hermes Agent

| ID | Case | Result | Proved by |
|---|---|---|---|
| HE.1 | `HERMES_HOME` moves settings and plugins. Whether every process of Hermes stays inside it is not known | W\* | [lifecycle] |
| HE.2 | `state.db` has schema 32 or later, with the columns the reader needs | W | 33 seen on 0.23.1, [hermes writer] |
| HE.3 | `hermes sessions import --from claude` writes a session and gives it an id of its own | W | [hermes writer] |
| HE.4 | `hermes sessions export --session-id` reads the written session back | W | [cross-application] |
| HE.5 | `hermes plugins list --user --json` gives `name`, `version` and `status` | new |  |
| HE.6 | `hermes plugins install <git address> --ref <commit> --enable --yes-deps` installs the plugin, and `--force` replaces it | new |  |
| HE.7 | The MCP server of a plugin is installed beside it, and taken off when the plugin no longer has one | CI | `hermes_server_package_uses_its_own_portable_manifest` |
| HE.8 | `hermes gateway stop` ends the gateway that an import starts | L | [live runner] |
| HE.9 | Reset is refused with its reason | new |  |

### DeepSeek Harness

| ID | Case | Result | Proved by |
|---|---|---|---|
| DS.1 | npm's `dsh.cmd` starts `lib/bin.js` with Node | W | [dsh writer] |
| DS.2 | `DSH_HOME` moves settings and plugins. Whether it is enough without `DSH_AGENTS_HOME` is not known | W\* | [lifecycle] |
| DS.3 | A session is `session.v4.jsonl.zstd`, format 4. Another format is refused and named | W | [dsh writer]. The refusal has only automatic tests |
| DS.4 | `dsh --profile headless --session-id` resumes a written session from the folder of that session | W | [dsh writer] |
| DS.5 | `dsh plugin --profile tui add link:<folder>` installs a plugin, and `remove` takes it off | new |  |
| DS.6 | A bundle in `dependencies` of `profiles/tui/package.json` and not in `dsh.profile.bundles` is shown as off | CI | `deepseek_inventory_keeps_disabled_bundles_and_reports_broken_profiles` |
| DS.7 | `Open terminal` and resume say that it has no screen in the terminal | new |  |
| DS.8 | Reset is refused with its reason | new |  |

### Antigravity CLI

| ID | Case | Result | Proved by |
|---|---|---|---|
| AG.1 | A conversation is `conversations/<id>.db`, schema 1, with seven tables and `step_format` 0 | W | [agy store] |
| AG.2 | `agy conversations list` names a conversation that Mukade wrote | W | [cross-application] |
| AG.3 | For an id it does not find, agy starts a new conversation, and Mukade reports it as an error | new |  |
| AG.4 | `agy plugin list --json` gives `name`, `version`, `path` and `enabled` | new |  |
| AG.5 | `agy plugin install <folder>` replaces a copy with the same name, and `uninstall` takes it off | new |  |
| AG.6 | When a plugin is in use, agy refuses to move its copy aside and Mukade names the program to close | CI | `only_agys_own_words_about_moving_the_copy_aside_mean_in_use` |
| AG.7 | A plugin goes to the profile chosen in Mukade and not to the person's own. Mukade sets `USERPROFILE` and `HOME`, and on Windows agy 1.5.19 ignored both for its conversations | new | **run this first** |
| AG.8 | The hooks in `.agents/hooks.json` stay after a chat member exits, and a hook of another name is kept | W | [agy chat] |
| AG.9 | `AGY_CLI_DISABLE_AUTO_UPDATE` stops its updates | new | U.6 |

With two versions of a plugin configured, Claude Code, Pi and OpenCode gave the model the older one. This is why one
version must be left (1.X and 4.9).

## When a harness publishes a new version

1. Install it in a test folder, beside the version in use.
2. Run the [lifecycle](../live-tests.md#cross-application-lifecycle) with `--latest --harness <name>` and the
   [hops and chat](../live-tests.md#after-a-harness-update) with `--latest`.
3. Go through the [cases of that harness](#cases-of-one-harness).
4. Run the cases below, then the [tests to always run](#tests-to-always-run).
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

At each push Verify runs the automatic tests on Linux: about 2,000 of the Rust code, 200 of the window and 180 of the plugin
factory. They use stand-ins in place of the vendors' programs, so they protect Mukade's side and not the behavior of a new
harness version. Most of them use one harness only, so CI is written above only for the harness a test uses. The list was
checked against the run on commit `8d41a81`.

<details>
<summary>The tests of each basic case</summary>

| Case | Harness in the test | Test | What it checks |
|---|---|---|---|
| A.1 | Codex | `portable_launcher_updates_rolls_back_and_rejects_a_broken_build` | The portable copy's launcher prints the installed version, 1.0.0 |
| A.5 | Codex | `portable_move_rebases_internal_paths_and_preserves_outside_projects` | Installed in "a (È) 日本語", then moved, the launcher runs from "new location" |
| A.5 | Codex | `portable_launcher_updates_rolls_back_and_rejects_a_broken_build` | The launcher of a copy in "portable with spaces" runs; spaces only |
| A.6 | Codex, Claude Code, Pi, OpenCode, Hermes, DeepSeek | `each_harness_gets_the_prompt_intact_on_stdin_and_its_answer_is_read` | `mukade ask` hands a stand-in program the awkward prompt byte for byte |
| A.6 | Antigravity | `antigravity_gets_the_prompt_as_its_last_argument_and_no_stdin` | Quotes and & reach a stand-in program unchanged as its last argument |
| A.8 | Pi | `a_failed_run_exits_4_and_a_leftover_5` | `mukade ask` exits 4 on a recorded ECONNREFUSED, and at its deadline |
| A.8 | OpenCode | `a_run_that_exits_with_an_error_says_why` | `mukade ask` gives the recorded ECONNREFUSED as an error, exit code 4 |
| A.8 | Codex | `codex_failures_are_errors` | The recorded output of an unreachable provider is read as an error |
| A.8 | Claude Code | `claude_code_error_result_is_a_failure_with_its_message` | The recorded output of an unreachable provider is read as an error |
| B.1 | Codex, Claude Code, Pi | `harnesses_json_golden_output_matches_vago_core_backed_catalog` | JSON names each one's program path, version and configuration folder |
| B.1 | Codex, Claude Code, Pi, OpenCode | `harness_inventory_uses_standard_store_roots_when_the_variables_are_unset` | Names the store's path, recognized, with one session; no program or version |
| B.1 | Pi | `harness_inventory_uses_a_managed_pi_launcher_from_the_catalog` | Names Pi's program and its version 9.8.7 |
| B.1 | Claude Code | `harness_inventory_probes_a_configured_binary_without_creating_probe_files` | Names the program's source and its version 9.9.9 |
| B.2 | Claude Code | `finds_multiple_path_copies_shadowing_bundled_and_portables` | Four copies are listed, with method, version and status; not the profile |
| B.2 | Codex, Claude Code, Pi, Hermes, Antigravity | `verified_method_signatures_and_unverified_rules_stay_unknown` | Only the install method of each copy, or unknown |
| B.2 | Codex, Claude Code | `list_describe_scan_and_versions_work_on_fixture_environment` | `vago list` has the portable copies; the details have the version |
| B.2 | Claude Code | `the page reads what the real vago lists, describes and scans` | The page finds method, version and profile in a recorded `vago list` |
| B.3 | All seven | `emits_seven_not_found_placeholders_when_nothing_is_installed` | Each harness not installed stays in the list as not found |
| B.3 | Claude Code | `installation, program and portable actions follow the selected copy` | A harness not installed is offered Install |
| B.4 | Codex | `harness_inventory_says_a_configured_binary_that_is_not_there` | A named program that is not there is said so, version unknown |
| B.5 | Claude Code | `finds_multiple_path_copies_shadowing_bundled_and_portables` | The first copy on PATH is active, the second is shadowed |
| B.5 | Claude Code | `windows_apps_claude_alias_shadows_real_claude_copies_behind_it` | The copy first on PATH is active, the one behind it shadowed |
| B.6 | Claude Code | `inspect_reports_credential_override_names_never_values_and_sizes` | The details have login, size and overrides |
| B.6 | Claude Code | `a_live_claude_session_is_not_assumed_to_be_remote_control` | The running session that uses the profile is named |
| B.7 | Codex, Hermes, Antigravity | `parses_npm_github_and_antigravity_feeds_offline` | The latest version is read from recorded npm, GitHub and Antigravity feeds |
| B.7 | Claude Code | `the update of a card is the binary Mukade runs against the latest version, not a bundled copy` | The card names the latest version, 2.1.348 |
| B.8 | Codex | `a check of the feeds names the job while it runs, then says what it found` | A feed whose host does not resolve is said, others still counted |
| B.8 | Claude Code | `a feed that failed counts only for a harness with a copy on this computer` | A failed feed is reported only for a harness with a copy |
| B.9 | Claude Code | `registry_saves_atomically_and_deduplicates` | The same portable copy added again leaves one entry |
| B.9 | Codex | `old_launcher_move_keeps_repair_visible_and_retires_the_missing_location` | After a move and a scan there is one entry |
| B.9 | Claude Code, Pi | `the portable folders a scan found are registered once each` | The folders a scan found are registered once each |
| B.9 | None | `what a folder scan registered is said, and an empty folder says nothing` | A scan that adds nothing says the copy is already listed |
| B.10 | Claude Code | `registry_lives_in_mukade_data_and_carries_over_the_old_one` | Forgotten copy leaves the list; a later scan finds its folder again |
| C.1 | Codex | `reset_requires_the_exact_review_and_preserves_programs` | The preview of a reset leaves `config.toml` where it was |
| C.2 | Codex | `system_npm_install_update_repair_reset_and_uninstall` | Installed with a fake npm after its own `--version` answers |
| C.3 | Codex | `portable_launcher_updates_rolls_back_and_rejects_a_broken_build` | Installed in a new folder, its launcher runs |
| C.4 | Codex | `portable_launcher_updates_rolls_back_and_rejects_a_broken_build` | Installed with `--to-version 1.0.0`, it prints 1.0.0 |
| C.5 | Codex | `portable_launcher_updates_rolls_back_and_rejects_a_broken_build` | Updated, the launcher prints 2.0.0 |
| C.5 | Codex | `system_npm_install_update_repair_reset_and_uninstall` | Updated to 2.0.0, `config.toml` is still there |
| C.7 | Codex | `clean_only_touches_verified_data_and_rejects_links` | The log is gone, `config.toml` stays |
| C.7 | OpenCode | `opencode_clean_and_reset_respect_xdg_boundaries` | Only the cache is removed |
| C.7 | Claude Code, Pi, Hermes | `clean_keeps_plans_receipts_partial_downloads_and_offline_extensions` | Old logs go; settings, plans, receipts and extensions stay |
| C.8 | Codex | `reset_and_uninstall_of_a_standalone_codex_are_separate` | Reset removes `config.toml` and keeps the program |
| C.8 | Claude Code | `native_claude_reset_keeps_local_code_and_removes_the_previewed_sidecar` | Settings and `.claude.json` gone, the program folder stays |
| C.8 | OpenCode | `opencode_clean_and_reset_respect_xdg_boundaries` | Its four folders are emptied, folders of others stay |
| C.9 | Codex | `system_npm_install_update_repair_reset_and_uninstall` | The npm program is gone, `config.toml` stays |
| C.9 | Codex | `reset_and_uninstall_of_a_standalone_codex_are_separate` | The standalone program is gone, `config.toml` stays |
| C.9 | OpenCode | `script_opencode_removes_only_the_program` | The program is gone; cache, share and config stay |
| C.10 | Codex | `portable_launcher_updates_rolls_back_and_rejects_a_broken_build` | Its folder is gone, the system profile stays |
| C.10 | Codex | `moved_portable_runs_before_rescan_and_refuses_deleting_unrelated_files` | Refused while the folder holds a file of the person |
| C.11 | Codex | `portable_launcher_updates_rolls_back_and_rejects_a_broken_build` | Rolled back, the launcher prints 1.0.0 |
| C.12 | Codex | `reset_requires_the_exact_review_and_preserves_programs` | A reset whose files changed after the review is refused |
| C.12 | Codex | `stale_installer_and_failed_staging_do_not_change_live_profile` | An install whose npm changed after the preview is refused |
| C.12 | OpenCode | `service_stop_cannot_expand_a_confirmed_removal` | A clean whose files changed is refused, both logs stay |
| C.13 | Codex | `recover_each_interruption_in_a_reset_without_losing_the_program` | A reset stopped at each step is recovered, the program stays |
| C.13 | Codex | `portable_on_path_is_never_a_system_copy_and_recovery_initializes_it` | An interrupted reset of a portable copy is recovered |
| C.15 | Codex | `reset_requires_the_exact_review_and_preserves_programs` | `reset --yes` is refused without the reviewed plan |
| C.15 | Claude Code | `clean_keeps_plans_receipts_partial_downloads_and_offline_extensions` | `clean --deep --yes` is refused |
| C.15 | Codex | `only_a_reviewed_identifier_can_authorize_changes` | The window refuses a reset that says yes without the reviewed plan |
| D.1 | Codex, Claude Code, Pi | `harness_inventory_uses_standard_store_roots_when_the_variables_are_unset` | With no variable the default store is found, with its one session |
| D.1 | Codex, Pi, Hermes, DeepSeek, Antigravity | `harnesses_json_golden_output_matches_vago_core_backed_catalog` | With no variable the default configuration folder is named |
| D.1 | All seven | `homes_and_configs_match_per_platform_defaults_and_env_vars` | With no variable each default folder is the documented one |
| D.2 | Pi | `changed_files_are_detected_and_repaired_without_touching_other_profiles` | Repairing one profile leaves the second one's files unchanged |
| D.3 | OpenCode | `opencode_updates_preserve_options_without_copying_private_configuration` | Options and the provider's token stay after an update |
| D.3 | Pi | `pi_replacement_preserves_resource_filters` | Replacing a package keeps its filters |
| D.3 | Pi | `the_window_and_cli_share_a_plugin_list_and_only_sync_selected_copies` | The theme and another package stay in `settings.json` after an install |
| D.7 | Pi | `a_profile_whose_folder_is_away_is_turned_off_without_losing_its_plugins` | Renamed, its receipts are equal |
| E.2 | Pi, OpenCode | `legacy_portables_keep_their_receipts_across_save_scan_and_upgrade` | A plugin of a local folder is installed in both |
| E.2 | Claude Code | `an_adopted_claude_copy_stays_off_is_updated_comes_back_on_failure_and_follows_a_moved_profile` | A stand-in Claude Code gets version 3 from a local folder |
| E.2 | Pi | `the_window_and_cli_share_a_plugin_list_and_only_sync_selected_copies` | A local folder is installed in the profile |
| E.2 | Pi | `an_unavailable_source_cannot_block_a_healthy_plugin_or_reuse_an_old_plan` | A local folder is installed at version 2 |
| E.2 | Codex | `codex_sync_maintains_delimited_fleet_agents_md_strips_session_hooks_and_cleans_up_on_removal` | Two local folders are installed through a stand-in Codex |
| E.2 | Pi, Hermes, Antigravity | `pi_hermes_and_oversized_antigravity_policies_reconcile_cleanly` | Two local folders are installed, Hermes and Antigravity through stand-ins |
| E.3 | Pi | `a_pinned_plugin_keeps_its_external_commit_and_ignores_local_shorthand_collisions` | Example/store is taken from its GitHub address and installed |
| E.4 | Pi, OpenCode | `git_updates_the_selected_subdirectory_and_keeps_a_pin` | The subfolder of a repository is resolved; not installed |
| E.5 | Pi | `nested_listing_cannot_supply_a_variant_or_files_to_its_parent` | Only alpha is installed, no folder of beta |
| E.5 | Codex, Claude Code | `one_selection_in_two_catalogs_survives_reordering_and_never_switches_plugins` | Of a store of two only alpha is resolved; not installed |
| E.6 | Pi | `the_window_and_cli_share_a_plugin_list_and_only_sync_selected_copies` | The check has one operation, the packages in `settings.json` are unchanged |
| E.6 | Pi | `an_unavailable_source_cannot_block_a_healthy_plugin_or_reuse_an_old_plan` | The check has one operation, `settings.json` is not created |
| E.6 | Codex, Claude Code | `an_unowned_native_copy_can_be_adopted_on_codex_then_claude_without_replacing_the_row` | The check shows an update for each; the profile is not checked |
| E.7 | Codex | `a_codex_entry_has_the_folder_codex_installed_it_in_and_its_enabled_state` | Version read from a recorded list of Codex |
| E.7 | Claude Code | `a_claude_code_entry_says_whether_its_folder_exists` | Version read from a recorded list of Claude Code |
| E.9 | Pi, OpenCode | `legacy_portables_keep_their_receipts_across_save_scan_and_upgrade` | After an update the next sync has no operations |
| E.9 | Claude Code | `an_adopted_claude_copy_stays_off_is_updated_comes_back_on_failure_and_follows_a_moved_profile` | After an update the next sync has no operations |
| E.9 | Codex | `codex_sync_maintains_delimited_fleet_agents_md_strips_session_hooks_and_cleans_up_on_removal` | After the install the next plan is empty |
| E.9 | Pi, Hermes, Antigravity | `pi_hermes_and_oversized_antigravity_policies_reconcile_cleanly` | After the install the next plan is empty |
| E.10 | Pi, OpenCode | `legacy_portables_keep_their_receipts_across_save_scan_and_upgrade` | After an update there is one entry, at 2.0.0 |
| E.10 | Claude Code | `an_adopted_claude_copy_stays_off_is_updated_comes_back_on_failure_and_follows_a_moved_profile` | After the update the copy is version 2, its old files gone |
| E.11 | Pi | `a_pinned_plugin_keeps_its_external_commit_and_ignores_local_shorthand_collisions` | A new version is published, the pinned copy stays at 1 |
| E.11 | OpenCode | `git_updates_the_selected_subdirectory_and_keeps_a_pin` | Pinned to v1 while the source is at 2, version 1 is resolved |
| E.12 | OpenCode | `git_updates_the_selected_subdirectory_and_keeps_a_pin` | Pinned back to v1, version 1 is resolved; not installed |
| E.13 | Claude Code | `a_claude_code_entry_takes_its_enabled_state_from_its_user_scope_row` | A plugin turned off is read as not enabled |
| E.13 | DeepSeek | `deepseek_inventory_keeps_disabled_bundles_and_reports_broken_profiles` | A disabled bundle is listed as not enabled |
| E.13 | Codex | `a_codex_entry_has_the_folder_codex_installed_it_in_and_its_enabled_state` | A plugin turned off is listed as not enabled |
| E.13 | Pi | `an older copy turned off in the harness waits for no update once the plan leaves it alone` | The window's cell for a copy turned off says disabled |
| E.15 | Pi | `the_window_and_cli_share_a_plugin_list_and_only_sync_selected_copies` | Taken off the list, the settings file stays equal |
| E.15 | Pi | `full_and_scoped_plans_protect_the_same_unowned_installation` | Taken off the list, the copy stays in the inventory, not managed |
| E.15 | Pi | `a deselected copy remains visible until its files are gone` | The window's cell of a deselected copy still has its version |
| E.19 | Pi | `a_second_copy_of_a_plugin_from_elsewhere_waits_for_review` | The person's own package stays until it is reviewed |
| E.19 | DeepSeek | `unowned_disabled_bundle_is_never_passed_to_the_native_installer` | The person's own bundle gets no operation |
| E.19 | Codex, Claude Code | `an_unowned_native_copy_can_be_adopted_on_codex_then_claude_without_replacing_the_row` | A copy installed by hand is blocked until Adopt |
| E.23 | Pi | `nested_listing_cannot_supply_a_variant_or_files_to_its_parent` | Nothing is installed without a Pi build; the message is not asserted |
| E.24 | Pi | `an_unavailable_source_cannot_block_a_healthy_plugin_or_reuse_an_old_plan` | The source is gone: settings unchanged, the error names the plugin |
| E.25 | Pi | `changed_files_are_detected_and_repaired_without_touching_other_profiles` | A changed `tool.js` is found and its original put back |
| E.26 | None | `an_interrupted_native_release_is_replaced_with_the_verified_copy` | A half written release is replaced with the whole one |
| E.27 | Pi | `local_monitoring_checks_consent_and_restores_without_refreshing_other_sources` | A settings file emptied by hand is put back, and a newer source is not taken |
| E.28 | Claude Code | `claude_session_writes_do_not_trigger_plugin_sync` | Files a session writes are not a change; plugin files are |
| E.28 | Codex | `codex_session_writes_do_not_trigger_plugin_sync` | Files a session writes are not a change; plugin files, `config.toml` and `AGENTS.md` are |
| F.1 | Codex | `codex_threads_whose_rollout_is_gone_are_still_listed_from_the_state_database` | Threads whose file is gone are listed with title, folder and date |
| F.1 | Claude Code | `claude_sessions_known_only_from_history_are_listed_as_unreadable` | A session known only from the history has title, folder and date |
| F.1 | Claude Code | `many_session_files_are_listed_whole_and_in_order` | Forty session files are each listed with a title and a folder; no date |
| F.1 | Pi | `listing_exposes_the_parent_session_without_reading_the_transcript` | The listed session has its title and date; the folder is not checked |
| F.1 | Pi | `listing_exposes_the_fixture_working_directory` | The recorded session is listed with its folder |
| F.1 | Hermes | `a_listing_shows_the_sessions_a_picker_shows` | Titles, newest first; the folder and the date are not checked |
| F.1 | DeepSeek | `a_listing_shows_roots_and_forks_and_the_explorer_adds_subagents` | The session is listed with its title, its folder and a date |
| F.1 | Antigravity | `the_store_lists_every_conversation_newest_activity_first` | Each conversation is listed with its title, its folder and a date |
| F.1 | OpenCode | `list_opencode_reads_root_sessions_from_the_selected_store_without_changing_it` | Listed with title and folder, newest first; the date is not checked |
| F.2 | Codex | `conversation_is_the_expected_entry_sequence` | A recorded session's eleven entries are read in their order |
| F.2 | Claude Code | `conversation_is_the_expected_entry_sequence` | A recorded session's ten entries are read in their order |
| F.2 | Pi | `conversation_is_the_expected_entry_sequence` | A recorded session's ten entries are read in their order |
| F.2 | OpenCode | `conversation_is_the_expected_entry_sequence` | A recorded session's eleven entries are read in their order |
| F.2 | Hermes | `an_export_reads_as_the_conversation_it_holds` | An exported session's ten entries are read in their order |
| F.2 | Hermes | `the_store_reads_the_same_session_as_its_export` | Read from the database, every entry equals the export's |
| F.2 | DeepSeek | `the_conversation_is_the_surface_after_the_checkpoint_and_the_prune` | The eight entries left after a compaction are read in order |
| F.2 | DeepSeek | `every_event_of_the_log_is_kept_verbatim_once` | Every event of the log is kept once, equal to the file's |
| F.2 | Antigravity | `a_conversation_reads_as_its_prompts_and_answers` | A recorded conversation's ten entries are read in their order |
| F.2 | Claude Code | `shuffled_recorded_fixture_reconstructs_the_same_conversation` | Recorded rows shuffled in twenty-four ways still give the same conversation |
| F.3 | Codex | `results_are_paired_by_call_id` | Two parallel calls each have their own result, by id |
| F.3 | Claude Code | `results_are_paired_by_tool_use_id_not_by_parent_chain` | Two parallel calls each have their own result, by id |
| F.3 | Pi | `results_are_one_record_each_pairing_with_the_calls` | Two parallel calls each have their own result, by id |
| F.3 | OpenCode | `one_assistant_row_is_one_step_with_both_calls` | Two parallel calls each have their own result, by id |
| F.3 | Hermes | `parallel_calls_keep_their_results_together_and_by_id` | Two parallel calls each have their own result, by id |
| F.3 | DeepSeek | `steps_keep_their_reasoning_text_calls_and_logged_call_events` | Two parallel calls each have their own result, by id |
| F.3 | Antigravity | `a_conversation_reads_as_its_prompts_and_answers` | Four calls each have their own result, one an error, by id |
| F.4 | DeepSeek | `a_user_turn_carries_its_attachments_and_every_text_part` | An image between two texts is read as one attachment |
| F.4 | Hermes | `content_of_every_cell_type_reads` | An image in a prompt is read as one attachment |
| F.4 | Codex | `a_structured_tool_output_stays_structured` | An image a tool returned stays an image; a prompt's image is not checked |
| F.4 | Codex, Claude Code, Pi | `attachments_reach_every_writer_in_its_own_image_shape` | An image in a session Mukade wrote is read back as one attachment |
| F.5 | Codex | `compaction_keeps_the_summary_and_folds_the_summary_turn` | One compaction entry, with the session's own summary |
| F.5 | Claude Code | `native_compaction_becomes_one_compaction_entry` | One compaction entry, with the session's own summary |
| F.5 | Pi | `compaction_keeps_the_summary_and_first_kept_entry` | One compaction entry, with the session's own summary |
| F.5 | OpenCode | `compaction_keeps_the_summary_and_the_native_boundary` | One compaction entry, with the session's own summary |
| F.5 | Hermes | `a_compaction_in_place_keeps_the_archived_turns_apart_and_the_summary_as_one` | One compaction entry with the summary; the old turns are kept apart |
| F.5 | DeepSeek | `a_checkpoint_is_the_compaction_with_the_summary_the_log_holds` | One compaction entry, with the log's own summary |
| F.5 | Codex | `an_encrypted_codex_summary_is_never_an_empty_message` | With an encrypted summary the session is read, and the missing summary named |
| F.6 | Claude Code | `list_children_names_each_childs_parent_and_kind` | `list --children` gives each its parent and the kind spawn; list alone none |
| F.6 | Claude Code | `list_all_lists_each_child_and_one_without_a_transcript_as_unreadable` | The list with subagents has each one after its parent, the parent named |
| F.6 | Codex | `codex_list_all_adds_the_subagent_threads_with_their_parent` | The list with subagents names the parent of the subagent's thread |
| F.6 | Codex | `codex_children_are_ordered_by_the_call_a_record_of_the_parent_links` | A session's subagents are given in the order it started them |
| F.6 | OpenCode | `list_names_an_opencode_forks_source_and_a_childs_spawner` | `list --children` names the subagent's parent and the kind spawn |
| F.6 | OpenCode | `reader_list_all_includes_opencode_forks_while_list_keeps_roots` | The subagent's session has its parent and the kind spawn |
| F.6 | Hermes | `the_explorer_listing_adds_subagents_and_every_rotated_half` | The list with subagents names the parent of the subagent's session |
| F.6 | DeepSeek | `a_listing_shows_roots_and_forks_and_the_explorer_adds_subagents` | The list with subagents names the parent of the subagent's session |
| F.6 | Antigravity | `the_cli_carries_a_subagent_with_its_parent` | `list --children` names the parent of the subagent's conversation |
| F.7 | Claude Code | `claude_code_reads_every_branch_of_its_tree_as_a_branch` | The two abandoned branches are read, each with where it left |
| F.7 | Claude Code | `a_claude_fork_names_its_origin_in_the_listing_and_when_read` | A fork is listed and read with its origin and where it left it |
| F.7 | Codex | `every_branch_of_a_paginated_thread_reads_with_branches_all` | The abandoned turns are read as a branch, with where it left |
| F.7 | Codex | `a_codex_fork_names_its_origin_and_a_forked_subagent_stays_a_spawn` | A fork is listed and read with its origin and where it left it |
| F.7 | Pi | `pi_reads_every_branch_of_its_tree_as_a_branch` | The abandoned branch is read, with the entry it left from |
| F.7 | Pi | `a_pi_forks_parent_is_the_id_in_its_origins_header_in_the_listing_and_when_read` | A fork is listed and read with its origin |
| F.7 | OpenCode | `a_child_names_its_parent_in_either_form_and_a_fork_its_source` | A fork is read with its source and the message it left at |
| F.7 | OpenCode | `an_opencode_fork_in_the_listing_names_the_message_it_ends_at` | A fork is listed with its source and the message it left at |
| F.7 | Hermes | `a_subagent_and_a_branch_read_with_their_parent_and_kind` | A branch is read with its parent and the kind fork |
| F.7 | DeepSeek | `a_seeded_fork_names_the_parents_event_the_copy_ends_at` | A fork is read with its parent and where it left it |
| F.7 | Antigravity | `a_fork_reads_the_turns_it_copied_and_its_own` | A fork is read with the turns it copied and its own |
| F.7 | Antigravity | `a_fork_names_its_origin_and_step_and_a_rewind_is_no_lineage` | A fork is read and listed with its origin and where it left it |
| F.8 | Codex | `a_codex_rollout_in_archived_sessions_is_listed_as_archived_without_a_state_database` | A session in archived_sessions is listed as archived |
| F.8 | Codex, OpenCode | `archived_false_leaves_out_the_archived_sessions_of_every_harness_and_true_keeps_them` | `--archived` false leaves the archived session out, true keeps it |
| F.8 | Hermes | `a_listing_shows_the_sessions_a_picker_shows` | The archived session is listed as archived |
| F.8 | OpenCode | `list_opencode_reads_root_sessions_from_the_selected_store_without_changing_it` | The archived session is listed as archived, the other is not |
| F.9 | Claude Code | `a_session_a_running_process_registered_is_live` | The session a running process registered is live; an ended one is not |
| F.9 | Claude Code | `a_linux_registration_of_this_process_is_running_and_a_later_start_is_not` | A running process's registration is live; one whose process id was reused is not |
| F.10 | Claude Code | `a_cut_off_last_line_and_a_byte_order_mark_do_not_stop_the_read` | A half-written last line is no message, the rest is read |
| F.10 | DeepSeek | `a_cut_off_zstd_tail_is_dropped_and_said` | A half-written last event is no message, the rest is read |
| F.10 | Antigravity | `a_live_conversation_is_read_with_its_latest_steps_and_left_alone` | While a writer holds the database open, its newest step is read whole |
| F.10 | Codex, Claude Code, Pi | `a_cut_off_last_line_is_kept_as_text_and_a_bad_middle_line_is_refused_alike` | A half-written last record does not stop the read; no more is checked |
| F.10 | Pi | `a_half_written_last_line_is_not_an_error` | A room member observes a session whose last line is half written: two messages |
| F.10 | None | `only_a_cut_off_last_line_is_kept_apart` | In the shared reader of session files, a cut last line is no record |
| F.11 | Codex | `internal_records_are_meta` | Recorded rows of types the reader does not name are kept apart |
| F.11 | Claude Code | `transcript_only_and_internal_rows_are_meta` | Recorded rows of types the reader does not name are kept apart |
| F.11 | DeepSeek | `an_unknown_event_is_refused_unless_it_says_it_is_ignorable` | An event marked ignorable is kept; any other unknown one stops the reading |
| F.11 | Antigravity | `a_subagent_and_its_parent_read_as_calls_and_results` | A recorded step of a type the reader does not name is kept apart |
| F.12 | Claude Code | `a_session_past_the_threshold_is_decoded_a_record_at_a_time_and_reads_alike` | An 18 MiB session is decoded a record at a time; memory not measured |
| F.12 | Claude Code | `a_streaming_build_does_not_hold_the_session` | Streaming a small recorded session holds under a quarter of its entries at once |
| F.12 | Pi | `a_streaming_build_does_not_hold_the_session` | Streaming a small recorded session holds under a quarter of its entries at once |
| F.13 | Claude Code | `harness_inventory_counts_an_explicit_empty_store_as_zero` | An empty store is said to be empty, with 0 sessions |
| F.13 | Pi | `harness_inventory_says_what_an_explicit_store_holds` | An empty store is said to be empty; an unknown layout too |
| F.13 | Hermes | `without_a_home_there_is_no_store` | Listing and reading answer that there is no store |
| F.13 | DeepSeek | `without_a_home_there_is_no_store` | Listing and reading answer that there is no store; an empty one lists nothing |
| F.13 | Antigravity | `a_conversation_is_read_by_its_id_or_the_only_one_it_starts` | With no store the reading is refused, naming MUKADE_AGY_HOME |
| F.13 | All seven | `a_store_that_is_not_named_is_refused_alike_by_every_reading_command` | With no store, list and overview say so, exit 2, naming the variable |
| F.14 | Hermes | `reading_leaves_the_store_as_it_was` | After a read and a list the database has the same bytes and time |
| F.14 | DeepSeek | `reading_and_listing_leave_the_store_as_it_was` | After a list and a read every file of the store is equal |
| F.14 | Antigravity | `a_live_conversation_is_read_with_its_latest_steps_and_left_alone` | After a read and a list the database and its log are equal |
| F.14 | OpenCode | `list_opencode_reads_root_sessions_from_the_selected_store_without_changing_it` | After a list the database is equal; a session's read is not checked |
| F.14 | OpenCode | `list_opencode_sees_uncheckpointed_wal_without_modifying_the_store` | After a list with a writer open, database and log are equal |
| F.14 | Codex | `reading_leaves_both_databases_byte_identical` | After listing ChatGPT's chats both databases are equal; a session's read is not checked |
| F.14 | Pi | `observing_never_touches_the_source_file` | After a room member observes the session, its file is equal |
| F.14 | Claude Code | `a_dump_cannot_replace_the_source_or_its_hard_link` | A dump aimed at its own source is refused, and the source is equal |
| G.1 | Codex, Claude Code, Pi, DeepSeek | `the_cli_hops_a_conversation_into_the_harnesses_that_write_files` | An Antigravity conversation is written into each, its prompt read back |
| G.1 | Hermes | `the_cli_hops_a_conversation_into_hermes` | An Antigravity conversation is handed to a stand-in Hermes import |
| G.1 | Claude Code, Pi | `a_code_mode_rollout_reaches_claude_and_pi_with_native_calls` | A Codex session is written into both, with its calls |
| G.1 | Antigravity | `a_hop_into_antigravity_writes_a_conversation_the_reader_reads_back` | A Claude Code session is written into it |
| G.1 | Hermes | `the_hop_counts_every_call_as_text_form_and_passes_the_strict_gate` | Claude Code, Codex, Pi and DeepSeek sessions are handed to a stand-in Hermes import |
| G.1 | DeepSeek | `the_fixtures_of_every_file_harness_hop_into_dsh_passing_the_strict_gate` | Claude Code, Codex and Pi sessions are written, the first prompt read back |
| G.1 | Codex, OpenCode | `reconstructed_parallel_calls_round_trip_through_each_destination_format` | A Claude Code session is written; OpenCode's import itself is not run |
| G.2 | Pi | `a_hop_reads_the_source_writes_the_destination_and_reports_a_manifest` | Read back, the conversation equals the Claude Code session's |
| G.2 | Codex | `a_hop_into_the_same_harness_keeps_the_conversation` | Read back, the conversation is equal |
| G.2 | Antigravity | `a_hop_into_antigravity_writes_a_conversation_the_reader_reads_back` | Read back, it has every prompt and answer of the source |
| G.2 | Claude Code | `a_claude_tree_hopped_into_claude_code_reads_back_with_the_same_branches` | Read back, it has the same prompts, answers and abandoned branches |
| G.2 | Claude Code | `claude_code_source_round_trips_through_our_claude_code_writer` | Its own recorded session, written and read back, is the same conversation |
| G.2 | Codex | `codex_source_round_trips_through_our_codex_writer` | Its own recorded session, written and read back, is the same conversation |
| G.2 | Pi | `pi_source_round_trips_through_our_pi_writer` | Its own recorded session, written and read back, is the same conversation |
| G.2 | OpenCode | `opencode_source_round_trips_through_our_opencode_document` | The document for OpenCode's import reads back the same; the import is not run |
| G.2 | OpenCode | `reconstructed_parallel_calls_round_trip_through_each_destination_format` | A Claude Code session's document reads back with its calls and results |
| G.2 | DeepSeek | `a_claude_session_reads_back_from_dsh_as_the_same_conversation` | Read back, a Claude Code session has every prompt and as many answers |
| G.2 | DeepSeek | `a_dsh_session_hops_into_dsh_with_its_calls_and_results` | Read back, its own session has its prompts, a call and the result |
| G.5 | Claude Code | `a_hop_reads_the_source_writes_the_destination_and_reports_a_manifest` | Written into Pi, the conversation is equal |
| G.5 | Claude Code | `a_parent_with_a_report_hops_into_every_file_destination` | Written into Claude Code, Codex and Pi, a subagent's report kept |
| G.5 | Codex | `a_code_mode_rollout_reaches_claude_and_pi_with_native_calls` | Written into Claude Code and Pi, with its calls |
| G.5 | Codex | `a_parent_with_a_readable_report_hops_into_every_file_destination` | Written into Claude Code, Codex and Pi, a subagent's report kept |
| G.5 | OpenCode | `a_parent_with_a_report_hops_into_every_file_destination` | Written into Claude Code, Codex and Pi, a subagent's report kept |
| G.5 | Hermes | `a_hermes_session_hops_into_every_file_destination` | Written into Claude Code, Codex and Pi, a prompt kept |
| G.5 | DeepSeek | `a_deepseek_session_hops_into_every_file_destination` | Written into Claude Code, Codex and Pi, a prompt kept |
| G.5 | Antigravity | `the_cli_hops_a_conversation_into_the_harnesses_that_write_files` | Written into Claude Code, Codex, Pi and DeepSeek, its prompt read back |
| G.5 | Antigravity | `the_cli_hops_a_conversation_into_hermes` | Handed to a stand-in Hermes import, with its prompt |
| G.5 | Pi | `the_fixtures_of_every_file_harness_hop_into_dsh_passing_the_strict_gate` | Written into DeepSeek Harness, its first prompt read back |
| G.5 | DeepSeek | `the_hop_counts_every_call_as_text_form_and_passes_the_strict_gate` | Handed to a stand-in Hermes import, with its first prompt |
| G.5 | Pi | `a_session_of_only_interrupted_turns_is_exported_whole` | Written into Claude Code, its prompts and cut-off replies kept |
| G.6 | Pi | `a_hop_into_pi_takes_the_shell_its_settings_name` | Shell calls are calls with pwsh, text with bash |
| G.6 | Codex | `a_hop_into_codex_takes_the_shell_codex_runs` | Shell calls stay calls, or are text with `--dest-shell none` |
| G.6 | Claude Code | `a_hop_into_claude_code_writes_powershell_calls_where_it_runs_the_tool` | PowerShell calls are text, or calls where it has the tool |
| G.6 | Hermes | `every_tool_call_reaches_the_import_in_text_form_with_its_result` | Every call and its result reach the import as text |
| G.6 | Hermes | `hermes_is_a_destination_that_offers_no_tool` | It offers no tool, so a call to read becomes text |
| G.6 | DeepSeek | `turns_steps_and_text_form_calls_are_laid_out_as_dsh_lays_them` | Written: a shell call stays a call, a subagent call becomes text |
| G.6 | DeepSeek | `files_search_and_fetch_translate_into_dshs_own_tools` | Calls on files, searches and pages take the names of its own tools |
| G.6 | Pi | `an_untranslatable_call_becomes_text_in_the_message` | A subagent call is written as text, never as a call |
| G.6 | Codex | `reconstructed_parallel_calls_round_trip_through_each_destination_format` | Two reads, for which Codex has no tool, travel as text with their results |
| G.6 | Claude Code, OpenCode | `translation_is_unchanged_for_every_destination` | A table of calls: each takes the destination's name and arguments, or is text |
| G.6 | OpenCode | `glob_and_ls_reach_only_the_destinations_that_offer_them` | Claude Code's Glob becomes its glob; LS, which it lacks, becomes text |
| G.6 | Antigravity | `capability_tools_are_text_form_in_every_direction` | A subagent, skill, question or MCP call is text, never a call |
| G.7 | Pi | `reasoning_not_carried_natively_is_counted_with_its_reason` | Another provider's reasoning is left out, and the losses say why |
| G.7 | Pi | `dest_protocol_refuses_a_name_it_does_not_know` | With no destination protocol named, the receipt's losses say why reasoning was dropped |
| G.7 | OpenCode, Hermes, DeepSeek, Antigravity | `reasoning_toward_a_format_without_a_place_is_not_blamed_on_the_protocol` | Anthropic's signed reasoning is left out, and the losses say why |
| G.7 | OpenCode | `native_gateway_proof_is_not_relabelled_for_openrouter` | A gateway's reasoning is not written for OpenRouter, and is counted as dropped |
| G.7 | Codex | `a_multi_item_chat_envelope_is_not_silently_reduced_to_one_codex_payload` | A gateway's reasoning is left out for Codex, and counted with the reason |
| G.7 | DeepSeek | `a_signed_block_is_never_written_natively_even_toward_its_own_protocol` | Signed reasoning is left out of the written file; the result is not checked |
| G.7 | None | `drop_foreign_keeps_only_the_same_protocol_with_its_payload` | The rule: reasoning of another protocol is dropped, with that as the reason |
| G.7 | None | `dropped_reasoning_has_a_line_per_reason` | The losses have one line for each reason, with its number |
| G.8 | Claude Code | `hop_children_into_a_destination_without_a_link` | Into Pi, `hop --children` writes its four subagents too; without the flag none |
| G.8 | Claude Code | `claude_children_are_written_into_the_parents_subagents_folder` | Into Claude Code, each is listed under its parent, its conversation kept |
| G.8 | Antigravity | `the_cli_carries_a_subagent_with_its_parent` | `hop --children` into Pi writes the subagent's session too |
| G.8 | Codex | `an_unreadable_child_is_a_loss_and_the_hop_goes_on` | Into Pi, two subagents travel and the unreadable one is named |
| G.9 | Claude Code | `hop_to_claude_with_native_compaction_keeps_the_history_and_appends_the_native_pair` | Written: read back, the session has a native compaction with Mukade's summary |
| G.9 | Pi | `hop_to_pi_with_native_compaction_keeps_the_history_and_appends_pi_entry` | Written: read back, the session has Pi's compaction entry and its tail |
| G.9 | Hermes, DeepSeek | `what_hermes_and_deepseek_refuse_of_a_write_has_the_codes_every_destination_gives` | `--compaction native` is refused with exit 2, and the flag named |
| G.9 | Antigravity | `what_antigravity_cannot_take_is_refused` | `--compaction native` is refused with exit 2, the flag named, nothing written |
| G.9 | Codex | `a_native_budget_appends_a_codex_compacted_record_without_dropping_history` | Written: read back, the session has a native compaction, nothing dropped |
| G.9 | OpenCode | `hop_with_native_compaction_keeps_the_whole_history_and_appends_the_boundary` | The document handed to a stand-in import ends with a native compaction |
| G.9 | OpenCode | `a_native_budget_appends_an_opencode_compaction_record_without_dropping_history` | Its import document keeps every message and ends with Mukade's summary |
| G.9 | Claude Code | `a_native_budget_appends_claude_compact_boundary_and_summary_without_dropping_history` | Its own boundary and summary are appended, and no earlier row is dropped |
| G.9 | Pi | `a_native_budget_appends_a_pi_compaction_entry_without_dropping_history` | Its own compaction entry is appended, and no earlier row is dropped |
| G.9 | Hermes | `what_hermes_cannot_take_is_refused_before_anything_runs` | Refused, the flag named, before the import starts |
| G.9 | DeepSeek | `what_dsh_cannot_take_is_refused_before_anything_is_written` | Refused, the flag named, and nothing is written |
| G.10 | Codex, Claude Code, Pi | `a_reserved_id_the_destination_store_holds_is_refused` | The second hop exits 2 and one file has the id |
| G.10 | Antigravity | `a_hop_into_antigravity_writes_a_conversation_the_reader_reads_back` | The same id again exits 2, the file's bytes are equal |
| G.10 | OpenCode | `a_failed_import_with_a_reserved_id_reports_an_unknown_outcome` | An id its database holds exits 2, and no import is started |
| G.10 | OpenCode | `a_reserved_id_the_selected_database_holds_is_refused` | An id the database holds is refused, a free one is not |
| G.10 | DeepSeek | `a_reserved_id_the_store_holds_under_another_project_is_refused` | An id held in another project is refused, and nothing is written |
| G.10 | DeepSeek | `a_reserved_id_is_used_and_a_malformed_one_refused` | The same id is refused the second time, in either of its shapes |
| G.10 | Pi | `a_file_writer_honors_a_reserved_destination_and_refuses_to_overwrite_it` | A second write to the same id and file is refused |
| G.11 | Pi | `a_fixture_session_hops_into_every_writable_harness_and_imports` | A document exported from Claude Code is imported and listed |
| G.11 | Pi | `an_import_and_a_hop_take_the_folder_and_model_the_window_states` | A document is imported with the folder and model given |
| G.11 | Codex | `write_into_the_same_harness_round_trips_the_conversation` | Its own dumped document is written back, conversation equal |
| G.11 | Claude Code | `write_children_into_claude_code_links_each_to_the_written_session` | Its own dumped document is written back with its subagents; conversation not compared |
| G.11 | OpenCode | `import_uses_the_reserved_session_id_and_provenance` | OpenCode's own export file is read and handed to a stand-in import |
| G.12 | Pi | `a_hop_into_the_same_harness_leaves_the_source_untouched` | After a hop the source file has the same bytes and time |
| G.12 | Claude Code | `a_changed_source_is_refused_before_the_destination_is_written` | After a hop into Pi the source file's bytes are equal |
| G.12 | Claude Code | `reconstructed_history_hops_to_pi_without_losing_pairs_or_source_fingerprint` | After a hop into Pi the source file is equal |
| H.1 | Pi | `the_answer_is_printed_as_text_or_json` | Prints the answer; the JSON has the text and the session id |
| H.1 | Codex, Claude Code, Pi, OpenCode, Hermes, DeepSeek | `each_harness_gets_the_prompt_intact_on_stdin_and_its_answer_is_read` | The reply has the answer's text and the session id |
| H.1 | Antigravity | `antigravity_gets_the_prompt_as_its_last_argument_and_no_stdin` | The reply has the answer's text and the conversation id |
| H.2 | Codex | `codex_command_continues_resumes_or_forks` | The id goes to the program with exec resume |
| H.2 | Claude Code | `claude_code_command_reads_the_prompt_on_stdin` | The id goes to the program as `--resume` |
| H.2 | Pi | `pi_continuation_names_the_session_file_absolutely_kept_or_not` | The id becomes the session's file, given as `--session` |
| H.2 | OpenCode | `opencode_command_names_a_model_with_its_provider_and_variant` | The id goes to the program as `--session`, here with `--fork` |
| H.3 | Claude Code | `claude_code_command_reads_the_prompt_on_stdin` | The model goes to the program as `--model`; the provider is not checked |
| H.3 | Codex | `codex_command_continues_resumes_or_forks` | The model goes to the program as `-m`; the provider is not checked |
| H.3 | OpenCode | `opencode_command_names_a_model_with_its_provider_and_variant` | The model goes to the program as `-m`; the provider is not checked |
| H.3 | Pi | `the_answer_is_printed_as_text_or_json` | A stand-in program gets `--provider` and `--model`; the provider is not checked |
| H.4 | Codex | `codex_provider_and_effort_are_toml_strings` | Passed as model_reasoning_effort; the provider is not checked |
| H.4 | Claude Code | `claude_code_command_reads_the_prompt_on_stdin` | Passed as `--effort`; the provider is not checked |
| H.4 | OpenCode | `opencode_command_names_a_model_with_its_provider_and_variant` | Passed as the model's variant; the provider is not checked |
| H.4 | Pi | `pi_command_chooses_a_model_thinking_and_no_session` | Passed as `--thinking`; the provider is not checked |
| H.5 | Claude Code | `claude_code_command_reads_the_prompt_on_stdin` | Passed as `--no-session-persistence`; the store is not looked at |
| H.5 | Codex | `codex_command_continues_resumes_or_forks` | Passed as a fork with `--ephemeral`; the store is not looked at |
| H.5 | Pi | `pi_ephemeral_continuation_forks_the_session_file_into_the_run` | The session is forked into the run's own folder |
| H.6 | Claude Code, Pi, Hermes | `no_tools_switches_of_each_harness` | Its own switches that turn every tool off are on the command line |
| H.6 | Claude Code | `claude_code_no_tools_settings_empty_the_variables_that_add_tools` | The run's settings empty the variables that add tools, and deny file tools |
| H.6 | Pi | `pi_no_tools_refuses_to_continue_a_session_made_with_tools` | A session that once gave the model a tool is refused, not continued |
| H.6 | Hermes | `hermes_no_tools_refuses_what_its_toolsets_do_not_take_away` | Plugins and request bodies that would still add a tool refuse the run |
| H.6 | OpenCode | `opencode_command_names_a_model_with_its_provider_and_variant` | The run has an agent and a configuration that deny every tool |
| H.6 | OpenCode | `opencode_no_tools_refuses_plugins_and_request_bodies` | Plugins and request bodies that would add a tool refuse the run |
| H.6 | DeepSeek | `deepseek_without_tools_disables_every_tool_plugin_of_the_profile` | The run's last patch disables every tool plugin of the composed profile |
| H.6 | DeepSeek | `deepseek_without_tools_reads_the_profile_again_with_its_patch` | A profile that still mounts a tool after the patch refuses the run |
| H.6 | Codex | `codex_without_tools_disables_every_feature_and_mcp_server` | Every tool feature and MCP server listed is switched off; apply_patch may stay |
| H.6 | Codex | `no_tools_refuses_the_arguments_that_give_tools_back` | An argument that would give a tool back is refused |
| H.7 | Codex, Antigravity | `no_tools_refusals_start_nothing` | `--no-tools` is refused with exit 2, the stand-in program not started |
| H.7 | Hermes | `hermes_no_tools_refuses_a_gateway_elsewhere` | `--no-tools` is refused with exit 2, the stand-in program not started |
| H.7 | DeepSeek | `deepseek_no_tools_refuses_a_home_that_breaks_a_line` | `--no-tools` is refused with exit 2, the stand-in program not started |
| H.7 | OpenCode | `opencode_no_tools_refuses_a_models_catalog_of_the_callers` | `--no-tools` is refused with exit 2, the stand-in program not started |
| H.8 | Claude Code | `claude_code_models_are_the_aliases_it_documents` | Prints the nine aliases Claude Code documents |
| H.8 | Codex | `codex_models_come_from_its_catalog_hidden_ones_left_out_of_the_text` | Prints the models of a recorded listing, hidden ones left out |
| H.8 | Pi, OpenCode | `pi_and_opencode_models_name_their_provider` | Prints the provider/model lines of a recorded listing |
| H.9 | Pi | `a_run_past_its_deadline_is_stopped` | After 1 s the stand-in program and its child are gone |
| H.9 | Codex | `preflights_and_the_run_share_one_deadline` | Ends at the 3 s deadline; its processes are not checked |
| H.10 | Codex | `a_harness_that_is_not_there_is_a_spawn_error` | A program that is not there is a spawn error, exit 4 |
| H.10 | Codex | `a_listing_command_that_cannot_start_is_a_spawn_error` | The error names the missing program, exit 4 |
| H.11 | Claude Code, Codex, Pi, OpenCode, Hermes, DeepSeek | `the_system_prompt_takes_the_harness_switch_or_goes_ahead_of_the_prompt` | The harness's own option, file, variable or patch is on the command, and a text it cannot carry is ahead of the prompt; the provider is not checked |
| I.1 | Claude Code | `a_launch_writes_hooks_that_run_mukade_chat_and_join_the_room` | A stand-in is launched; the start hook it was given, run, joins the room |
| I.1 | Claude Code | `the_first_hook_joins_once_and_introduces_the_member` | The start hook joins one member and gives the model its name and rules |
| I.1 | Pi | `the_pi_extension_keeps_a_session_in_the_room` | Its extension, run by Node, joins a real service's room at session start |
| I.1 | OpenCode | `the_opencode_plugin_keeps_a_session_in_the_room` | Its plugin, run by Node, joins at the first prompt, not before it |
| I.1 | Antigravity | `the_antigravity_hooks_join_the_projects_own` | The start hook that would join is in the project's hooks; it isn't run |
| I.3 | Claude Code | `a_worker_signal_reaches_its_lead_as_one_line` | Sent by the test with its member's handle, an instruction is in the room |
| I.3 | None | `two_sdk_clients_discover_manifest_replay_and_wake` | Two MCP clients, no harness: a line one sends ends the other's wait |
| I.4 | Claude Code | `a_listening_instance_goes_on_when_a_message_for_it_arrives` | Waiting at its stop hook, it goes on with a line addressed to it |
| I.4 | Pi | `the_pi_extension_keeps_a_session_in_the_room` | Its extension, run by Node, goes on with a line addressed to it |
| I.4 | OpenCode | `the_opencode_plugin_keeps_a_session_in_the_room` | Its plugin, run by Node, goes on with a line addressed to it |
| I.6 | None | `toml_keeps_comments_and_other_tables` | A TOML file like Codex's: one entry added; after disconnect the same text |
| I.6 | None | `connect_twice_changes_nothing_and_disconnect_removes_only_ours` | A JSON file with mcpServers: one entry added; disconnect takes out only that one |
| I.6 | None | `connect_adds_one_entry_and_keeps_everything_else` | A file like Claude Code's: one entry added, the rest and its order kept |
| J.1 | Codex | `the_work_of_an_unreadable_session_is_reported` | The session's folder is named, and that it holds no git repository |
| J.1 | Claude Code | `the_window_lists_reads_and_exports_through_serve` | Through serve, its session's work has a folder; branch and files are not checked |
| J.1 | None | `a_linked_worktree_is_listed_with_its_own_branch_and_changes` | A repository's worktrees have their branch and number of changed paths |
| J.1 | None | `uncommitted_paths_count_tracked_changes_and_untracked_files` | Changed and new files are counted, ignored ones are not; no names |
| J.1 | None | `the_lines_say_what_the_note_needs` | The printed lines have repository, branch, upstream and number of uncommitted paths |
| J.1 | None | `the line names branch, upstream, unpushed commits and uncommitted paths` | The window's line has branch, upstream and number of uncommitted paths |
| J.2 | Antigravity | `a_session_is_handed_to_agy_with_its_note_as_first_prompt` | `mukade handoff` prints `agy -i` with the note's path; `--run` is not tried |
| J.2 | Claude Code | `a_handoff_saves_the_edited_note_and_points_the_destination_at_it` | In the window's service the command ends with the prompt; not launched |
| J.2 | Codex, Claude Code, Antigravity | `claude_code_codex_and_antigravity_start_with_a_prompt_and_no_other_harness_does` | The command that opens each one with a prompt; nothing is started |
| K.1 | Claude Code | `the_window_lists_reads_and_exports_through_serve` | The window's service lists the session and reads its turns |
| K.1 | Claude Code | `the_real_command_line_lists_and_reads_a_session` | The window's program gets the session's row and transcript from the real mukade |
| K.1 | Claude Code | `the_transcript_draws_conversation_in_order_and_leaves_markers_out` | The transcript's rows are in order, user first |
| K.2 | Claude Code, Pi | `a_fixture_session_hops_into_every_writable_harness_and_imports` | The window's service moves a Claude Code session into Pi, with a receipt |
| K.2 | Claude Code, Pi | `an_import_and_a_hop_take_the_folder_and_model_the_window_states` | From Claude Code into Pi, listed in the folder the window states |
| K.3 | Codex, Claude Code, Pi, OpenCode, Hermes, Antigravity | `every_harness_has_the_exact_interactive_resume_argv` | The command line that opens a session, for each; no terminal is opened |
| K.3 | Claude Code | `a_session_can_be_resumed_before_it_is_listed` | The command for a session not yet listed has its id; nothing opened |
| K.3 | Claude Code | `each_terminal_gets_the_command_its_own_way` | Linux terminals get claude `--resume` with the id; nothing is opened |
| K.3 | Codex | `a_resume_script_removes_itself_then_runs_the_harness_in_its_folder` | The macOS script runs codex resume in the session's folder; not run |
| K.4 | Claude Code | `a_claude_subagent_offers_the_resume_of_its_parent` | A subagent's refused resume offers `claude --resume` with its parent's id, never `<parent>.<agentId>`; nothing is run |
| L.1 | Pi, OpenCode | `install_puts_the_build_in_the_list_and_sets_its_targets_in_one_place` | Only the chosen profiles are targets; stops at the plan |
| L.1 | Antigravity | `a_project_goes_on_an_antigravity_target` | The build is on the list for the chosen profile; not applied |
| L.1 | OpenCode | `a_real_project_is_listed_read_installed_made_stale_and_simulated` | With the real factory; stops at the plan |
| L.2 | Codex | `a_project_is_extracted_for_one_harness_into_the_folder_named` | One folder is written; not installed |
| L.3 | OpenCode, Antigravity | `uniform_umbrella_folding_triggers_above_15_skills_preserves_user_commands_and_suppresses_resolved_warnings` | 18 skills become 3, the person's command keeps its file |
| L.3 | Antigravity | `umbrella_folding_unfolds_back_to_discovery_entries_when_fleet_drops_to_15_or_fewer_skills` | Back at 15 the single skills return |
| L.4 | Codex | `codex_sync_maintains_delimited_fleet_agents_md_strips_session_hooks_and_cleans_up_on_removal` | One block in `AGENTS.md`, the person's text stays |
| L.4 | Antigravity | `non_codex_harnesses_assign_fleet_system_block_to_first_canonical_slug_and_reconcile_on_fleet_change` | The shared rules are in one plugin only |
| L.4 | Pi, Hermes, Antigravity | `pi_hermes_and_oversized_antigravity_policies_reconcile_cleanly` | The shared rules are in one plugin only |
| L.5 | Codex | `codex_sync_maintains_delimited_fleet_agents_md_strips_session_hooks_and_cleans_up_on_removal` | Two removals are planned, confirmed and done; the person's text stays |
| L.5 | Antigravity | `umbrella_folding_unfolds_back_to_discovery_entries_when_fleet_drops_to_15_or_fewer_skills` | One removal is planned, confirmed and done |
| L.6 | Claude Code | `a_new_project_is_saved_with_the_identity_it_was_asked_for_and_listed` | A stand-in agent, a stand-in factory |
| L.6 | OpenCode, Hermes | `hermes_and_opencode_run_a_change_unattended_with_nothing_of_the_folder_configuring_them_and_no_budget` | A change to a project, with a stand-in agent |
| L.7 | Claude Code | `a_cancel_before_the_project_is_saved_stops_the_agent_and_leaves_the_file` | A stand-in agent is stopped, the file is equal |
| L.8 | Claude Code | `claude_code_answers_the_prepared_prompt_from_a_file_with_no_tool_and_nothing_that_could_ask` | Only the arguments of the command |
| L.8 | Codex | `codexs_last_message_is_its_answer` | A recorded answer is read |

</details>

The tests of the other cases:

| Case | Harness in the test | Test |
|---|---|---|
| 1.4b | Codex, Claude Code | `unsupported_shims_are_refused_before_saving_any_profile` |
| 1.4b, 1.V | All four | `a_chosen_program_must_exist_and_its_profile_is_turned_off_after_it_is_uninstalled` |
| 1.6, 1.7 | Claude Code | `finds_multiple_path_copies_shadowing_bundled_and_portables` |
| 1.8, 1.9 | Codex | `portable_on_path_is_never_a_system_copy_and_recovery_initializes_it` |
| 1.11 | Pi | `changed_files_are_detected_and_repaired_without_touching_other_profiles` |
| 1.U | None | `a saved Windows profile is the one found again, and is shown without its prefix` |
| 1.V | Pi | `a_profile_whose_folder_is_away_is_turned_off_without_losing_its_plugins` |
| 1.I, 1.J, 1.K, 4.Q | Claude Code | `an_update_of_one_claude_profile_never_changes_what_another_runs` |
| 1.X, 4.P | Pi | `a_copy_left_by_an_earlier_row_or_folder_is_adopted_and_never_doubled` |
| 1.Y, 4.A, 4.P | Claude Code | `an_adopted_claude_copy_stays_off_is_updated_comes_back_on_failure_and_follows_a_moved_profile` |
| 2.1 to 2.4 | All four | `same_harness_different_windows_profile` |
| 2.3 | None | `windows_argv_preserves_quoted_paths`, compiled for Windows only: Verify does not run it |
| 2.5 | None | `unrelated_program_working_under_the_profile_blocks_maintenance` |
| 2.9 | Pi | `node_does_not_own_pi_just_because_of_a_filename_or_an_argument` |
| 2.U | Codex | `a_system_program_in_use_with_another_profile_is_not_replaced` |
| 3.E | Pi | `a_tray_request_needs_both_settings_at_the_time_of_the_write` |
| 3.G | None | `continuous_watcher_fingerprint_detects_local_harness_and_project_changes_and_ignores_locks` |
| 3.H | None | `only_a_quoted_executable_and_the_background_flag` |
| 4.2, 4.2b, 4.3 | Codex | `moved_portable_runs_before_rescan_and_refuses_deleting_unrelated_files`, `launches_started_together_after_a_move_all_run`, `old_launcher_move_keeps_repair_visible_and_retires_the_missing_location` |
| 4.6, 4.7 | Codex | `portable_move_rebases_internal_paths_and_preserves_outside_projects` |
| 4.6, 4.7 | OpenCode | `opencode_v2_moves_only_internal_projects_and_keeps_forward_slashes` |
| 4.8, 4.9 | Pi, OpenCode | `legacy_portables_keep_their_receipts_across_save_scan_and_upgrade` |
| 4.A | Codex, Claude Code | `an_unowned_native_copy_can_be_adopted_on_codex_then_claude_without_replacing_the_row` |
| 4.A | Pi | `a_second_adoption_preserves_the_original_profile_and_row` |
| 6.1 | None | `import_reviews_the_exact_list_and_its_instructions_without_taking_control_of_profiles` |
| U.4 | Codex | `portable_launcher_updates_rolls_back_and_rejects_a_broken_build` |

## Open points

1. **Claude Code, what an update deletes (to find out, P1 if it does).** Mukade updates a plugin with `claude plugin
   uninstall` and `install`. The [documentation](https://code.claude.com/docs/en/plugins/cli-reference) says that
   uninstalling a plugin also deletes its options, its secrets and its data folder, and that removing its marketplace does
   the same. CL.9 is the case. `claude plugin update` is the correction to try, after it has been run on a test profile.
2. **The cases to confirm**, on 0.1.10. 1.J and CL.8 go first: every Claude Code profile that already has a plugin takes that
   path at its first update. Then 1.I and 4.Q on Claude Code.
3. **2.9, one refusal (P3).** With an unrelated `pi.exe` running, the preview of Reset answered "Cannot check running
   harnesses" in its one run on `dev-d3a79bc`: the list of processes of Windows could not be read. Nothing was changed. The
   case is to be repeated with no other test running.
4. **Pi, spelling of the data folder (P3).** The same data folder written with `/` in place of `\` registers the copy again:
   one more operation, and still one copy.
5. **Empty program file (P3).** An empty `.exe` is accepted when the harness is saved, by choice. The check that follows
   says that it cannot be run.
6. **Antigravity, isolation of profiles (to find out).** Mukade chooses the profile of a plugin with `USERPROFILE` and
   `HOME`. On Windows agy 1.5.19 ignored both for its conversations. AG.7 says whether a plugin of a second profile
   reaches the person's own.
7. **One replacement, then the same copy again (P2, to find out).** On `dev-644dd6a` one copy was replaced on Antigravity
   with Review replacement. Its sync ended in 5 s, "1 change applied and checked", and the copy was managed. Yet "Last
   sync" kept the day before, and the page stayed on "Applying 1 change…" with its controls off for three minutes, until
   the window was closed. The next check offered the copy again, 0.0.3 → 0.0.3, "The build changed", though its `.mp` had
   not changed for eleven days. Fifteen changes applied together left a check with no operations. The case is E.9 after a
   single replacement.
8. **A sync at start of 782 s (to find out).** On the same data folder, the other checks took 101 to 158 s. In that run
   `inventory.json` was written after 5 minutes and the check ended 8 minutes later. Eleven minutes in, `mukade.exe` had
   no child process and no connection, and used little processor. The cause of the wait is not known.
9. **I.1, DeepSeek.** The launch command from Chat has no profile. The CLI exits with `--profile <name> is required`.
   Retest without adding arguments before trying the headless profile.
10. **I.1, Hermes.** On a fresh profile, a dependency warning from stderr was appended to the enabled plugin list
    on stdout. Mukade refused the combined text. Retest first activation and repeat trust separately from chat with
    the plugin already enabled.

Not run: the vendors' native installers, which change the user's `PATH`; a test folder without spaces; the move between two
drives (4.14); a second hour in 3.Dc.

## Corrections after 0.1.9

| ID | Severity | Cause | Commit | On `dev-d3a79bc` |
|---|---|---|---|---|
| 1.I, 4.Q | P1 | Claude Code reads a plugin from the folder of its marketplace at each start, and all the profiles of a data folder had the same one. The model of a profile left out of an update received the new version, while its files and Mukade's list said the old one | `2dc4049` | Failed there. Corrected later |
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

## Scripts

The first rows are in [`tests/live/windows-lab`](../../tests/live/windows-lab/README.md) (`strumenti-2`), with the plugins they install. They
run from a copy outside the repository, which its README says how to prepare. A harness is named `codex`, `claude_code`, `pi`
or `opencode`. `PROGRAMMA` is the folder of the build under test. Windows open on a separate, invisible desktop
(`nascosta.py`). The tray cases need the desktop in use. The repeatable Windows VM playbooks in
[`tests/live/windows-lab/accounts/`](../../tests/live/windows-lab/accounts/README.md) extend automation to all seven CLI
harnesses (`setup.ps1`, `test.ps1` with `-Plugins`, `-Connector`, or session/WebView2 probes, taking `-MukadeDir` for a
`dev-<commit>` pre-release).

| Cases | Script |
|---|---|
| A.1, A.4, A.5, A.9, B.2, B.5, E.2, E.7 to E.10, 1.4b to 1.11 | `s1.py npm`, `s1.py invalidi`, `s1.py nativo`, `s1.py portabili` |
| B.3, C.2, E.1, 1.Vb, 2.U | `s1_vuoto.py <harness>` |
| 1.I | `isolamento.py <harness>` |
| 1.J, CL.8, CL.9 | `condivisa.py`, never run |
| D.7, 1.V | `cartella_assente.py` |
| 1.X, 4.Q | `tolta_rimessa.py <harness>`, `tolta_rimessa.py copiato <harness>` |
| E.13, 1.Y | `spenta.py <harness>` |
| 2.1, 2.2, 2.11, 2.12 | `s2.py npm <harness>`, `s2.py portabile <harness>` |
| 2.3 to 2.10 | `s2.py limiti` |
| C.1, C.7, C.8, E.17, 2.C | `s2_reset.py <harness>`, `s4_clean.py <version> <harness>` |
| 3.A to 3.F | `caso.py`, `tick.py` |
| C.3, 4.2 to 4.13 | `s4_giro.py a`, `b`, `c` and `d`; `s4_extra.py gemelli`, `riuso`, `secchi` and `doppia` |
| 4.A, 4.R | `s4_extra.py adozione`, `s4_extra.py ritorno` |
| 4.P | `profilo_spostato.py <harness>` |
| E.26, 5.1 to 5.5 | `concorrenza.py` and one of `insieme`, `due_cartelle`, `revisione`, `interrotto`, `adottato` |
| G.1 to G.5 | [`tests/live/run.mjs`](../live-tests.md) |
| H.6 | [`tests/live/no_tools.mjs`](../live-tests.md#no-tools) |
| I.1 to I.5 | [`tests/live/chat_member.py`](../live-tests.md#on-windows) |
| A.1, B.1; A.2 and A.3 for those with a terminal session (not Claude Code and DeepSeek); E.2, E.9, E.10 and L.5 on the disk, with no model | [`tests/live/lifecycle.py`](../live-tests.md#cross-application-lifecycle) |
| B.7, B.8; L.7 with OpenCode | [`tests/live/desktop.mjs`](../live-tests.md#on-windows), with `--opencode <program>` for group L |
| E.1, E.2, E.4 to E.28; L.1, L.2, L.5, L.9 | [`tests/live/windows-lab/accounts/plugin-playbook.mjs`](../../tests/live/windows-lab/accounts/PLAYBOOK.md) (`test.ps1 -Plugins`) and `project-window.mjs` ([`MP-WINDOWS.md`](../../tests/live/windows-lab/accounts/MP-WINDOWS.md)) |
| A.6, A.8, F.1, F.2, H.1, H.2, H.6, H.11 | [`tests/live/windows-lab/accounts/connector.mjs`](../../tests/live/windows-lab/accounts/CONNECTOR-WINDOWS.md), `harness-connector.mjs`, `connector-start.mjs`, `local-model.ps1` (`test.ps1 -Connector`) |
| F.1, F.2, G.1, G.2, G.4, G.5, K.1 | [`tests/live/windows-lab/accounts/test.ps1`](../../tests/live/windows-lab/accounts/README.md), `matrix.mjs`, `desktop.mjs`, `copilot.mjs` |

[Codex reasoning]: codex-encrypted-reasoning-live.md
[Pi sessions]: pi-session-and-reasoning-verification.md
[Windows, November]: windows-2026-11-12.md
[agy chat]: 2026-11-29-agy-chat-live.md
[agy store]: 2026-11-29-agy-writer-question.md
[agy writer]: 2026-11-29-agy-writer-live.md
[ask]: ask-and-models-live.md
[chat]: 2026-11-12-chat-live.md
[December chat]: #chat-on-windows-20-december-2026
[cross-application]: 2026-12-10-cross-application.md
[dsh writer]: 2026-11-12-dsh-writer-live.md
[forks]: 2026-11-12-fork-link-live.md
[hermes writer]: 2026-11-12-hermes-writer-live.md
[hosted chats]: 2026-11-21-hosted-chats-live.md
[lifecycle]: harness-support.md
[listing]: listing-coverage-2026-11-08.md
[live hops]: live-hops-and-provider-reasoning.md
[live runner]: 2026-11-28-live-runner.md
[native compaction]: native-compaction-live.md
[no tools]: no-tools-live.md
[system prompt]: system-prompt-live.md
[opencode]: ../harnesses/opencode.md
[reasoning]: 2026-11-02-opaque-reasoning.md
[summary]: source-model-summary-live.md
[windows checklist]: https://github.com/acaprino/mukade/blob/70f1e2617dc1558499f4af7f5f326f82e3c06ee6/docs/verification/windows-checklist.md
