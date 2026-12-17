# Keep a list of plugins in sync

Open **Plugins** in Mukade. Each row is a plugin you chose. Each column is a harness profile you manage.
Open a local `.mp` file or use a repository with a project at its root. Choose `#name.mp` when several files are present. See [Plugin Synthesis](projects.md) for authoring and migration.
A repository can provide several variants of one plugin. A store can offer many different plugins.
Selecting one row never subscribes you to the rest of the store.

1. Choose **Add harness**, select a detected installation or enter its configuration folder and executable.
   Mukade supports Claude Code, Codex, OpenCode, Pi, Hermes, Antigravity CLI and DeepSeek.
2. Choose **Add plugin**. Enter a local folder, an HTTPS Git URL or a GitHub shorthand such as
   `owner/repository`. Append `#path/to/plugin` to a repository address to use a subdirectory.
   Mukade saves GitHub shorthand as an HTTPS URL. Use an absolute path or start with
   `./` for a local folder. Source builds need Git and curl on PATH. The Windows package includes both tools.
3. **Check source** lists the available variants. For a store, select the plugin by name.
   Mukade reads local entries in Claude Code and Codex catalogs, including their shared plugin folders
   when a single plugin has a variant for each harness. It can also follow a store entry pointing to
   a GitHub repository. For other external entries, use the plugin's Git URL or its own folder directly.
   A direct plugin stays direct if a catalog appears later. If several plugin folders could
   supply a build, choose the specific folder to follow.
4. Choose **Install on** for the profiles you want. You can also save a row and choose profiles later.
   **Updates and builds** lets you choose the latest stable release, the latest commit, or a specific
   Git reference. For a local folder, a pin must match the plugin's version. If a repository has tags
   but no stable GitHub release, choose a tag or the latest commit explicitly. A Git pin
   keeps the resolved commit of the repository and each external plugin it uses until
   you change the pin or update policy.
5. Choose **Check now** to check the sources and compare the list with the installed copies.
   Review the changes, apply them together or install one variant from its cell. Check **Activity**
   for the results. An unavailable source keeps its last installation and shows the reason.

Automatic sync is off initially. Enable it to check the list immediately, on startup and every hour
while Mukade is open. Enable **Keep syncing in the system tray** to continue hourly checks after closing
the window. **Open Mukade** brings the window back. **Quit Mukade** stops the background checks
until you launch Mukade again. On Windows, the separate **Start this copy** switch registers this
executable with `--background` at sign-in. Turn it off before moving or uninstalling this copy.
Another copy's registration is left alone. Review your Windows startup entries if you used Muro.

Enable **Also sync when local .mp files or harness settings change** to check local metadata
every 15 seconds. This refreshes changed project archives and restores managed installations
from known builds. Remote updates and removal of unlisted plugins wait for a full check.
**Activity** combines sync events and project runs, including their logs and any problems.
On Windows, starting Mukade again opens the existing window for the same data folder.
A different data folder has its own window. If you turn off automatic sync from the command
line while the window is hidden, the paused icon stays available until you reopen the window.

An open review pauses automatic changes, including while the window is hidden in the tray.
Finish or dismiss the review to allow the next automatic check.

Automatic sync can install and update selected plugins and restore managed copies. Each category has its own switch. By default it leaves removals,
replacements of unowned copies and plans with warnings for review. Only add sources you trust.
Plugins can run code in the harnesses where you install them.

With the default policy, removing a row stops tracking its copies and leaves them installed. The section **Installed, not in
your list** lets you adopt a local copy. To follow upstream updates for an adopted plugin, edit
its source and check again. When a copy on another profile matches a row, **Adopt as**
names the existing row. Adoption keeps that row's other profiles, source and update policy.
A deselected copy that is still present is marked **Still installed**.

