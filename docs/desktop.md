# mukade desktop

The Tauri 2 window that browses every installation's sessions, reads them, hops them to another
harness, exports and imports interchange documents, resumes them in a terminal, and runs the chat
rooms. Specification: [`superpowers/specs/2026-11-12-desktop-design.md`](superpowers/specs/2026-11-12-desktop-design.md).

## Run and build

**Download (Windows x64):** `Mukade-<version>-windows-x64.zip` from the
[releases](https://github.com/acaprino/mukade/releases) holds `mukade-ui.exe` and the command lines (`mukade.exe`, `mukade-chat.exe`, `vago.exe`). Extract it
to a plain local folder outside any git checkout and OneDrive, then run `mukade-ui.exe`; its data,
the portable copies Scan folder registers included (`portables.json`), goes to `mukade-data` beside it. The programs are not signed: SmartScreen may ask once.

**From source:**

```bash
npm ci
```

```bash
npm run desktop
```

`npm run desktop` opens the window with live reload. `npm run desktop:build` builds a debug binary
(`target/debug/mukade-ui`, no installer). `npm run dev` serves the same page in a browser with
made-up sessions (`apps/desktop/src/mock.ts`): every view can be seen without stores.

The portable package: `build-release.bat` (Windows) runs `.github\scripts\build.mjs` with
`.github\release.json`. It installs the locked frontend dependencies with `npm ci` and assembles
the four programs (`mukade-ui.exe`, `mukade.exe`, `mukade-chat.exe`, `vago.exe`) in a staging folder. It puts the finished package in `release\` and the installer in
`release\installer\` when Inno Setup 6 is installed. A failed build leaves the previous package in
place. Local builds preserve `mukade-data` in `release\`. Cargo keeps its cache in `target\`.

The batch file also installs the four programs into `D:\Software\Mukade` by default. It waits for programs
running from that folder to exit and preserves the installation's `mukade-data`. Use `--no-install`
to stop at the portable package, `--target <folder>` to install elsewhere, or `--jobs N` to set the
number of parallel Rust jobs.

`build-release.sh` builds `release/` only. Chat refuses a data folder inside the clone: use the
installed copy, or set `MUKADE_DATA_DIR` for every new process
([how](usage/chat.md)). The app needs the WebView2 runtime (part of
Windows 11).

**The window and the command lines.** `mukade-ui` links nothing of Mukade. It starts the `mukade` beside it
once, as [`mukade serve`](usage/automation.md#mukade-serve), and every command of the page that reads a store, writes a
session, asks a harness or opens a terminal is a request to that process, its answer JSON. What talks to the chat
service (the requests named `chat_…`) goes the same way to the `mukade-chat` beside it, started as
`mukade-chat --serve` by the first of them; `MUKADE_CHAT_CLI` names another one, as `MUKADE_CLI` names another
`mukade`. The copies of the harnesses on the Harnesses page come from `vago`, run once per question
(`vago list`, `describe`, `scan`, `forget`, with `--json`; `apps/desktop/src-tauri/src/vago.rs`); `VAGO_CLI` names another one. The window keeps only its own: the command line it was
started with, the native dialogs, the hop or import it waits for, and quitting. One process for the
window's life: it keeps the installations it listed and the session the reader has open, and answers
several requests at once, so the chat is polled while a hop writes. It starts with the window, which
waits for its first line before the page reads anything. When it ends, the requests that wait
are answered with why, and the next request starts it again. A hop or an import is the command line's
write: the window waits for it before it closes, and if the window is gone the command line finishes it
before it exits. When `mukade` is missing, is of another release or ends at once, the view gives its place
to one note that says why, with «Retry», and nothing is read (the Harnesses page says it above the copies `vago`
still lists, since that is a program of its own); each command still answers with the same
reason. Put the four programs of the release in one folder again. In development `MUKADE_CLI` names another `mukade` (one built from the
same sources); `npm run desktop` builds `target/debug/mukade` first, beside `target/debug/mukade-ui`.

Command line: `--turns N` (the turns a transcript opens with; `0` all; default 50) and
`--scan <dir>` (any number of times: folders scanned for installations at start).

On Linux the build needs WebKitGTK 4.1 and GTK 3 development packages (`libwebkit2gtk-4.1-dev`,
`libgtk-3-dev`).

## Tests

| what | command |
|---|---|
| Rust, the window: the client of `mukade serve` (a request, an error answer, several at once, a process that ends and starts again, another protocol, a missing `mukade`), every command held to an operation of the real command line with its arguments, a session listed and read through it, the hop or import it waits for; the real `vago`'s `list`, `describe` and `scan` answer with the keys of the fixtures the page's tests read (`apps/desktop/tests/fixtures`) | `cargo build -p mukade --bin mukade -p vago --bin vago`, then `cargo test -p mukade-desktop` |
| Rust, the command line's side: listing, transcript and raw pages on fixture stores, export, a real hop into every writable harness and an import, the receipt, chat replies, terminal commands, the protocol (`tests/serve.rs` runs the binary) | `cargo test -p mukade serve` and `cargo test -p mukade --test serve` |
| No harness branch outside its adapter (the desktop crate included) | `cargo test --test architecture` |
| The released `mukade`, built without the chat: `chat`, `endpoints`, `ask remote` and `models remote` handed whole to the program beside it (arguments, input, exit code), and the refusal when it is missing (Linux and macOS only); `mukade serve` as the window talks to it, the same protocol suite on the program that is released | `cargo test -p mukade --no-default-features --test forward --test serve` (in Verify, before the build of the whole `mukade`, so that the artifact is the whole one) |
| `mukade-chat` as a program: an operation alone is `chat <operation>`, what `mukade` hands over is taken whole, `--serve` answers the chat and leaves no defunct service after a stop, `--identity` and `--version` name it, and the hooks a launch writes run `mukade-chat` and join the room | `cargo test -p mukade-chat` |
| The harness finder: `vago-core`'s catalog, discovery and portable markers, and `vago` as a program (`list`, `describe`, `scan`, `forget`, `versions`, `--identity`) on fixtures, without network | `cargo test -p vago-core -p vago` (in Verify) |
| TypeScript: tree and collapse, search, folders, marks, keys, transcript rows into entries, chat ledger, receipt commands, the lines of Work on disk, the finder's versions, feed errors, words, filter and groups, the real `vago`'s answers read as the page reads them, and the finder's state (a late answer dropped, a copy gone unselected, a scan's skipped markers, a check's words), the times in the app's locale | `npm test` |
| Imago's design rules (the pins, the icons, the agent files, the names the package removed, the parts the shell draws) | `npx imago-check` (in Verify) |
| Sigrid's design rules on the screens, with `own-class`: no class, style or stylesheet of the app's own, no literal colour, size or space | `npx --no sigrid-check apps/desktop/src` (in Verify) |

## The window

| view | what it shows |
|---|---|
| Sidebar (Sessions) | the installations (the seven standard stores, then the ones a scan found, `Found by scan`; `error` when a store cannot be read, the reason is its hint) and the folders of the one chosen (All, every folder with its count, Unknown). Chat has the rooms in the same place, with a filter; Harnesses has none |
| Sessions | the tree (Sigrid's `Tree`, only the rows in sight are drawn): subagents (`agent Explore`) and forks under their parent, newest first; `live`, `archived`, `unreadable`, and `hosted` for a chat ChatGPT hosts (below); Space or Left and Right fold a parent, Enter opens its transcript, `j` and `k` move; the filter above it keeps a matching parent's children |
| Details (inspector) | harness, id, kind, parent (`not listed`), children `3 (2 subagents, 1 fork)`, folder, updated, archived, live, path, store and engine for a scanned installation; the lineage (a small tree); Open transcript, Hop, Export, Save as…, Resume. A session with a folder also has [Work on disk](#work-on-disk-and-start-in), and Start in… when it cannot be read. Docked from 1000 px, a drawer under it; `d` shows or hides it |
| Reader | beside the sessions list in a split the person resizes (arrows, drag, a double press puts it back; kept under `mukade.split.sessions`), the conversation in native order, opening at its end: user, assistant, reasoning, tool calls and results (behind a row each), compactions; the last N turns or all; the Raw tab shows one entry's native records. Only the entries in sight are drawn. A live session is read again when its file changes (looked at every 3 s); the reader keeps its place unless it was at the end |
| Hop | destination, compaction (none, portable, summary with its intent, model and turns kept whole, native with the destination model's context window), subagents carry or leave, all branches (where the source keeps them), reasoning, destination shell (default: the destination's own), prompt, and under More options the folder the session is filed under (a full path), the destination's model, provider and version (each field names the command line's option a refusal asks for: `--cwd`, `--model`, `--model-provider`, `--dest-version`), unfinished turns keep or drop, and without tools; the plan before anything is written |
| Receipt | new id, location, manifest path (saved under `mukade-data/manifests/`), interactive and headless resume with Copy, subagents written and whether each is linked, losses, the destination's reply; a warning when the hop registry knows the same unchanged session was already written there (a second copy), or could not record the write; Show in sessions, Resume in terminal. The stores are read again as the receipt appears, so the counts include the new session whichever button closes it. A failed hop or import has Try again, back to its form with its choices |
| Import | a document (typed or chosen), the installation, an optional prompt, and under More options the folder, the destination's model, provider and version, as in Hop; ends in the receipt |
| Chat | through the running chat service, polled every 3 s ([design](superpowers/specs/2026-11-16-desktop-chat-redesign-design.md), layer A). Rooms with a filter, New room, Close (at once, with Undo in the notice), Reopen, Delete (asks first, with the service's summary), Stop the service (asks first). The room in two views of the same events, a `ToggleGroup`: Feed (a conversation: a message with its recipients and the state of each instruction, any other event as a line) and Graph (the members present then, around everyone, a line per pair and kind with its count, the selected event's lines in the accent and a key under the canvas; a slider with play, previous and next to step and play the room back). The Lanes view of the first design was tried on Sigrid's `GraphCanvas` with places given by the app and dropped: at the size that fits a room its names are too small to read. One filter for both: text, kinds, members. Members with role and state (`left`, or the last command: nothing is invented), their details, Mention, Show session; the instructions leads gave workers, waiting, blocked or done. To write, the window joins as a member of its own, peer or lead, marked as the host's: what it sends reaches the agents as the user's; Enter sends, Shift+Enter is a new line, and the recipients are the composer's To menu (from the message's @names, or the members checked). Its handle is kept per room across restarts, recovered with Rejoin when the service calls it stale; the draft is kept per room. Start and Stop the service (a service started before an update says it is another version, with Stop beside it; a start that finds the service's port taken by another program offers Start on a new port); Launch agent runs `mukade-chat chat launch` (what `mukade chat launch` hands over) in a new terminal, in the folder chosen (a folder is required; one that is not a folder is refused), the equivalent command shown first |
| Search | `ctrl+shift+F` or Search everything: rooms and members by name, messages by text (the 20 most recent open rooms first), sessions of every installation by title, id or folder; a result opens its room, member, event or session |
| Plugin Synthesis | [Create and harmonize plugins](usage/projects.md), inspect inputs and decisions, rebuild or export a project. |
| Plugins | [Manage the plugin list](usage/plugins.md), check sources, choose profiles and review or schedule updates. |
| Harnesses | the third tab (`m`): each harness with the binary the window runs and where it was found (a variable, `PATH`, the catalog's location), its version, its standard store and session count, and its other installations (including Vago portable folders recognized via `vago-portable.json`). Scan this computer reads your home, then every top-level folder of every drive (the system's own left out), one at a time through `mukade::detect` (8 levels, 100,000 folders each at most), with progress and Stop; what it finds outside the standard stores is kept. Scan folder is kept too; Forget folder drops a folder at once, and the notice's Undo keeps it again. A binary a variable names that is not there is `no such file`, not `configured`; a harness with no binary Mukade can run but with copies the finder knows says `not on PATH`, not `not found`, and that Mukade runs none of them. Under a harness's facts, **Copies on this computer** lists what `vago list` finds of its program: system copies by install method and portable copies, each with its version, the size of its home and its state (active, shadowed, broken, missing), the one Mukade runs marked **Mukade runs this** (a binary on `PATH` that is a link is matched by the file it leads to, as the finder names it); a home a program left behind is listed as **Home only**. A card whose copy needs attention (broken, missing, moved, left locked, an unreadable marker, homes that disagree) says **Attention**. The copies of a harness without a card (a marker that names none, or a folder gone before its harness was known) are in a card of their own, **Other portable copies**; when `mukade` cannot be used, or its list of binaries fails, the page says so above cards built from the finder's copies alone. The filter of the page (`ctrl+f`) keeps the harnesses and copies whose harness, name, method, state, version or paths hold its words. A copy opens its details in the inspector (`vago describe`: the summary, the home and its entries with their sizes, the login, co-tenants and services, what stays outside the home, and the warnings of a moved folder or an unreadable marker). Check for updates (`u`) reads each harness's release feed (`vago list --check-updates`), names the job in the status row while it runs, and marks the cards whose binary (the one Mukade runs) is behind; a feed that could not be read is said on its card with the time of the check, what it answered behind a disclosure. Scan folder and Scan this computer also register with `vago scan` the portable copies they found (Scan folder its whole folder too), into `mukade-data/portables.json`, or `MUKADE_DATA_DIR`'s (the list an earlier release kept in `%LOCALAPPDATA%\Vago` is carried over once), and a damaged or newer marker the scan skipped is said; a portable copy whose folder is gone offers **Forget copy** in its details (`vago forget`). Settings › About names the `vago` that answers, its version and its path. Any legacy sandboxes recorded in `mukade-data/sandboxes.json` are migrated once into the window's kept scan folders so they stay listed and remain hop destinations; a file the window cannot read is said once, not at every start. The page is a grid of cards, one for each harness, with the more installations in a list under it |
| In rooms | under a session's details, the rooms where a member is bound to it; each opens the room at that member |

Resume opens a new terminal window in the session's folder with the store's variables: Windows
Terminal when installed and no variable is needed, else a new console window; Terminal.app on
macOS; `$TERMINAL` or `x-terminal-emulator` on Linux. A harness with no terminal UI (DeepSeek
Harness) shows its headless command with a copy button instead.

The window refuses to close while a hop or import runs, and asks first. Settings are not a view: the palette's command opens a dialog with Appearance (the theme is the palette's; Glass is a switch, only in a window of its own) and About.

## Work on disk and Start in…

A session can have a folder and no readable conversation: a thread Codex still has a row for whose rollout
is gone, or a chat the Codex desktop app hosts on ChatGPT whose project has a local folder. The window
shows the work such a session left and starts another harness on it.
Decision: [ADR-0005](adr/ADR-0005-hosted-chats-read-locally.md) (Proposed). Codex side:
[Chats hosted by ChatGPT](harnesses/codex.md#chats-hosted-by-chatgpt).

**The chip `hosted`.** A session whose reason starts with `hosted by ChatGPT` shows a neutral `hosted`
chip in the list, with the reason as its tooltip, in place of the red `unreadable`. The detail panel shows a
neutral note, `Hosted by ChatGPT: the conversation is not on this machine; the work it left is in its
folder`, where another unreadable session shows the red `Cannot be read: …`. Open transcript, Hop, Export, Save as… and Resume stay disabled, as for any
session that cannot be read. Its conversation is not read, and the text is not in this version at all.

**Work on disk.** Any session with a folder has a "Work on disk" section in its detail panel: the folder's
path and one row for each repository in it (the folder itself, the repository that holds it when it is a
subfolder, or else each direct child that is a git repository, the first 20 with a note when there are
more). It is the same read as [`mukade work`](usage/work-and-handoff.md#mukade-work) and runs the same git commands,
none of which changes a repository or fetches. A row is `<branch> · <upstream> · <state>`, with `no
upstream` when there is none and a state of `clean`, `N commits on no remote`, `N ahead` or
`N uncommitted`. A repository is marked `at risk` when it has uncommitted paths or commits on no remote:
that is the work that exists only in this folder. Other worktrees and branches that hold such work are
listed under it, a repository git refuses shows what git said, and a worktree git cannot read shows what
git said as a note row. What it says about a remote is as of
the last fetch.

- The read starts 200 ms after a row is selected and is dropped when the selection has moved on, so
  moving down the list does not run git on every row.
- The result is kept for 60 seconds for each folder, for at most 20 folders (the oldest goes first).
  Sessions that share a folder read it once, and a folder kept is drawn at once with no `Reading…` and no
  call. A commit made meanwhile shows after 60 seconds, when you select another row and come back.

**Start in….** For a session that cannot be read and has a folder, `Start in…` (key `s`) is the primary
button. It opens a dialog with the destination (every installation of Claude Code and Codex CLI the
window knows, the session's own included) and the note, composed from the same template as
[`mukade handoff`](usage/work-and-handoff.md#mukade-handoff) (`handoff-prompts/continue.md` beside the executable) and
editable before anything happens. A session with no folder is not offered `Start in…` at all.

`Start` (ctrl+⏎) saves the note you edited as `mukade-data/handoffs/<harness>-<id>-<time>-<tag>.md`, a
file of its own for each handoff and never in the project folder, and opens the destination's command in
a new terminal in the session's folder, with the store variables of the chosen installation, the same way
Resume opens one. The command carries one first prompt, `Read <path> and continue from it.`, that points
at the note. The status line then reads `Started <label> in <folder>; note saved to <path>`. A refusal
or a failure (the folder is gone, no data folder, the terminal did not start) stays in the dialog and
Start can be tried again.

Not verified: nothing of this was run on a Windows build, and that the one-line prompt reaches the harness
whole through Windows Terminal is not seen yet. The owner's live check settles both.

## Look and desktop behaviour

Mukade has the one look of the suite: Imago's shell (`AppWindow`, in `src/screens/mukade.tsx`) on Sigrid's parts, in the accent of its
hue. There is no look of its own to choose and no stylesheet, class or style of the app's: the light, dark and the system's look are the
palette's (`ctrl+k`), the title bar has the switch for them, and Glass is a command of the palette too (and a switch in Settings), where
the window is its own. The title bar contains the views (Sessions, Chat, Harnesses), the command palette and window controls. Sessions
has a collapsible sidebar (installations and folders) and an inspector (the session's details); Chat has the rooms and the members; Harnesses
has neither. Below 1000 px the inspector opens over the list, below 850 px the sidebar becomes a rail, and below 620 px the title bar opens
the sidebar. The window is imago-shell's plugin (`main.rs`: `plugin`, `open_main`, `on_run_event`): it uses the saved theme and glass for
the first frame, restores the last window position, supports Snap Layouts on the maximize button and recovers from a lost WebView2. The
browser preview uses opaque surfaces.

| surface | state | how |
|---|---|---|
| Open, save, folder | OS dialogs | `tauri-plugin-dialog`, from the backend |
| Hop, import, receipt, export, keys, settings, search, confirmations | Sigrid's `Dialog` and `ConfirmDialog` inside the main window | they open under the title bar; long content scrolls and the actions stay in reach at the minimum window size |
| Window close | refused while a hop or import runs, with a confirmation | `CloseRequested` in `main.rs`; covers the title bar's close button and Alt+F4; a window that cannot be built again ends the program at once, and `mukade serve` finishes the write when its input ends |
| F5, ctrl+R | do nothing (the guard refuses the browser's reload) | a page reload would drop the window's state mid-hop; `r` reads the stores again |
| ctrl+P, ctrl+S, ctrl+O, ctrl+U, ctrl+J, and devtools in a release build | do nothing | page commands a desktop window does not have; zoom (ctrl +/−) stays |
| Context menu | the WebView's only where text is edited or selected | the page menu (Back, Reload, Print) has no meaning here |
| Overscroll | no rubber-band on the window; each pane keeps its own scroll | `overscroll-behavior` |
| Selection | the chrome is not selectable; the reader, the details, code and fields are | `user-select` |
| A `.json` dropped on the window | opens Import with it | the WebView's drop event |
| Startup | no white flash | the window is hidden until the page has drawn, with the ground of the theme it had (`imago-shell`) |
| Reload interface (Alt+Space) | refused while a hop or import writes | `before_reload` in `main.rs`; a reload after the page was lost does not wait |

Still to try on Windows and macOS: the drop, the close confirmation and the terminal opened by
Resume.

Verify on `develop` runs no browser and starts no window: one Linux job runs the checks of the table above
(and keeps the `mukade` it built as the artifact `mukade-Linux`), and one Windows job runs `cargo clippy` on the
code only Windows compiles, the small `mukade` of the release (`--no-default-features`) included.

Hop and Import retain the active operation and its receipt in the native process until the result is
dismissed. A write whose outcome is unknown is dismissed only once the person says they checked its destination; until then, Hop and
Import open that write again instead of a new form (the native process would answer a new write with it). If the WebView reloads, the replacement page reconnects to that operation. Closing the
whole application ends the lifetime of this in-memory record.

## Keys

Every key of the window is a command of Sigrid's registry (`src/keys.ts` is the table, `src/screens/commands.tsx` declares it with
`useCommand`). The palette, the foot's key list and the Keys dialog (`?`) come from it; the shell adds `ctrl+k`, `ctrl+f` and `F6`.

| key | command |
|---|---|
| `ctrl+k` | the palette (every command by name; light, dark, the system's look and Glass; Go to the views; Settings) |
| `ctrl+f` | the search of the view: the sessions filter; in the chat the messages filter; on Harnesses the filter of the cards and copies |
| `ctrl+shift+f` | search rooms, members, messages and sessions |
| `c` · `m` · `ctrl+,` | chat ↔ sessions · harnesses ↔ sessions · settings |
| `o` · `i` · `r` | scan a folder · import · reload the stores (on Harnesses, the binaries and the copies too) |
| `u` · `d` | on Harnesses: check for updates · show or hide the details of the copy |
| `h` · `e` · `shift+R` · `s` · `d` | with a session selected: hop · export · resume · start another harness in its folder (Start in…) · show or hide the details |
| `t` · `g` · `shift+G` · `j` `k` | with the reader open: last N turns ↔ all · top · bottom · scroll |
| `1` `2` · `j` `k` · `n` · `l` | in the chat: feed, graph · the event before and after · new room · launch an agent (in an open room) |
| `esc` | the top layer; else leave a field, then close an inspector that covers the page, then close the reader (Raw, then Conversation, then the list, which takes the focus) |
| `F6` / `shift+F6` | next / previous region (sidebar, content, inspector) |
| `?` | the keys |

Commands with no key, in the palette and on their buttons: Open transcript, Export as…, Play the room back, Show or hide the members, Start
the chat service, Stop the chat service.

The focused list, the reader or a control owns these, not the registry:

| key | does |
|---|---|
| `↑` `↓`, `j` `k` | move in the sessions tree (the details follow) |
| `Home` `End`, `PgUp` `PgDn` | first, last, a page, in the tree and the reader |
| `⏎` | open the transcript of the selected session |
| `space` | fold the selected parent |
| `⏎` in the composer | send (`shift+⏎` is a new line) |

Single letters do nothing while a text field has the focus, and no command runs while a dialog or the palette is open.

Dropped with this move, and what replaces them: `/` (use `ctrl+f`); `F5` and `ctrl+R` (the browser's reload, which the desktop
guard refuses: `r` reads the stores again); `←` `→` between columns (`F6`, `shift+F6` and `Tab`); the chat's Lanes view and its key `2`
(the feed is `1` and the graph `2`); the Look and the Settings view (the look is the suite's one, and Settings are a dialog).

## Where it differs from the specification

- The window is Imago's one frame (`AppWindow`): title bar with the mark and the view tabs, status row (last result, the job, the counts at
  its end), sidebar, content, inspector, action bar, footer with the keys that work now. The Sessions view holds the list and, beside it,
  the reader in a `SplitPane`; the inspector docked from 1000 up holds the selected session's details. Under 1000 the inspector is a drawer (its
  header has a close button, and Escape closes it); where the list and the reader do not fit, one is shown at a time and the reader has a
  way back. The split's width is kept per machine (`mukade.split.sessions`); the sidebar's collapse is the shell's (`mukade.sidebar`).
- The chat takes the regions: the rooms in the sidebar, the room in the content (its header, filters, replay, feed or graph, composer), the
  members and the instructions in the inspector. Under 1000 the members are a drawer opened from the room's Members button or from a member
  of the graph. While the service is not running the chat has no sidebar and no inspector and offers to start it.
- Results and state: the result of something the person did (exported, scan done, closed a room, launched) is a notice at
  the bottom (an error says "Error" and stays until dismissed) and also the status row's text until the next one; a result the page already
  shows in place (a hop or an import in its receipt or failure, the composer after joining, the form after leaving) and a state (ready,
  turns shown, a live session read again) are the status row's text only, so that no notice covers the dialog or the composer; a running
  job is the status row's «Working». Dates and times are in the locale of the app's language, on a 24-hour clock.
- The action bar (Scan folder, Import, Reload, Search everything) is the same in every view; where the sidebar is a drawer it folds into
  one Actions menu, and the chat's filters into a Filter row, so that the room's events keep the height. What can be taken back is
  done at once and its notice has Undo (Close room, Forget folder); what cannot is asked first (Delete room, Stop the
  service, a hop, closing the window while one runs).
- `tab` keeps moving the focus between controls, as every window does; `F6` and `shift+F6` move between the regions.
- The plan in the hop dialog is drawn from the chosen options; the library has no dry run that
  states what a write would lose, so the losses are the receipt's.
- `folders` is computed in the window from the listing rather than by a command of its own.
- Installations are keyed `<harness>` (standard) or `<harness>@<store>` (scanned). The window keeps
  the folders scanned so far and passes them on every reload; each listing runs one at a time.
