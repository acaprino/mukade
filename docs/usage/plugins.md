# Sync plugins across harnesses

[Set up native workflows](projects.md) · [Manage installations](managing-harnesses.md) · [Command line](#command-line) · [Standalone CLI and payloads](plugin-cli.md#plugin-management)

The grid in **Plugins → Library** answers two questions. Each row says **which plugin** to follow. Each column says **which profile** should receive it. A selected cell connects the two. For example, one plugin can follow a pinned version on both a Codex work profile and a portable Pi profile while leaving a personal profile alone.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/screenshots/plugins-dark.png">
  <img src="../assets/screenshots/plugins-light.png" alt="Add plugin in the desktop app. The source can be a repository, folder or project file.">
</picture>

## Install an existing plugin

1. **Add harness.** Pick a detected installation or enter its configuration folder and executable. Supported targets are Claude Code, Codex, OpenCode, Pi, Hermes Agent, Antigravity CLI and DeepSeek Harness. Check which copies [share the profile](vago.md).
2. **Add plugin.** Enter one source from the table below. If you made a project in [Package projects](projects.md), **Install via Plugins** brings you here with that source.
3. **Check source.** Verify the plugin identity and available builds. For a store, select one plugin by name. Other store entries stay unselected. If multiple folders supply builds, select the exact folder to follow.
4. **Install on.** Select the intended profiles. To keep the plugin on file without installing it, leave the profile list empty.
5. **Updates and builds.** Choose the latest stable release, latest commit or a specific Git reference. A local pin must match the plugin version. Tags alone do not guarantee a stable GitHub release. Select the tag or latest commit explicitly if needed.
6. **Check now.** Review the version, source, paths, warnings and affected profiles. Apply the plan together or install one variant from its cell. Open **Activity**, then check again to see what remains pending.

| Source | Example or rule |
| --- | --- |
| Local plugin or archive | Full path, `./my-plugin` or `C:\Plugins\review-kit.mp` |
| GitHub | `owner/repository` expands to HTTPS. Add `#path/to/plugin` to select a folder. |
| HTTPS Git | `https://example.org/team/plugins.git#review`. Source builds require Git and curl. |
| [Pi package](harnesses/pi.md#sync-a-pi-package) | `npm:@scope/name@1.2.3` or `git:host/owner/repo@commit` with the full commit. Supply a self-contained package. |
| Repository with projects | Use a project at the root or select `#review-kit.mp` when several exist. |
| Store | Local Claude Code and Codex catalog entries, shared variant folders and GitHub repository entries are supported. For other external entries, use the direct source. |

A pin fixes the resolved commit of the repository and any external plugins it uses until the pin or policy changes. A direct source stays direct if a catalog appears later. If a source fails, the last installation remains. Check the source error before changing the row.

## Adopt a copy or change profiles

- **Installed, not in your list** shows existing local installations. Use **Adopt as** to associate a copy with a row. Its other profiles, source and update policy stay in place. Edit the source to follow upstream updates.
- **Still installed** means the selection is off but the copy remains. Removing a row normally leaves files installed. Adding it again requires adoption before updates. Two sources with the same name require a decision. A disabled Claude Code or Codex copy stays on its current version until enabled.
- Changing the harness type or configuration directory starts a new inventory. Selections remain. Review the new paths and adopt the copies there. On Windows, a recognized npm launcher for Claude Code or Codex runs the checked package entry point. A portable launcher always uses its own profile.
- After [moving a portable installation](managing-harnesses.md#move-a-portable-copy), launch it, scan the new folder, follow any **Repair** advice and refresh the plugin inventory. Keep the existing profile row. Vago's receipt helps identify older 0.1.8 installations. Back up before upgrading and keep data folders separate when comparing releases.

Pi and OpenCode keep a copy per profile. A modified installation can be restored from a verified build. If the repair copy is damaged, the source must still supply identical files. Claude Code loads a per-profile folder in Mukade's data directory by full path. Missing paths after a move can require reinstallation.

For [Pi packages](harnesses/pi.md#sync-a-pi-package), an update preserves filters on an existing entry. If a filtered registration disappears, review the last observed filters. For a receipt with unknown filters, choose what Pi may load before restoring.

## Choose when to sync

Automatic sync starts **off**. A plugin can run code with the harness's permissions. Review sources and scope first. An open review pauses automatic changes, even with the window hidden.

| Setting | Effect |
| --- | --- |
| Automatic sync | Checks immediately, at startup and hourly while running. Separate switches control installation and updates, and restoration of managed copies. Warnings and unowned replacements normally require review. |
| **Keep syncing in the system tray** | Closing the window keeps checks running. Use **Open Mukade** to return or **Quit Mukade** to stop. |
| **Also sync when local .mp files or harness settings change** | Checks local metadata every 15 seconds. Refreshes changed projects and restores known builds. Remote updates and removal of unlisted plugins wait for a full check. |
| **Start this copy** on Windows | Registers this executable with `--background` at sign-in. Turn it off before moving the executable. Check startup entries from earlier installations separately. |

Opening the same data folder again on Windows brings back the existing window. A separate data folder has its own window. Pausing sync through the CLI can leave the tray icon visible.

## Explicit cleanup policy

**Keep unlisted plugins** is the default. The `set_removal_policy` action takes the current `revision` and a `mode`. Use `keep` to preserve unlisted copies, `remove` for reviewed removal or `immediate` for automatic cleanup on a successful full sync.

> [!WARNING]
> Cleanup can remove plugins installed outside Mukade. It covers profiles enabled when you opt in. New profiles need separate consent. Review a full plan and back up manually installed plugins first.

If factory builds expose more than 15 discoverable skills on a shared profile, check `fleet_folding`. Mukade groups entries by package in derived cache copies while retaining explicit commands. For Codex this can update a delimited section of the profile's `AGENTS.md`. Personal text outside the block stays intact. A file change invalidates the plan.

## Factory MCP server

In a saved Claude Code or Codex profile, **Mukade MCP server** lets new sessions use factory operations such as intake, validation and builds. Save changes to the folder and executable first. Install, update a registration pointing to **Another Mukade**, or remove it. [Chat tools](chat.md#connect-the-chat-tools-in-every-session) use a separate registration.

For a listed Git plugin, **Other actions** opens the owner instructions directory and offers a budgeted Claude Code adaptation. A source change or an instruction change invalidates the corresponding build.

## Command line

The CLI and window use the same `plugins` directory under [Mukade data](configuration.md). Start with a review.

```sh
mukade plugins list
mukade plugins discover
mukade plugins scan
mukade plugins check
```

Read `errors`, `plan.blockers`, `plan.warnings` and `plan.operations`. To apply only that review, save `{"plan_id":"ID_FROM_PLAN"}` in `approval.json` with the exact returned `plan.id`. Run `mukade plugins apply --input approval.json`. A changed artifact, inventory or list requires a new plan. **`sync_now` performs a full sync**, even with the desktop switch off.

Actions accept a JSON object via `--input FILE` or `--input -`. For a registry edit, supply the current `registry.revision` returned by the snapshot. For example, this `save_plugin` payload assumes revision 1 and an existing target `pi-work`. Replace the source and IDs. Omit `store_plugin` for a direct source.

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

### Action reference

| Task | Actions |
| --- | --- |
| Read state | `registry` reads saved settings, `snapshot` includes observed installations, `status` returns sync state and `watch_status` reports monitored changes when active. |
| Choose destinations | `discover` suggests folders. `scan` refreshes installed copies. `save_target` and `remove_target` change profiles. |
| Track plugins | `inspect_plugin_source` identifies builds. `save_plugin` and `remove_plugin` edit the list. `select_plugin_target` changes a cell. `settings` and `set_removal_policy` control automation. |
| Resolve and install | `resolve` refreshes source information. `plan` uses the current inventory and builds. `check` refreshes and plans. `apply` accepts a reviewed plan. `recover_sync` handles interrupted work. `sync_now` checks and applies eligible changes. |
| Adapt | `custom_instructions` and `open_custom_instructions` locate owner instructions. `adapt` starts adaptation. `import_registry` previews or imports [a registry](projects.md#import-an-older-registry). |
| Manage archives | `projects` lists them. `open_project` takes an absolute `path`. `project` reads the returned `id`. `open_folder` reveals the location. `remove_project` unlists. `delete_project` deletes the file. |
| Author | `create_project`, `project_job`, `edit_project` and `rebuild_project` create or change a project. `project_updates` checks inputs. `jobs` and `cancel_job` track or stop work. |
| Test and distribute | `simulate` and `cancel_simulation` manage a prompt test. `models` and `env_present` help configure it. `install_project` adds a build to Plugins. `extract_project` and `extract_plugin` export builds. `release_project` targets the project repository. |
| Register tools | `mcp_status`, `install_mcp` and `remove_mcp` use a saved `target_id`. |

One-shot jobs wait until completion. A [persistent host](automation.md#operations) can poll jobs and request cancellation while the worker runs. See the [registry code](../../crates/plugin-registry/src/service.rs) and [factory](factory.md) for implementation details.
