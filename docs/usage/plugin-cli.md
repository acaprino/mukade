# Plugin and factory examples

[CLI examples](examples.md) · [Review a sync](recipes.md#review-a-plugin-sync) · [Project workflow](projects.md) · [Full syntax](factory.md#command-syntax)

## Choose a command

| Task | Command |
| --- | --- |
| List plugins | `mukade plugins list` |
| Inspect projects | `mukade plugins projects` |
| Check an archive | `mukade factory project verify demo.mp` |

Mukade sends these commands to `mukade-plugin-cli` in the same folder. Scripts that call `muro` directly still run through an alias. The commands `mukade-plugins` and `mukade-synthesis` from 0.1.13 retain their original subsets of actions.

All commands use the same portable folder or absolute `MUKADE_DATA_DIR`. Keep the programs and `resources` together. Use `--identity` or `--version` on any of them to check the build. `--help` lists its actions.

For an action that takes JSON, save a single object as `input.json` and pass `--input input.json`. Use `--input -` to read it from stdin. These examples check whether the environment has a variable without returning its value.

**PowerShell**

```powershell
'{"name":"MODEL_API_KEY"}' | .\mukade.exe plugins env_present --input -
```

**Bash**

```bash
printf '%s\n' '{"name":"MODEL_API_KEY"}' | mukade plugins env_present --input -
```

Expect `{"set":true}` or `{"set":false}`. Never put a secret in the payload. Replace all example paths, IDs and revisions. Each row is an independent example.

## Native collections

To inspect an export without changing a profile, use `mukade factory project native studio.mp --out studio-export`. The output folder must be new. For a standalone folder named `studio`, use `mukade factory project native studio --plugin-version 1.0.0 --out studio-export`. Each source has an untouched `original` tree and a separate `adapters` folder, including the export for VS Code Copilot.

For a collection with installable skills, `_coordinator/adapters/<host>` contains the project's own plugin. Its public name comes from `plugin.slug` and its skill from `plugin.command`. The skill carries the ordered workflow catalog. The host's activation mechanism supplies the index of goals, exclusions and shortcuts. Codex uses the plugin's SessionStart and SubagentStart hooks. This delivery leaves project routes out of the global instruction file. Manually approved profile rules still use the profile delivery described below.

To enroll and install a trusted collection, run `mukade plugins open_project --input open.json` with `{"path":"D:/Collections/studio.mp"}`. Read `native` in the result. A project can be listed even when a host installation failed. Use `projects` or `project` for read-only inspection.

An optional `native-sources.json` selects original skills by path relative to `inputs/<source id>/`. Substitute the exact repository and commit from `sources.json`.

```json
{
  "art": {
    "repository": "https://example.org/studio",
    "commit": "0123456789abcdef0123456789abcdef01234567",
    "skills": {
      "review": "skills/review/SKILL.md",
      "redesign": "skills/redesign/SKILL.md"
    }
  }
}
```

In `native-workflows.json`, use portable keys. Mukade resolves each key to its installed identity on the selected profile.

```json
{
  "intents": [{
    "id": "checkout",
    "goal": "Help customers finish a confusing checkout.",
    "exclude": "Only explain an existing receipt.",
    "command": "checkout",
    "steps": ["art/skills/review", "art/skills/redesign"]
  }]
}
```

## Native workflows

Use `mukade plugins orchestration --input target.json` with `{"target_id":"work"}`. Replace `work` with the target id returned by `list`. The response includes installed skill keys, manual commands, hook events, suggested goals, current routes and warnings. An assistant can use `authoring` to group the suggestions by outcome. The optional `"suggest":true` previews all eligible descriptions as individual goals. For a large inventory select a subset from `suggestions`.

Preview a draft with the same command using your actual catalog keys.

```json
{
  "target_id": "work",
  "routes": {
    "policies": ["voice@local/skills/brief"],
    "intents": [{
      "id": "checkout",
      "goal": "Make checkout easier to follow",
      "exclude": "Only explain an existing receipt",
      "command": "checkout",
      "steps": ["layout@local/skills/review", "journey@local/skills/flow"]
    }]
  }
}
```

Read `active.prompt` and `active.warnings`. To approve, send `target_id` and the reviewed `routes` to `mukade plugins save_orchestration --input approval.json` with `revision` from the preview and `confirm` equal to its `review` string. This replaces the complete profile selection. Review again if the registry or a referenced file changed.

- **Codex** uses the normal `check` and `apply` procedure. Start a fresh session after applying. Avoid adding a second hook for the same instructions.
- **Other hosts** can call `mukade plugins session_start --input /absolute/path/to/target.json` from a compatible SessionStart hook. Its JSON result supplies `hookSpecificOutput.additionalContext`. Register the command only where the host accepts this response. Mukade leaves host settings alone.
- **After a skill loads**, Claude Code can call `mukade plugins post_tool_use --input /absolute/path/to/target.json` from a PostToolUse hook with matcher `Skill`. Use the same target file. This optional reminder repeats only the approved session rules that still match the installed skills. It omits the workflow catalog and skips changed rules until you review them again. The model still decides how to apply the rules.
- **Explicit shortcut** uses `mukade plugins dispatch --input choice.json` with `{"target_id":"work","command":"checkout"}`. The response gives the ordered native steps to the host. A shortcut runs no shell code.
- **Semantic choice** uses the same command with `{"target_id":"work","task":"I keep getting lost before I can pay"}`. The host model reads the returned context. Submit the same request with the returned `digest` and `"decision":{"status":"selected","ids":["checkout"]}`. Use `no_match` or `needs_clarification` instead when appropriate. The harness must enforce permissions, invoke the selected native skills and check the result.

## Plugin Management

Run `mukade plugins` to get the same snapshot as `list`. Start with discovery and review the plan before changing profiles.

| Command | What it does |
| --- | --- |
| `mukade plugins discover` | Finds candidate profiles and executables through Vago |
| `mukade plugins registry` | Reads saved targets, plugins, settings and revision |
| `mukade plugins snapshot` | Includes observed installations, jobs and the data folder |
| `mukade plugins status` | Reads sync state |
| `mukade plugins watch_status` | Reports local file observations. A disabled watcher can return `null` |
| `mukade plugins scan` | Refreshes installed copies and invalidates the previous plan |
| `mukade plugins resolve` | Refreshes source information, potentially over the network |
| `mukade plugins plan` | Prepares a plan from known builds and inventory |
| `mukade plugins check` | Refreshes and proposes operations. Inspect errors, blockers and warnings |
| `mukade plugins apply --input approval.json` | Applies the exact reviewed plan named by `{"plan_id":"PLAN_ID"}` |
| `mukade plugins recover_sync` | Attempts recovery of an interrupted sync |
| `mukade plugins sync_now` | **Applies eligible changes** to selected profiles even when automatic sync is off |

### Edit the registry

For each action below run `mukade plugins ACTION --input input.json`. Read `revision` from `mukade plugins registry` immediately before each edit. If another writer changed it, review the new state. Use `discover` to find the actual profile path and executable.

| Action | Example input | Effect |
| --- | --- | --- |
| `save_target` | `{"revision":1,"target":{"id":"pi-work","name":"Work","harness":"pi","root":"C:/Work/pi","executable":"pi","enabled":true}}` | Adds or changes a target profile |
| `inspect_plugin_source` | `{"plugin":{"id":"formatter","source":"owner/plugin","policy":"head","pinned_version":""}}` | Checks variants offered by a source |
| `save_plugin` | `{"revision":1,"plugin":{"id":"formatter","name":"Formatter","source":"owner/plugin","policy":"head","pinned_version":"","targets":[],"distributions":[]}}` | Saves a direct source. See [store inputs](plugins.md#command-line) |
| `select_plugin_target` | `{"revision":1,"id":"formatter","target_id":"pi-work"}` | Selects a compatible profile |
| `settings` | `{"revision":1,"auto_sync":false}` | Turns off automatic sync |
| `set_removal_policy` | `{"revision":1,"mode":"keep"}` | Keeps unselected installations |
| `remove_plugin` | `{"revision":1,"id":"formatter"}` | Removes the tracked plugin. Review the removal policy first |
| `remove_target` | `{"revision":1,"id":"pi-work"}` | Removes the profile from the registry |
| `import_registry` | `{"directory":"C:/Backup/plugins","include_ai":false}` | Previews a [registry import](projects.md#import-an-older-registry) |

### Instructions, builds and MCP

Use `mukade plugins ACTION --input input.json`. Adaptation can invoke a paid authoring agent. Register the factory MCP server only in a profile you trust with its tools.

| Action | Example input | Effect |
| --- | --- | --- |
| `custom_instructions` | `{"id":"formatter"}` | Locates the plugin's instruction folder |
| `open_custom_instructions` | `{"id":"formatter"}` | Creates the folder if needed and opens it |
| `adapt` | `{"id":"formatter","harness":"pi","budget_usd":2}` | Starts adaptation for a harness |
| `extract_plugin` | `{"id":"formatter","harness":"pi","folder":"C:/Exports/pi"}` | Exports a variant of a project-backed plugin |
| `mcp_status` | `{"target_id":"codex-work"}` | Checks a saved Codex or Claude Code registration |
| `install_mcp` | `{"target_id":"codex-work"}` | Writes the registration to that profile |
| `remove_mcp` | `{"target_id":"codex-work"}` | Removes the registration |

## Plugin Synthesis

Run `mukade plugins projects` to find the project ID. Read the current archive with `mukade plugins project --input input.json` and `{"id":"demo"}`. Supply its current `digest` when changing it. Keep a backup. An archive digest, registry revision and sync plan ID protect different operations.

For the following rows, use `mukade plugins ACTION --input input.json`. Creating a project, running an authoring job and simulating a prompt can call a provider. Verify the agent, credentials, permissions and costs first. Budget limits depend on the agent.

| Action | Example input | Effect |
| --- | --- | --- |
| `open_project` | `{"path":"C:/Projects/demo.mp"}` | Validates and lists an existing archive |
| `open_folder` | `{"path":"C:/Projects/demo.mp"}` | Opens the folder of a listed archive |
| `project_updates` | `{"id":"demo"}` | Checks upstream inputs |
| `create_project` | `{"name":"Demo","slug":"demo","author":"Team","folder":"C:/Projects","inputs":[{"source":"C:/Sources/review"}],"request":"Combine review instructions","budget_usd":2}` | Creates a project from a trusted source in an existing folder |
| `project_job` | `{"id":"demo","digest":"SHA256","operation":"harmonize","step":"patch","request":"Review conflicting rules"}` | Reconciles project inputs |
| `edit_project` | `{"id":"demo","digest":"SHA256","name":"Review kit"}` | Writes updated metadata |
| `rebuild_project` | `{"id":"demo","digest":"SHA256","step":"patch"}` | Rebuilds the project without AI |
| `models` | `{"harness":"claude-code"}` | Requests available authoring models |
| `simulate` | `{"id":"demo","task":"Review the parser","run":"trial-1"}` | Tests routing for a task |
| `cancel_simulation` | `{"run":"trial-1"}` | Requests cancellation of that active simulation |
| `extract_project` | `{"id":"demo","harness":"pi","folder":"C:/Exports/pi"}` | Exports an adapter to a fresh destination |
| `install_project` | `{"id":"demo","targets":["pi-work"]}` | Adds a verified build to Plugins. Review the sync plan next |
| `release_project` | `{"id":"demo","digest":"SHA256","init":false,"dry_run":true}` | Previews a release to the configured repository |
| `remove_project` | `{"revision":1,"id":"demo"}` | Unlists the archive and keeps its file |
| `delete_project` | `{"revision":1,"id":"demo"}` | **Deletes the project file.** Confirm the path and back it up first |

One-shot jobs wait for completion. In another terminal, use `mukade plugins jobs`. To stop an active job, send `{"id":"JOB_ID"}` to `mukade plugins cancel_job --input input.json`. Use the job ID from the listing. See [persistent clients](automation.md).

## Factory commands

Run from a working package with `sources.json` or supply `--manifest PATH` where supported. Try the [offline fixture](factory.md#check-the-example-without-an-ai-account) first. Use a disposable working directory, unused output paths and sources you have permission to reuse.

| Example | Effect |
| --- | --- |
| `mukade factory validate` | Checks consistency of the package |
| `mukade factory check-sources --offline-pins` | Checks local pins, licenses and identity |
| `mukade factory license-check ./source` | Examines license files |
| `mukade factory init --goal "Review code" REPO_URL ./review` | Creates a working package from a repository |
| `mukade factory intake SOURCE_ID` | Prepares evidence for one input |
| `mukade factory harmonize` | Prepares the combined analysis |
| `mukade factory review --adversarial` | Prepares a critical review |
| `mukade factory baseline --json` | Compares pinned versions with upstream |
| `mukade factory repin --dry-run SOURCE_ID` | Previews an updated pin |
| `mukade factory build --out ./release` | Builds variants |
| `mukade factory install --harness pi --home ./trial ./release/adapters/pi` | Installs a variant under a test home |
| `mukade factory marketplace REPO_URL ./catalog` | Generates marketplace data |
| `mukade factory mcp` | Starts the factory MCP server on stdio |
| `mukade factory agent --model MODEL review` | Runs a provider-backed review. Can incur charges |
| `mukade factory absorb --goal "Review code" --model MODEL REPO_URL ./kit` | Runs an AI-assisted import and build. Can incur charges |

### Evaluate routing

| Example | Effect |
| --- | --- |
| `mukade factory eval design --out coverage.json` | Prepares coverage guidance |
| `mukade factory eval check --cases cases.json` | Validates cases |
| `mukade factory eval prepare --cases cases.json --out trial.json` | Generates a trial without expected answers |
| `mukade factory eval score --cases cases.json decisions.json` | Scores collected decisions |

### Work with project archives

Replace `SHA256` with the digest of the archive you inspected. Keep the original file safe. A release without `--dry-run` can modify a remote repository.

| Example | Effect |
| --- | --- |
| `mukade factory project pack --out demo.mp` | Packages a working tree |
| `mukade factory project unpack demo.mp --out ./work` | Unpacks to a new directory |
| `mukade factory project extract demo.mp --harness pi --out ./pi` | Extracts one adapter |
| `mukade factory project info --summary demo.mp` | Reads metadata. Check `error` even on exit 0 |
| `mukade factory project version demo.mp` | Prints the project version |
| `mukade factory project verify demo.mp` | Verifies the package and build |
| `mukade factory project new --name Demo --slug demo --author Team ./work` | Initializes project metadata |
| `mukade factory project edit --expect-digest SHA256 --name Toolkit demo.mp` | Updates an existing archive |
| `mukade factory project commit --out next.mp --create --operation create ./work` | Builds and records a first version |
| `mukade factory project release --dry-run demo.mp` | Previews release steps |
| `mukade factory project migrate-store REPO_URL` | Prints a store workflow patch |
| `mukade factory project simulate-prepare --task "Review a diff" demo.mp` | Prepares a simulation context |
| `mukade factory project simulate-check --context context.json --answer answer.json demo.mp` | Checks a supplied answer |
| `mukade factory project simulate --task "Review a diff" --model MODEL demo.mp` | Runs a simulation through a provider. Can incur charges |
