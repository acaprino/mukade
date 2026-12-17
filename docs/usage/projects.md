# Create a plugin and keep it current

In **Plugin Synthesis** (**Synthesis** in a narrow window), combine skills and plugins into one plugin
or open an existing Muro project. Each `.mp` file contains the pinned inputs, decisions, owner instructions,
history, tests and built variants. Back up these files before migrating.
Removing a project from the list leaves the file in place. **Delete** removes the file.

## From inputs to an installed build

1. Open **Plugin Synthesis → AI settings**. Choose Claude Code, OpenCode or Hermes Agent for authoring. Install
   and sign into the agent first. Mukade finds the active executable through its harness inventory.
   Claude Code accepts a spending limit. OpenCode and Hermes have no dollar cap. Agents run with your
   permissions, including access to the filesystem. Use trusted inputs and review what the agent writes.
2. Choose **New project** and give the plugin a name, permanent ID, author, destination and sources.
   Supply skills or plugins from local paths or repositories. Describe the outcome and any constraints.
   The host AI reads each input, assigns delivery forms and resolves overlaps. The factory checks the
   resulting package against the pins, licenses, delivery decisions and build contract before saving.
3. Review the graph, inputs, prompts, records and runs. A binding decision constrains later changes.
   Add or remove inputs, move a pin or change instructions, then use **Harmonize again** to revise
   the package. **Rebuild (no AI)** regenerates adapters from existing decisions and advances the
   plugin version. It is the usual migration path when an old exporter produced different files.
4. Simulate a request with Claude Code, Codex or a configured OpenAI-compatible API. Only the name of
   the environment variable holding the API key is saved. An offline replay checks recorded decisions.
   Live model behavior needs a separate evaluation.
5. Choose **Install via Plugins** to review the source and select profiles in [Plugins](plugins.md).
   Use **Export to folder** to copy just one variant. This includes VS Code Copilot when present and
   the separate Hermes MCP folder when required. An export refuses to replace an existing folder.
6. A release to a project repository is a separate action. Check the destination branch, tag prefix,
   version and [store workflow](../../factory/docs/project-store.md) before publishing.

For a listed Git plugin, **Other actions** opens the owner instructions folder and offers budgeted
adaptation through Claude Code. A change to the source or instructions invalidates the corresponding
build. A harness profile can register the factory MCP server in Claude Code or Codex on request.
Update a registration that still starts the old executable before retiring that installation.

## Command line

The Windows package includes private Python, Git and curl. A source build uses Python 3.10+ and Git
on PATH. Keep the executable beside its resources. From a checkout, the commands below use the
factory's example package. Run the last command on a working copy to write the harmonization brief.

```sh
mukade factory --help
mukade factory --manifest factory/tests/fixtures/package/sources.json --validate
mukade factory --manifest factory/tests/fixtures/package/sources.json --check-sources --offline-pins
mukade factory --manifest factory/tests/fixtures/package/sources.json --harmonize
```

Preparation produces evidence and prompts. A host AI must still perform intake and harmonization.
See the [factory reference](../../factory/docs/cli.md) for evaluations, MCP, builds and project commands.
Replace the legacy command prefix `muro` with `mukade factory`. The module, archive metadata, MCP tool
names and `MURO_*` environment variables remain compatible with existing packages.

`mukade plugins --help` lists the desktop actions. Use `--input file.json` or `--input -` with a JSON
object. For example, `open_project` takes an absolute `path`, and `project` takes the returned `id`.
The one-shot CLI waits for a job to finish. The desktop uses `mukade serve` to poll `jobs` and request
`cancel_job` while the worker is active.

## Move a Muro registry

1. Stop unattended synchronization in Muro. Keep the original data directory, project files and any
   external source directories until the migration is verified. For a rehearsal use an empty absolute
   `MUKADE_DATA_DIR`. The actual registry is in its `plugins` subdirectory.
2. Run `mukade plugins import_muro --input migration.json` with the following fields. Set `include_ai`
   only if you want to replace the current AI choices with the validated settings from Muro.

   ```json
   { "directory": "C:/Muro/data", "include_ai": false }
   ```

3. Inspect the proposed lists, paths, instruction digests and warnings. Resolve ID conflicts first.
   To import, add the returned numeric `revision` and a `confirm` field containing the returned
   `review` string to the same input and repeat the command. A changed review is refused.
4. The importer copies Markdown instructions. It references projects and manual sources in place.
   Relocate anything under the directory you plan to remove. Recheck sources and regenerate any
   AI adaptations flagged in the preview. The importer leaves new profiles disabled and does not
   transfer executable overrides, ownership receipts, scheduled tasks or permission to remove plugins.
5. Verify each profile's folder and executable. Review existing installations before enabling sync.
   Adopt copies you want to manage. Check and apply a reviewed plan, then check again. Keep the old
   data if an installed copy still loads files from it. Check store callers, MCP registrations,
   shortcuts and login tasks on each machine before uninstalling Muro.

## Move an existing store

A store release can still call the original Muro repository even after its project opens in
Mukade. From a checkout of the store, preview a patch for its release workflow. The command
reads only the workflow. It never writes to the store or contacts GitHub.

```sh
mukade factory project migrate-store . > ../store.patch
git apply --check ../store.patch
```

Check that the proposed Mukade commit is on GitHub. Use `--commit` with a full commit ID to
select another verified revision. Review the patch before applying it. A standard caller pins
both `uses` and `muro_ref` to the same commit and retains `packaged_inputs`. A separate checkout
under `factory/` imports Python from `factory/factory/`. Review custom builders, tests,
submodules and pins in the store separately. The preview only updates the workflow.

Work with a copy of the archive and keep the original version available. If a freshly built
release differs from the one inside the archive, use **Rebuild (no AI)** on the copy, review
the changed files and run the [store lab](../../factory/docs/project-store.md#store-lab)
with the new factory and the store's own fixtures. Run the store's tests as well.

Some projects carry their own coordinator in `release/<slug>/muro/`. A rebuild preserves
that source and its checks. An explicitly supplied `muro/` in a working package replaces it.
The standard runtime zip is regenerated. To upgrade a custom coordinator, port its changes
to the new factory and rerun its own tests. A successful routing replay alone cannot prove
that a custom audit is still enforced.

A new project version needs its own release. Never move an existing tag.
