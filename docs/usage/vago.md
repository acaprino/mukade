# Copies of the harnesses (`vago`)

`vago.exe`, beside `mukade.exe` in the release, finds every copy of a harness on this computer: the system ones, by
how they were installed, and the portable ones, folders with a `vago-portable.json` marker. It was its own program,
Vago, until 0.1.7; its commands and JSON schemas are the same, and its version is now Mukade's. The desktop app's
Harnesses page runs it for **Copies on this computer**, a copy's details, **Check for updates** and **Scan folder**
([desktop guide](../desktop.md)).

```powershell
vago list                                   # every copy of every harness, one line each
vago list claude_code --json                # the copies of one harness (schema vago.installations/1)
vago list --check-updates --json            # also the latest version of each harness, from its release feed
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
- The portable copies `scan` registers are kept in `portables.json`, until `forget` takes them out: `%LOCALAPPDATA%\Vago\portables.json` on Windows,
  `~/Library/Application Support/Vago/portables.json` on macOS, `$XDG_DATA_HOME/vago/portables.json` (or
  `~/.local/share/vago/portables.json`) elsewhere. `VAGO_PORTABLES_FILE` names another file. `scan` and `forget` write it when they change it,
  one at a time (each holds the lock of the empty file `portables.json.lock` beside it); nothing else is written.
- Exit code 0 on success, 1 on any error, with the reason on stderr (`installation not found: <target>`, a usage
  error, a feed that could not be read).

What `vago` knows of each harness, and which of those facts are still unverified, is in the
[per-harness facts](../vago/superpowers/specs/2026-12-08-vago-harness-facts.md).
