# Keep a list of plugins in sync

Open **Plugins** in Mukade. Each row is a plugin you chose. Each column is a harness profile you manage.
A repository can provide several variants of one plugin. A store can offer many different plugins.
Selecting one row never subscribes you to the rest of the store.

1. Choose **Add harness**, select a detected installation or enter its configuration folder and executable.
   Mukade supports Claude Code, Codex, OpenCode, Pi, Hermes, Antigravity CLI and DeepSeek.
2. Choose **Add plugin**. Enter a local folder, an HTTPS Git URL or a GitHub shorthand such as
   `owner/repository`. Append `#path/to/plugin` to a repository address to use a subdirectory.
   Git sources require Git on PATH. Looking up GitHub releases also requires curl.
3. **Check source** lists the available variants. For a store, select the plugin by name.
   Mukade reads local entries in Claude Code and Codex catalogs, including their shared plugin folders
   when a single plugin has a variant for each harness. It can also follow a store entry pointing to
   a GitHub repository. For other external entries, use the plugin's Git URL or its own folder directly.
4. Choose **Install on** for the profiles you want. You can also save a row and choose profiles later.
   **Updates and builds** lets you choose the latest stable release, the latest commit, or a specific
   Git reference. For a local folder, a pin must match the plugin's version. If a repository has tags
   but no stable GitHub release, choose a tag or the latest commit explicitly.
5. Choose **Check now** to check the sources and compare the list with the installed copies.
   Review the changes, apply them together or install one variant from its cell. Check **Activity**
   for the results. An unavailable source keeps its last installation and shows the reason.

Automatic sync is off initially. Enable it to check the list immediately, on startup and every hour
while Mukade is open. It installs and updates selected plugins on enabled profiles. It leaves removals,
replacements of unowned copies and plans with warnings for review. Only add sources you trust.
Plugins can run code in the harnesses where you install them.

Removing a row stops tracking its copies and leaves them installed. The section **Installed, not in
your list** lets you adopt a local copy. To follow upstream updates for an adopted plugin, edit
its source and check again.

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
