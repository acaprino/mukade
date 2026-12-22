# Plugin workflows

[Desktop](../desktop.md#plugin-workflows) · [Install and sync](plugins.md) · [Synthesis CLI](plugin-cli.md#plugin-synthesis) · [Factory commands](factory.md) · [Registry import](#import-an-older-registry)

## Choose the right view

- **Plugins → Workflows** lists saved goals for the selected profile. Each row shows the skills in order, any shortcut or exclusion and whether the goal is active. Select a row to edit it.
- **Plugins → Library** shows which sources a profile receives and what Sync will change.
- **Plugins → Projects** opens a package project (`.mp`) as a searchable **List** of the combined package's capabilities. Switch to **Decision graph** to trace prerequisites and conflicts.

For example, one profile can use **Review → Redesign** while another excludes the redesign plugin. The second profile loses the collection's two-step goal on sync. Both still show the same package graph.

To inspect an archive without enrolling it, run `mukade factory project info FILE.mp`. Opening a trusted collection in the app can install plugins.

## Open a collection

1. In **Plugins → Projects**, choose **Open project file…** or select the name of a listed collection. Only open collections you trust. Opening a multi-input `.mp`, a project with native metadata or an archive beside `native-sources.json` requests installation of eligible skills on enabled profiles.
2. Read the result. **Plugins in Sync** counts enrolled sources and the project's coordinator. **Changes applied** counts verified changes across profiles. An unchanged collection can show zero changes. The project list shows installation errors and contributions that need attention.
3. Start a new harness session and ask for the result in your own words. For example, “People get lost before they can pay.” The project's plugin supplies a short index of goals and the skill that coordinates the steps. If the harness asks for permission, review the plugin's hook. The skill is also discoverable by description. Use **Configure** to review or edit the goals for one profile.

The coordinator uses the plugin name and command declared by the project. Its activation travels with the plugin. Project workflows need no global `AGENTS.md` entry. Sync preserves the original files byte for byte and creates host adapters separately. If a profile excludes a required source, the next project sync omits the affected goal from that profile's coordinator.

The archive supplies the pinned inputs. A collection can include `native-sources.json` and `native-workflows.json`. Older projects can keep the pair beside the archive. Without a map, Mukade discovers skills in the input copies. Without a workflow file, it uses eligible skill descriptions. **Check now** and automatic sync pick up changes. The full command and configuration examples are in the [CLI guide](plugin-cli.md#native-collections).

For a single skill folder or a plugin selected from a marketplace, use **Library**. Mukade keeps the available native formats and prepares missing ones from portable skills. An upstream executable hook, an external server or an always-on instruction can require separate setup. Manual-only items stay out of automatic workflows. OpenCode and Hermes omit them from generated adapters.

## Configure a profile manually

Choose an enabled harness profile in **Plugins → Workflows**. The first eight goals appear immediately. Choose **Show all** to expand a longer list, or search all goals by description, exclusion, skill or shortcut.

Select **Paused** to find goals with a missing, disabled or changed skill. Each affected row explains what to check. Use **Refresh** after changing an installation outside Mukade. **Active** means the installed skills match the saved approval. Delivery to a running session depends on the harness.

1. Select the goal you want to edit, or choose **Configure** for a new goal or session rule. The harness inspector in **Library** also offers **Configure**.
2. Choose **Draft with AI** and describe your goal in your own words, or leave it blank to organize available skills. Check the exact text before choosing **Send once**. This optional request uses an installed assistant with tools disabled. The provider may retain the text and charge for the request. Use **Back** from the preview to edit. For local suggestions from descriptions, choose **Use suggested goals** or **New goal** instead. For example, “People get lost before they can pay” can lead to a screen review and a checkout redesign, in that order. Use **Skip when** for “They only want to read a receipt.” A shortcut such as `checkout` is optional.
3. Use **Add step** to choose installed skills from any plugin. Drag a step by its handle or choose **Move up**. With the handle focused, press **Space**, move with the arrow keys and press **Space** again. Under **Session rules**, select trusted, self-contained instructions that apply to every message. For example, add `i-have-adhd` there alone. Remove any suggested goal for that skill first. Manual commands and native hook events are listed separately.
4. Choose **Preview instructions**. The registry checks the whole profile. Restore or replace unavailable steps and rules, or remove them from the draft. Read any changed skills and the instructions that will guide the assistant, especially permanent rules. Choose **Approve and save**. This stores the bindings for this profile and creates no plugin.
5. For Codex, run **Check now** in **Library**, inspect the changes, apply them and open a fresh session. Other hosts need a compatible [SessionStart hook](plugin-cli.md#native-workflows) configured separately.

Ask for the result in your own words. The model decides what fits. A workflow shortcut is a cue for the model or the `dispatch` API. It does not register a new slash command with the harness. A missing, disabled or changed skill pauses the affected workflow at the next resolution. Review the missing step or remove it. Sync Codex again after changes because its instructions are a snapshot. To clear a profile, remove its goals and rules, approve the empty preview and sync.

## Package projects (.mp)

Use **Plugins → Projects** to open, maintain or export a package. Native workflows need no project.

The package editor and its original build remain available for projects that need a single combined distribution. Opening a collection leaves that build in the archive.

If Sync already installed that combined distribution on a profile, opening the collection replaces it there with the original plugins and their coordinator. The result has a notice that names the profiles. The package stays in **Library** with no profile selected. If a profile already has both copies, Mukade keeps them and warns about the duplicate. Remove the one you do not want.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/screenshots/synthesis-dark.png">
  <img src="../assets/screenshots/synthesis-light.png" alt="New project in Projects, with the plugin ID, author, destination and Inputs field.">
</picture>

## From inputs to an installed build

### 1. Choose the authoring agent

Open **Plugins → Projects → AI settings**. Choose an installed, signed-in Claude Code, OpenCode or Hermes Agent. [Harnesses](managing-harnesses.md) shows the active executable. Claude Code supports a maximum budget in USD. OpenCode and Hermes have no dollar cap here.

> [!WARNING]
> The authoring agent can read files, run commands and incur charges. Use trusted sources. Review each license and the rights you need before distributing the result. A missing license recorded as `NOASSERTION` grants no permission by itself.

### 2. Bring the inputs together

Choose **New project**. Enter a name, author and destination folder. Pick a permanent **Plugin id** such as `review-kit`, using lowercase letters and digits joined by dashes. This creates a project named `review-kit.mp`. Leave **Repository** empty for local work.

In **Inputs**, enter **one source per line**. Use full paths or HTTPS repository addresses with an optional `#subdirectory`. Replace these examples with your own plugin and skill folders.

```text
C:\Sources\review-plugin
C:\Sources\style-review
C:\Sources\skills\regression-tests
```

In **Your request**, describe the intended behavior. For example, “Give one review per change. Merge duplicate style checks. When a bug fix changes behavior, suggest a regression test. Keep test generation available as a separate explicit request.”

Start the run. The agent analyzes each input and proposes how its capabilities should fit together. The factory checks pinned sources, licensing information, delivery choices and the build. Follow the job card for progress. Only one authoring run can work at a time.

### 3. Inspect the result

An `.mp` archive keeps the pinned inputs, package, instructions, records, history, tests and built variants. Back it up before changing it. Open an existing archive with **Open project file…**. Removing a project from the list leaves the file on disk. **Delete** removes the file.

In **List**, search for a capability, discovery entry or intent. Open a row for its details. **Decision graph** uses the same selected input, example or simulation. Switching views keeps the result and runs no new request.

| Panel | What to inspect |
| --- | --- |
| **Inputs** | Select a source to filter the list to its capabilities or highlight them on the graph. Check its pin and owner instructions. Use **Show all** in the list to clear the selection. |
| **Examples** | Select a recorded request. Read the ordered steps and their reasons. The numbers on the list and graph refer to the same steps. Inspect a capability without losing the path. |
| **Records** | Review decisions and their rationale. Mark a decision binding only when later revisions must obey it. |
| **Runs** | Compare prior runs and outcomes. Use the job card and **Activity** for a failure or cancellation. |

Try two prompts, one that should activate both features and one that should only review style. Simulate a new request with Claude Code, Codex or a configured OpenAI-compatible API. API settings store the key's environment variable name. A recorded example can be replayed offline. To assess a live model's routing, run an [evaluation](factory.md#evaluate-routing).

### 4. Revise the plugin

| Goal | Action |
| --- | --- |
| Add another plugin or skill | **Add input**, then inspect what changed in the graph |
| Follow a different upstream revision | Select the input and **Move pin**. Use **Remove** to drop a source. |
| Change how overlaps are handled | Edit the instructions or records and use **Harmonize again** with the revised requirements |
| Update metadata or release destination | **Edit details**. The plugin ID remains fixed. |
| Generate missing variants with the installed exporter | **Rebuild (no AI)** uses existing decisions and advances the version. Compare the output before distributing it. |

### 5. Choose where it goes

- **Install via Plugins** opens the [sync workflow](plugins.md). Check the source, choose profiles and review the plan. Try one profile first and confirm the expected commands in a new agent session.
- **Export to folder** writes one available harness variant into a new location. VS Code Copilot can appear here even though sync does not manage it. Hermes can also require a separate `hermes-mcp` folder. Existing destinations are protected.
- **Release** sends the archive to the configured project repository using Git. Verify the branch, version, tag prefix and [store workflow](../../factory/docs/project-store.md) first. Leave this action alone for a local project.

## Command line

Start with `mukade factory project info review-kit.mp` to inspect an archive. See [Factory](factory.md) for checking a package offline, preparing inputs for an authoring agent and verifying builds. Use [plugin actions](plugins.md#command-line) to register an archive, manage jobs or install a build on selected profiles.

<a id="move-a-muro-registry"></a>

## Import an older registry

Mukade opens existing `.mp` projects directly. Use `import_registry` to copy a separate registry. Scripts can still call `import_muro`.

1. Stop unattended sync in the old installation. Keep the original data directory, manual sources and project archives. Rehearse with an empty absolute `MUKADE_DATA_DIR`. The registry lives under `plugins`.
2. Save this example as `migration.json` using the previous data directory. Set `include_ai` to true only to replace current AI choices with validated settings from that registry.

   ```json
   {"directory":"C:/Backup/plugins","include_ai":false}
   ```

3. Run `mukade plugins import_registry --input migration.json`. Inspect paths, lists, instruction digests and warnings. Resolve conflicting IDs. To approve, add the returned numeric `revision` and set `confirm` to the returned `review` string. Repeat the command with that file. A changed review requires a fresh preview.
4. The importer copies Markdown instructions. Projects and manual sources remain at their original paths. Relocate them before removing any old folder. Regenerate flagged adaptations. New profiles start disabled. Executable overrides, ownership receipts, scheduled tasks and removal permissions do not transfer.
5. Check every program and configuration folder. Adopt existing copies, run a reviewed sync and check again. Update MCP registrations, shortcuts, sign-in tasks and store callers on each computer. Retain the old data while any installed plugin still loads files from it.

## Move an existing store

From a store checkout, generate a workflow patch. The preview reads the workflow without contacting GitHub or editing the store.

```sh
mukade factory project migrate-store . > ../store.patch
git apply --check ../store.patch
```

Verify that the proposed Mukade commit is available on GitHub. Use `--commit` with a full revision to select another one. Inspect the patch before applying it. Update the workflow before pushing a new-format archive, even if the previous workflow already calls `acaprino/mukade` with `muro_ref`. The patch pins `uses` and `mukade_ref` together and keeps `packaged_inputs`. A separate checkout in `factory/` imports Python from `factory/factory/`. Review custom builders, tests, submodules and other pins independently.

Work on a copy of the archive. If a rebuilt release differs, review the new version and run the [store lab](../../factory/docs/project-store.md#store-lab) with that store's fixtures and tests. A project may carry its own coordinator under `release/<slug>/mukade/` or the legacy `release/<slug>/muro/`. Rebuild preserves this source unless the working package supplies a replacement. The standard runtime ZIP is regenerated. Test custom audit rules separately from routing replay. Publish each new version under a fresh tag.