If you add a removed plugin again, Mukade finds the copy it left behind and waits for you to choose
**Adopt as** before updating it. It does not add a second one. When a copy with the same plugin name
comes from somewhere else, the review names both copies and automatic sync leaves them for you to
decide. An adopted copy that you turn off in Codex or Claude Code stays at its version until you turn
it on again.

On Windows, you can choose a recognized npm launcher for Codex or Claude Code. Mukade
checks the package and runs its entry point directly. If several copies share the same
profile, choose the executable you want Mukade to run. A portable launcher always uses
its own profile. After moving a managed copy, launch it, scan its new folder and refresh
the plugin inventory. A saved installation identifier lets Mukade follow that copy even
when another installation takes its old place. For a profile saved in 0.1.8, Mukade
uses the local Vago receipt to recognize the original launcher and profile together.
Keep the existing profile row. If Vago recommends **Repair**, complete that step before
refreshing the inventory. The next update can then replace the installed version in place.
Keep a backup before upgrading. Use separate data folders when comparing releases. An older
Mukade opening a moved profile after the upgrade can propose a second installation.

Changing the harness type or configuration folder starts a new installation inventory.
The row selections stay in place. Copies in the new profile require their own adoption
or review if they conflict with a selection. The review shows the destination folder.
The same applies after you move or copy a profile folder by hand: save the new folder, then adopt
the copies found there. Claude Code records full paths, so after a move its plugins have no files at
the recorded place and the next sync installs them again.

Pi and OpenCode run separate copies for each profile. Mukade keeps a verified build for
repair. If the installed files change, the next check proposes a fresh copy. A damaged
repair copy can be rebuilt from the source when it still provides the same files.

Claude Code reads a plugin from a folder in Mukade's own data each time it starts. Every profile has
its own folder there, so an update of one profile leaves the others on the version they had.

## Command line

The desktop and CLI share `mukade-data/plugins` beside the executable, or `plugins` under the absolute
folder set in `MUKADE_DATA_DIR`. The plugin registry has its own files and writer lock.

```sh
mukade plugins
mukade plugins discover
mukade plugins check
mukade plugins sync_now
```

The first command returns a JSON snapshot. `discover` only suggests profiles. `check` returns the
snapshot, plan and any source errors. `sync_now` runs one sync, including when the desktop switch is off.
To apply a plan you reviewed, pass its ID to `mukade plugins apply --input plan.json` in an object
such as `{"plan_id":"the-id-from-check"}`. A changed list, installed copy or artifact can invalidate
a plan. Check again before applying.

Use `--input -` for JSON on stdin. The same operations are available through `mukade serve` as
`{"id":1,"op":"plugins","args":{"action":"snapshot","payload":{}}}`.
Use the current `registry.revision` for each edit. For example, after saving a profile with ID
`pi-work`, the payload for `save_plugin` can look like this.

```json
{
  "revision": 1,
  "plugin": {
    "id": "formatter",
    "name": "Formatter",
    "source": "owner/repository",
    "store_plugin": "formatter",
    "policy": "head",
    "pinned_version": "",
    "targets": ["pi-work"],
    "distributions": []
  }
}
```

Omit `store_plugin` for a direct plugin source. Run `mukade plugins --help` for the action list.


## Explicit cleanup policy

By default, unlisted plugins stay installed. The CLI action `set_removal_policy` takes the current
`revision` and a `mode`. The choices are `keep`, `remove` for reviewed removals and `immediate` for
automatic cleanup on a successful full sync. Cleanup can remove plugins installed outside Mukade.
It applies to the enabled profiles at the time of the request. New profiles need a new opt-in.
To revert, select **Keep unlisted plugins** or set `mode` to `keep`. Always check the plan first.

For factory builds sharing a profile, the plan reports `fleet_folding`. When the total exceeds
15 discoverable skills, Mukade groups entries under their package while preserving explicit commands.
It derives copies in its cache. On Codex it maintains the delimited system block in the profile's
`AGENTS.md`. A changed file invalidates the plan. Personal text outside the block is preserved.
