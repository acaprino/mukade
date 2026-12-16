# Copies of the harnesses (`vago`)

`vago.exe`, beside `mukade.exe` in the release, finds every copy of a harness on this computer: the system ones, by
how they were installed, and the portable ones, folders with a `vago-portable.json` marker. It was its own program,
Vago, until 0.1.7; its commands and JSON schemas are the same, and its version is now Mukade's. The desktop app's
Harnesses page runs it for **Copies on this computer**, a copy's details, **Check for updates** and **Scan folder**
([desktop guide](../desktop.md)).

```powershell
vago list                                   # every copy of every harness, one line each
vago list claude_code --json                # the copies of one harness (schema vago.installations/1)
vago list --check-updates --json            # also the latest version of each harness with a copy, from its release feed
vago describe <target> --json               # one copy: its home and what it holds, login, co-tenants, services (vago.description/1)
vago scan D:\tools E:\portable --json       # register the portable copies under these folders (vago.scan/1)
vago forget D:\tools\old-codex --json      # stop listing a registered folder, gone or not (vago.forget/1)
vago versions codex --json                  # the versions a harness's feed offers (vago.versions/1); --offline reads only the catalog
vago --identity                             # {"name":"vago","version":…,"target":…}
```

- `<harness>` is one of the ids `mukade harnesses` prints (`claude_code`, `codex`, `opencode`, `pi`, `hermes`,
  `deepseek_harness`, `antigravity`). `<target>` is a copy's `target` as `vago list --json` gives it.
- Without `--json` the output is for a person and may change; scripts read the JSON.
- `--check-updates` and `versions` (without `--offline`) reach the network; the other commands do not.
  `--check-updates` reads only the feeds of the harnesses with a copy here, and of an npm package only its
  `dist-tags`. `versions` leaves out the builds of one platform an npm package publishes as versions
  (`0.180.0-alpha.2-win32-x64`).
- `scan` looks up to six levels under each folder, never inside a copy it found nor in `node_modules`, `.git` or
  `target`. A marker it cannot use (not JSON, a requirement this `vago` does not know, a harness outside the list
  above) is a warning, and the folder is not registered. Mukade still reads the marker of a harness only its own
  catalog has (`antigravity_ide`, `vscode_copilot`).
- The portable copies `scan` registers are kept in `portables.json`, until `forget` takes them out. It is in Mukade's
  data folder, the one `mukade` uses: `MUKADE_DATA_DIR` if set (an absolute path), else `mukade-data` beside
  `vago.exe` ([where mukade's files go](configuration.md#where-its-files-go)). `VAGO_PORTABLES_FILE` names another
  file. Up to 0.1.7 the list was in the user profile (`%LOCALAPPDATA%\Vago\portables.json` on Windows,
  `~/Library/Application Support/Vago/portables.json` on macOS, `$XDG_DATA_HOME/vago/portables.json` or
  `~/.local/share/vago/portables.json` elsewhere): while the data folder holds no `portables.json`, that old list is
  read and written into it, once; the old file is left where it is, and is not read again. `scan` and `forget` write
  the list when they change it, one at a time (each holds the lock of the empty file `portables.json.lock` beside
  it), and so does the first run that carries the old one over; nothing else is written. With no place for the
  list (a relative `MUKADE_DATA_DIR`), `scan` and `forget` refuse and say so, and `list` warns that it shows no
  portable copy.
- Exit code 0 on success, 1 on any error, with the reason on stderr (`installation not found: <target>`, a usage
  error, a feed that could not be read).

What `vago` knows of each harness, and which of those facts are still unverified, is in the
[per-harness facts](../vago/superpowers/specs/2026-12-08-vago-harness-facts.md).
