# Changelog

One section per release, newest first: `## <version>` and what changed for whoever uses the app. The section of the
version the files hold is the release's notes on GitHub; the pull request into main is refused without it.

## 0.1.26

- **Quick launch** starts a harness in a project folder. Press **Ctrl+Shift+N**, or **Alt+1** to **Alt+7** to start from a specific harness. Pick one of your 20 most recent folders, type a path or browse, check the command and press **Enter**.
- Hold **Alt** in the Quick launch search to see folders and harnesses side by side in **Matrix**. Pin a folder, installation and options to **F2**, **F3** or **F4**. Options that skip approvals ask for **Launch once** every time.
- From Quick launch you can also peek at the last turns of a folder's latest session, resume it with **Shift+Enter** or review a hop to another harness.
- In **Sessions**, **Shift+S** opens Quick launch in the folder of the selected session. In **Harnesses**, **Launch in…** starts the copy you selected.
- `vago run` accepts `--cwd`, `--flag` and `--dry-run` to start a harness in a folder with chosen options, or only show the command.
- Adding or changing plugins while a sync is running waits for it instead of failing. If the sync changed the plugin you are adding, Mukade asks you to review the refreshed list.
- The desktop app uses Sigrid 0.0.85.

## 0.1.25

- Adding several plugins in a row takes less work. Mukade confirms each addition in its card and avoids scanning every profile again between additions.
- Removing Hermes after reviewing the uninstall no longer asks for a second confirmation.
- The desktop app uses Sigrid 0.0.83 for its window, icons and notifications.

## 0.1.24

- Opening a project in **Plugins → Projects** shows it at once. Its plugins sync in the background, and a notice says how it went. Checking plugins is faster too: Mukade reads each repository once per check and reuses the archives it has already verified.
- The session list opens faster, and long lists respond better. **Search everything** no longer reads every store again when you narrow the scope.
- A session you hop into Codex or OpenCode keeps its title.
- In **Chat**, switching rooms while messages load no longer loses part of the history. If a new room cannot be opened, the dialog says why.
- On Windows, a script that captures the output of `mukade chat start` no longer waits forever. Adapting a plugin and simulating a project now work with Claude Code and Codex installed by npm as `.cmd` launchers.
- `mukade ask remote` refuses a saved profile whose `extra_body` overrides fields Mukade sets itself, such as the system instructions, and names the field. Remove it with `endpoints add --replace`.
- On macOS and Linux, starting a harness from **Harnesses** passes its settings to the terminal. On Linux it uses the terminal in `TERMINAL` or the first one it finds.
- Mukade reads damaged or hostile session files more safely: it limits their size and does not follow network paths written in them. On macOS and Linux, only you can read the chat database and the harness configuration files that chat writes.
- The desktop uses Sigrid 0.0.77.

## 0.1.23

- Opening a collection in **Plugins → Projects** no longer leaves you with two plugins of the same name. If **Sync** had already installed the collection's single package on a profile, the original plugins and their coordinator replace it there, without asking first. A notice names the profiles.
- The replaced package stays in **Library** with no profile selected, so you can choose it again.
- If a profile already has both copies, Mukade keeps them and warns about the duplicate. Remove the one you do not want.

## 0.1.22

- `mukade ask remote --mcp` with a saved profile no longer fails with "the provider answered HTTP 400" when the answers of the tools together outgrow the model's context window. An answer that does not fit is replaced by a note that asks the model for less, and the run goes on with what it has read. If the window is full and the model keeps calling tools, the run stops and says why.

## 0.1.21

- The window has four places: **Sessions**, **Chat**, **Harnesses** and **Plugins**. Search everything, Settings and Help are at the end of the title bar.
- A session opens beside the list with the tabs **Overview**, **Conversation**, **Raw** and **Ask**. **Resume** and **Hop** stay in the same position. The conversation keeps its place and its search while you use another tab, and your questions in **Ask** stay with their session until you close the window.
- **Plugins** brings together **Library** (your plugin list), **Workflows**, **Projects** and **Activity**. In **Harnesses**, the filters and **By harness** are in the sidebar.
- In a narrow window the list and the open session take turns. Choose **Sessions** to go back to the list. To fold or unfold the subagents of a session, use the Left and Right arrow keys.
- Following a live session no longer moves you away from the search result you are reading. **Reload** keeps your place in the list.
- The desktop uses Sigrid 0.0.66.

## 0.1.20

- **Plugin workflows** now lists the goals saved for each harness profile. Search by goal, skill or shortcut. Filter by **Paused** to see which workflows need attention and why.
- Open a goal to edit its exclusion and reorder its steps by dragging, using the keyboard or choosing **Move up**. Preview the instructions before approving changes.
- Package projects open with a searchable list of capabilities. Choose an input to see what it contributes. Switch to **Decision graph** to trace dependencies without losing the selected example or running a simulation again.
- The desktop uses Sigrid 0.0.65. The guides and architecture decisions now separate profile workflows, plugin installation and package authoring.

## 0.1.19

- Open a trusted collection in **Plugin workflows** to add its sources and its own coordinator to **Sync**. Mukade installs eligible items on enabled profiles and shows what changed or needs attention.
- Describe what you want in your own words. The project's plugin supplies goals, exclusions and ordered steps through each harness's activation mechanism. Project workflows need no global Codex `AGENTS.md` entry. Some hosts ask for permission to load hooks.
- Original plugin and skill files stay intact. Mukade keeps host adapters separate and prepares missing formats for standalone skills and selected marketplace entries. Manual commands stay out of automatic workflows.
- Sync respects excluded sources and personal workflow edits on each profile. Changing a workflow updates the coordinator while the original skills keep their files and paths.

## 0.1.18

- In **Native workflows**, link a goal to an ordered set of installed skills. Your assistant can then recognize the goal without you naming the skills. Add exclusions and shortcuts or use **Draft with AI** to propose a workflow for review. Your plugins keep their original names.
- Set session rules separately from tasks. Codex receives them when you sync and start a new session. In Claude Code, an optional `PostToolUse` hook can repeat approved rules after a skill loads. If a skill changes, Mukade pauses affected workflows until you review it again.
- Resume a saved session in the current terminal with `mukade resume`. In chat rooms, you can choose when a newly launched agent takes its first turn, track interrupted launches and see which direct messages still need an answer.
- `mukade-plugin-cli` now handles plugins and projects. The previous `muro` command, older scripts and existing `.mp` archives remain supported.
- On Windows, the factory now finds harnesses installed as `.cmd` launchers and uses the repository folder name for a new project, even when its path contains spaces.

## 0.1.17

- Newly built plugins show the project name and use its slug for the main MCP server. For example, MCoder now exposes `coordinate` on `mcoder`. Update saved permissions and scripts that use `mcoder-coordinator` when you upgrade the plugin.
- On Claude Code and Antigravity, a separate server for packaged tools uses the suffix `-tools`. For MAds, move advertising tool permissions from `mads` to `mads-tools`.
- Older packages keep their original server names when Mukade combines their skills to fit a host's limit.

## 0.1.16

- The README now opens with everything Mukade does: sessions read in nine harnesses and continued in another, local and API models, multi-agent chat rooms, harness installations, and building and syncing plugins and skills.

## 0.1.15

- Pre-configure remote endpoint profiles with their API keys in `endpoints.vault`, an encrypted file in the data folder. Save one with `mukade endpoints add NAME --vault --key-stdin`, which asks for the key without showing it. The [profile vault](https://github.com/acaprino/mukade/blob/v0.1.15/docs/usage/remote-models.md#keep-profiles-and-keys-in-the-vault) opens on any computer with the passphrase in `MUKADE_VAULT_PASSPHRASE`, so it travels with a portable folder.
- With the passphrase set, `ask remote`, `models remote` and `chat remote` use a vault profile as any other, and `mukade endpoints list` marks it with `"vault": true`. Without it the vault stays sealed and the profiles of `endpoints.json` work as before.
- Change the vault's passphrase with `mukade endpoints passphrase`. A copy of the vault made before keeps the old one.
- Mukade takes the passphrase out of its environment when it starts, so the harnesses, MCP servers and terminals it runs never see it.

## 0.1.14

- Give `mukade ask` a system prompt with `--system` or `--system-file`, for remote endpoints and for [local harnesses](https://github.com/acaprino/mukade/blob/v0.1.14/docs/usage/ask-and-models.md#system-prompt). Claude Code, Codex, OpenCode, Pi, Hermes Agent and DeepSeek Harness add it to their own system prompt; Antigravity CLI gets it ahead of the prompt. `system.mode` in `mukade harnesses --json` says which.
- Route an endpoint profile with `--extra-body`, such as OpenRouter's `{"provider": {"ignore": ["alibaba"]}}`, to [choose the provider](https://github.com/acaprino/mukade/blob/v0.1.14/docs/usage/remote-models.md#choose-the-openrouter-provider) that serves a model. `reported_provider` in the `--json` answer names the provider that answered.
- Save a profile with `--system-mode prepended` for a model that refuses or ignores the system role: the system prompt goes ahead of the first user message.
- Plugins and plugin projects have their own `muro` command, installed beside `mukade`. `mukade plugins` and `mukade factory` keep working, and so do `mukade-plugins` and `mukade-synthesis`.
- A plugin sync or Check now runs to its end instead of stopping after five minutes, and you can quit Mukade while a sync runs in the background.

## 0.1.13

- Press **Ctrl+Shift+F** to [search across languages](https://github.com/acaprino/mukade/blob/v0.1.13/docs/desktop.md#multilingual-search) in Help, chat, session listings and the open conversation. Search runs locally with BM25 and a bundled 138 MB multilingual model. Put a phrase in double quotes for a literal match.
- In a conversation, use **Ctrl+F** to find a loaded turn. Choose **All** to include earlier turns, then use **Enter** and **Shift+Enter** to move between results. Open **Ask** to review the excerpt before sending a question to a supported harness.
- When you choose **Resume** on a Claude Code subagent, Mukade offers the command to reopen its parent session when the parent is known.
- In **Chat**, open **Swarm** to inspect [agent roles and permissions](https://github.com/acaprino/mukade/blob/v0.1.13/docs/usage/swarm.md) and change roles as the room host. Follow assignments and replies in **Replay**. Filtering messages keeps the full task history available.
- Press **F1** for the English offline manual. Find [CLI examples](https://github.com/acaprino/mukade/blob/v0.1.13/docs/usage/examples.md), explore the swarm diagram and prepare PowerShell or Bash commands to review and copy.
- The Windows installer and portable ZIP include [two standalone plugin commands](https://github.com/acaprino/mukade/blob/v0.1.13/docs/usage/plugin-cli.md). Use `mukade-plugins` to manage plugins and `mukade-synthesis` to work with projects. Existing `mukade plugins` and `mukade factory` commands still work.

## 0.1.12

- Follow the [quickstart](https://github.com/acaprino/mukade/blob/v0.1.12/README.md#quickstart) to copy a Claude Code session into Pi and inspect it before you resume.
- The [user guides](https://github.com/acaprino/mukade/blob/v0.1.12/docs/usage/README.md) walk through querying a local model, bringing agents from different harnesses into one chat, combining plugins and skills into a single plugin, and syncing it across profiles.
- Look up commands and options in the [CLI reference](https://github.com/acaprino/mukade/blob/v0.1.12/docs/usage/commands.md) or download the [Italian user manual](https://github.com/acaprino/mukade/blob/v0.1.12/docs/manuale-utente.md) for offline access to the desktop and command-line instructions.

## 0.1.11

- Open **Plugin Synthesis** (formerly **Projects**) to create or update a plugin. The desktop app
  now uses Sigrid for its window, command palette and theme.
- You can add a source that declares no license. Leave out `--license` during intake and the factory
  records `NOASSERTION` and keeps the source notices. Check your rights before redistributing it.
  The factory still checks declared licenses and rejects conflicting terms.
- Plugin packages now include local CommonJS helpers when a hook loads a JavaScript file with
  `require()` and omits the `.js` extension.

## 0.1.10

- Open **Projects** to create a plugin from skills and repositories or continue working on a Muro `.mp` file.
  Review the inputs and decisions, harmonize changes with an AI agent, simulate a request and install the
  result through **Plugins**. **Rebuild (no AI)** keeps the decisions and any custom coordinator.
- Run `mukade factory` for the project, build and MCP commands. The Windows installer and portable package
  include the factory and its private tools. Plugin stores can use Mukade to verify their packages and
  resume an interrupted release without moving its tag.
- **Moving from Muro** — Back up the registry, project files and sources. Preview the import with
  `mukade plugins import_muro` before confirming it. The import copies instructions and keeps project files
  at their existing paths. Check the paths, profiles and MCP registrations before removing Muro.
  Imported profiles start disabled. See the [migration guide](https://github.com/acaprino/mukade/blob/v0.1.10/docs/usage/projects.md#move-a-muro-registry).
- Claude Code profiles now keep separate plugin folders. You can adopt an existing copy, turn it off
  without updating it, and disable a profile even when its launcher or folder is gone.
- Remote requests support the built-in genai 0.7.7 providers and a local models.dev registry.
  Mukade checks turn structure and reasoning budgets before running MCP actions.

## 0.1.9

- On Windows, **Plugins** accepts recognized npm launchers for Codex and Claude Code and shows both npm and native installations when they share a profile. Mukade checks that a portable launcher uses the profile you selected before syncing.
- An open plugin review pauses automatic changes even when the window is hidden in the tray. Starting Mukade again on Windows brings back the existing window for the same data folder. If you disable sync from the command line while the window is hidden, the tray icon stays available until you reopen it.
- **Harnesses** checks which profile a running program uses and detects working directories and quoted paths with spaces or Unicode on Windows. Clean, Reset and Uninstall have additional safeguards for shared folders, other installations and interrupted operations.
- Managed portable copies keep their plugin selections and installation receipts when Mukade can verify the move. You can adopt a copy of the same plugin on another profile. The sync table shows when a deselected copy is still installed.
- **Upgrading from 0.1.8** — Back up your data and use **Repair** before moving an older portable copy. If you already moved it, use **Scan folder**, follow any **Repair** prompt and refresh the plugin inventory. Use separate data folders if you also run 0.1.8. The older version can propose a second installation after a move.
- The portable launcher updates supported internal configuration paths and Codex and OpenCode session paths after a move. Pi transcripts stay unchanged. A Pi session for a project inside the moved folder still needs its original working directory.

## 0.1.8

- Open **Harnesses** or run `vago` to install, update, repair, clean, reset or uninstall a supported harness. Preview the changes first. Reset permanently erases the selected profile, including sessions and local logins. Uninstalling a portable copy deletes its folder and profile. Portable copies can also roll back to the previous program version.
- In **Plugins**, enable **Keep syncing in the system tray** to continue hourly checks for selected plugins after closing the window. Automatic sync is off by default. Choose **Quit Mukade** to stop background checks.
- Use `mukade ask remote --mcp … --vision` to let a vision-capable model see PNG and JPEG images returned by your tools. This works with OpenAI Chat Completions, OpenAI Responses and Anthropic Messages. Without `--vision`, the model continues to receive text placeholders.
- Images go to the selected endpoint on the next turn only. Mukade keeps the tool history and checks the file format, dimensions and size before sending an image. Use `--max-vision-bytes` to lower the 128 MiB limit for a run. Mask sensitive pixels and remove private metadata before returning screenshots.
- Mukade blocks recognizable image data in text and reasoning, keeps raw images out of SDK traces and preserves unrelated structured fields. Large captions no longer delay cancellation.
- Remote asks reject blank or duplicate tool call IDs before running the batch. Failed runs keep token counts from empty answers and truncated tool calls when the provider supplies them.
- Rust callers using `RemoteAskOpts` can set `vision` and `max_vision_bytes` or use `..Default::default()`. Callers supplying an MCP connection directly to `ChatClient` should use the rmcp 3.15 `ClientConfig` service type.

## 0.1.7

- `mukade ask remote --mcp --json` that fails no longer loses what the run did: out of `--max-tool-rounds`, past `--timeout`, with a tool's server gone or with an answer that breaks `--schema`, the failure object carries `usage`, `tool_rounds`, `tool_calls` and `duration_ms` beside `error`, as an answer does.
- Each entry of `tool_calls` in `mukade ask remote --mcp --json` now says why a call failed: `error` holds what the model was told (credentials masked, at most 1 KiB) when `is_error` is true.
- Mukade is now three command lines beside one window. `mukade.exe` keeps the sessions (list, dump, hop, handoff,
  `serve`) and asks a harness (`ask`, `models`). It is built without the chat and the remote endpoints, so it is
  smaller. `mukade-chat.exe` is the chat and the remote endpoints (`mukade-chat status` is `mukade chat status`;
  `mukade-chat endpoints …`). It also holds Mukade's session library, so it is the larger of the two. Nothing you run
  changes: `mukade.exe` hands `mukade chat …`, `mukade endpoints …`, `mukade ask remote …` and `mukade models remote
  …` to the `mukade-chat.exe` beside it, so keep the four programs of the release in one folder. A host that talks to
  `mukade serve` sends the `chat_…` operations to `mukade-chat --serve`.
- Codex and Hermes Agent in a chat room: after this update, run `mukade chat trust codex` and `mukade chat trust
  hermes` once. `mukade-chat.exe` now runs the chat's hooks and Hermes's plugin. Codex trusts a hook by its content,
  so the trust you gave the old hooks does not cover the new ones. Hermes's plugin names the program and mukade's
  version, so you must trust it again after every update. Until you do, `mukade chat launch` tells you so for Codex
  and refuses a Hermes launch (`not_installed`, exit 2).
- The Harnesses page lists every copy of each harness on this computer, system and portable, as Vago's window did: its version, its size, whether it is the active one. A copy opens its details beside the cards (its home and what it holds, its login, who shares it, what stays outside it). **Check for updates** asks each harness's release feed for its latest version, and **Scan folder** also registers the portable copies it finds.
- Vago is now part of Mukade: one repository, one release, one window. The release carries `vago.exe` beside `mukade.exe`, with the same commands as before (`vago list`, `describe`, `scan`, `versions`) and the same JSON schemas; its version is now Mukade's. Portable copies keep their `vago-portable.json` marker.
- A new **Plugins** view keeps a list of plugins in sync across the harness profiles you choose: add a plugin from a folder, a Git URL or `owner/repository`, choose the profiles to install it on and how it updates (latest release, latest commit or a pin), review the changes and apply them, or turn on automatic sync (off at first). `mukade plugins` does the same from the command line. See `docs/usage/plugins.md`.
- The installer stops the chat service of the installed version before it replaces the programs, and the uninstaller before it removes them (`mukade-chat stop`, or `mukade chat stop` for a version before this one): an update no longer finds the programs held by the service, and the window no longer meets a service of another version after it. Rooms and messages stay; start the service again after the update. Agents launched into a room and an open window still hold `mukade-chat.exe`: close them before you update.
- `mukade ask --no-tools` takes after `--` only the harness options known to give the model no tool, and refuses any other (exit 2, `kind: invalid`), a positional argument too; the message names the argument and what the harness takes. Until now it refused a list of known dangerous ones, and a review found ways around it on every harness. `mukade harnesses --json` lists what each harness takes in a new `args` key of `no_tools`.
- Codex CLI with `--no-tools` sends approvals to no one: with automatic review turned on in the user's config, `apply_patch` could write files outside the read-only sandbox. Every feature `codex features list` shows on that is not known to be tool-free is disabled too, so a tool feature turned on in the user's or the project's config stays off.
- DeepSeek Harness with `--no-tools` disables every plugin of its profile except those known to offer no tool: plan mode, sub-agents and the code executor's `run_code` were left on before. A group goes with the plugins it holds; a row with no id is refused.
- Codex CLI with `--no-tools --session` refuses a thread that does not say whether it was started without sub-agent tools.
- What `--no-tools` reads before the run stops when mukade is asked to stop, and works with a relative `--<harness>-exe` and `--cwd`. Every read and the run share one deadline, `--timeout`: before, each read had a `--timeout` of its own, and a run could last several times longer. A read that would start after a stop or past the deadline is not started (exit 4, `kind: interrupted` or `timeout`, the deadline named).
- Claude Code with `--no-tools` passes a settings file of mukade's (`--settings`) whose `env` sets `CLAUDE_CODE_EXTRA_BODY` to `{}` and `CLAUDE_CODE_DISABLE_ADVISOR_TOOL` to `1`, and sets both in the run's environment: a request body with tools, from the environment or from the user's or a project's settings, and the advisor, reached the model before. Managed settings outrank mukade's: the run is refused (exit 2) when the managed settings files, their drop-ins, the registry's policy or the cached server-managed settings give a tool back, start a policy helper or cannot be read, and on macOS whenever a configuration profile sets Claude Code's policy. `--json-schema` (it adds a StructuredOutput tool) is no longer taken after `--`.
- A session whose last line a hard kill cut inside a character (an accent, an emoji) can be read again: the cut line is kept as unfinished, as a line cut after plain text already was. Before, the whole session failed with "stream did not contain valid UTF-8".
- On Windows, Mukade no longer takes Claude Desktop's `Claude.exe` in `WindowsApps` for Claude Code when it comes first on `PATH`: the Harnesses page, `ask`, `models`, summaries and resume commands run the next `claude` on `PATH`, as the list of copies already did.
- Check for updates finds Hermes Agent's latest release: it read one page of tags in no useful order, found no release among Hermes's rc, canary and date tags, and then said every harness was up to date. It now reads every `v` tag and takes the newest, and a feed with no release says so as an error.
- A portable copy whose folder was deleted or moved can be forgotten: **Forget copy** in its details on the Harnesses page, or `vago forget <folder>` (schema `vago.forget/1`). Before, it stayed listed as Missing until `portables.json` was edited by hand. Scanning its folder lists it again.
- Hermes Agent with `--no-tools` refuses (exit 2) a prompt holding `@file:`, `@folder:`, `@git:`, `@url:`, `@diff` or `@staged`: Hermes expands them before the turn whatever the toolsets, reading files, running git or fetching a page.
- The window gives the focus back when a dialog closes (Hop, Settings, Exported…): to what opened it, else the current session. It went to nothing before, so the next key did nothing. The Hop dialog keeps the focus on Cancel while it loads.
- Where the details are not docked beside the list (a window under 1000 px), the Sessions list has a **Details** button: Hop, Export and Resume were reachable only with D or the palette.
- On a narrow window the Chat room's filters fold into one **Filter** row (Ctrl+F unfolds it), and the room's messages get the room: they were 0 px tall at 390 px.
- Claude Code with `--no-tools` no longer reads a file or a folder named with `@` in the prompt: `@~/.ssh/id_rsa` or `@../other-project/` reached the model, read before the request although the model had no tool. mukade's settings now deny `Read`, `Bash`, `Glob` and `Grep`, and the `@path` stays text.
- Pi with `--no-tools` also passes `--no-extensions` (a user's extension could add tools to each request) and `--agent-dir` with the folder whose `models.json` mukade checked; Pi 1.6 does not know `--agent-dir` and stops. The run is refused (exit 2) when a model's `samplingParams` in `models.json` hold anything but sampling parameters, when that file cannot be read, and when the session to continue was made with tools (Pi declares them to the model again). Pi's options after `--` take their value only as the next argument: `--model=x` is refused, as Pi handed it to its extensions.
- Hermes Agent with `--no-tools` reads its plugins and configuration first, with Hermes's own commands, and refuses the run (exit 2) when a plugin that is not Hermes's own is installed or a folder is in its plugins folder, when a custom provider or an auxiliary task has an `extra_body`, when the turn would run in Codex's app-server, when `HERMES_TUI_GATEWAY_URL` is set, when `gateway.lock` is a link to another home's, and when a gateway already serves the home (stop it with `hermes gateway stop`). A `--no-tools` run starts its own gateway and mukade stops it after the run. `--image`, `--run-budget` and `-v`/`--verbose`, which Hermes's gateway refuses, are no longer taken after `--`.
- OpenCode with `--no-tools` reads its whole configuration first (`opencode debug config --standalone`) and refuses the run (exit 2) when a plugin would load, when a provider the run may use, or one of its models or variants, has a request body (`options.body`, `options.extraBody`) or a setting mukade does not know to be harmless (OpenRouter's web plugin, Alibaba's search), when a configuration file defines `mukade-no-tools`, and when `OPENCODE_MODELS_PATH` or `OPENCODE_MODELS_URL` is set. A `mukade-no-tools` under `agents` in the caller's `OPENCODE_CONFIG_CONTENT` is taken away.
- DeepSeek Harness with `--no-tools` reads the profile again with its patch and refuses the run (exit 2) if dsh would still mount a plugin it does not keep, or run a `!!js` expression the profile as dsh ships it does not hold. A row marked as a group, a row whose id is not a plain string (a number, `null`, an escaped string), and a patch path, `DSH_HOME`, home or run folder with a line break are refused too. `dsh-hmr`, which reloads the profile when a patch changes, is disabled with the tools.
- A setup file `--no-tools` reads (Claude Code's managed settings, Pi's `models.json`) that is not a regular file (a FIFO held mukade past `--timeout` and Ctrl+C), is over 16 MiB or is not UTF-8 refuses the run at once, as does a Pi session to continue that is not a regular file.
- `mukade harnesses --json`: each option of `no_tools.args` that takes a value has an `equals` key, `false` where the harness reads the value only as the next argument (Pi).
- Known limits of `--no-tools`, written in the docs (ask and models, "What `--no-tools` trusts"): code the user installed in the harness's home (a DeepSeek Harness profile's bundles and `node_modules`, Hermes's `.env`, hooks and bundled-plugins folder, OpenCode's provider packages) can still add a tool, and mukade does not check for it.
- On Windows, `mukade chat …` and `mukade ask remote …` no longer return to the prompt at the first Ctrl-C while
  `mukade-chat` is still leaving the room or stopping the service: `mukade.exe` now waits for it and ends with its
  exit code.
- A chat service started before an update keeps running until it is stopped. `mukade chat status` and `start` now add
  a `message` when it is another version, and the window's Chat view shows a warning with Stop the service beside it.
- The window's Stop of the chat service no longer leaves a defunct process behind on Linux and macOS.
- `mukade-chat --identity` now says `mukade-chat` instead of `mukade`. `mukade --version` and `mukade-chat --version`
  (or `-V`) print the program's name and version. A release build records its commit in `--identity`.
- `mukade-chat --help` now first explains its own forms: `--serve` answers the window, and `serve` runs the chat
  service.
- `mukade chat trust codex` now names the Codex program it could not start, and why.
- `mukade-chat.exe` and `vago.exe` now have Mukade's icon, like `mukade.exe`.
- The chat guide and `mukade chat --help` now say plainly that any program of your user can use the host's commands,
  an agent with a shell included.
- If a hop or an import stops unexpectedly, the window now says its outcome is unknown and asks you to check the
  destination before writing again. Before, it called the write failed and offered Try again, which could leave a
  second copy of the session.
- The Hop and Import dialogs have more fields under More options: the folder the session is filed under (a full path),
  the destination's model, its provider and its version. Writes that some destinations refused from the window can now
  be finished there: OpenCode without a provider in its configuration, DeepSeek Harness for a session from another
  machine, Codex when its program is not found. Each field names the command-line option the refusal asks for
  (`--cwd`, `--model`, `--model-provider`, `--dest-version`). `mukade serve` takes them as `cwd`, `model`,
  `model_provider` and `dest_version`.
- Antigravity CLI: a conversation in a store other than agy's own (a scanned copy, or `MUKADE_AGY_HOME` elsewhere) is
  no longer offered a Resume that agy cannot do. The receipt and Resume say why, and a `--resume-prompt` into such a
  store is refused before anything is written (exit 2).
- A subagent session whose write has an unknown outcome is no longer reported as 'not written'. The loss line and the
  warning say it may be in the destination and name the session id to look for. The error begins `a subagent session
  may be written, check the destination:` (exit 5).
- Each handoff writes a note file of its own, `mukade-data/handoffs/<harness>-<id>-<time>-<tag>.md`, whole or not at
  all. Before, two handoffs of one session rewrote the same note, and both agents read the last one.
- In the window, a hop or an import whose manifest could not be saved, or whose hop registry record could not be
  written, now says so in its receipt's warning. A registry file that is damaged is kept as `.corrupt` beside a new
  one instead of turning the registry off for that session.
- `mukade serve` answers a malformed request with its id when it has a numeric one, so the caller is not left waiting.
  It refuses a line longer than 16 MiB and runs at most 32 requests at once.
- The list of portable copies that `vago scan` and the Harnesses page's **Scan folder** register is now kept in
  Mukade's data folder (`mukade-data\portables.json` beside the programs, or in `MUKADE_DATA_DIR`), not in
  `%LOCALAPPDATA%\Vago`: a portable Mukade leaves nothing in the user profile. The list an earlier version kept there
  is carried over the first time and left where it was. `VAGO_PORTABLES_FILE` still names another file. With a
  relative `MUKADE_DATA_DIR`, `vago scan` and `vago forget` refuse and say what to set, and `vago list` warns, instead
  of keeping no list without a word.
- `vago scan` finds portable copies kept under folders named `cache`, `tmp` or `versions` (it used to skip them
  silently at any depth); only `node_modules`, `.git` and `target` are left out. A marker that names a harness vago
  does not know is a warning instead of a copy registered and never shown; Mukade still recognizes a portable copy of
  the VS Code Copilot or Antigravity IDE stores.
- Check for updates reads only the release feeds of harnesses with a copy on this computer, and only the `dist-tags`
  of an npm package: Codex's check downloaded its whole 6.7 MB package document and could time out on a slow
  connection. A harness with no copy shows no latest version.
- `vago versions` no longer offers Codex's per-platform builds (`…-win32-x64`) as versions, and orders pre-releases by
  number (`rc.10` after `rc.9`). A registered copy whose folder is gone keeps its install method `portable`. The note
  of a moved portable folder no longer promises that its launcher fixes the paths inside it.
- OpenCode with `--no-tools` turns off every MCP server of its configuration for the run: their tools were denied, but
  local servers were still started and remote ones connected to. With OpenCode 1, the run is refused (exit 2) with the
  version `--no-tools` needs (OpenCode 2, `@opencode/cli`), instead of OpenCode's help text.
- The Harnesses page reads a relative `OPENCODE_DB` under OpenCode's data folder, as `mukade harnesses` and OpenCode
  do; it looked beside the window's working folder and found nothing. `mukade list <harness>` without the store
  variable now names the default store `mukade harnesses` reads and the variable to set.
- `mukade list` and the Sessions page mark a Claude Code, Pi or Codex session file that a read would refuse (a line
  that is not UTF-8 or not JSON before its last one) as unreadable, with the reason: it was listed as an untitled
  session that failed only when opened.
- On the Harnesses page the card's Update badge now compares the binary Mukade runs with the latest version, and an
  old bundled or shadowed copy no longer raises it. The copy Mukade runs is marked 'Mukade runs this', also when the
  program on PATH is a link (Claude's native installer, npm, Homebrew).
- A harness whose program is not on PATH but has installed copies now says 'not on PATH' and that Mukade runs none of
  them, instead of a red 'not found' above working copies. A card with a copy that needs attention says 'Attention'.
- A MUKADE_*_EXE that names a missing file is no longer shown as configured. The window says 'no such file', and
  `mukade harnesses` says 'configured, no such file'.
- The home a harness left behind after its program was removed is listed again ('Home only') and opens its details.
  Portable copies whose marker names no known harness appear in an 'Other portable copies' card.
- If Mukade's command line is missing or cannot list the harnesses, the Harnesses page says so above the copies the
  finder still lists, instead of hiding them.
- Scan folder and Scan this computer now register with the finder the portable copies Mukade found, including those
  inside tmp or cache folders or deeper than the finder looks. A scan now reports a damaged or newer portable marker
  that it skipped.
- The Harnesses page has a filter (Ctrl+F) over harnesses and copies by name, method, state, version or path. U checks
  for updates, D shows or hides a copy's details, R also re-reads the binaries and copies there, and Escape closes the
  details when they cover the page.
- A release feed that could not be read is now reported in words, with the time of the check, and the raw answer is
  behind a disclosure. The status row shows the check while it runs and no longer keeps it after a check is replaced
  by another reading. Settings › About names the harness finder (vago) in use, with its version and path.
- The Chat view keeps room for the room's events at the window's minimum size: the four actions under every view fold
  into one Actions menu, the message's recipients are a To menu in the composer, and the filters fold into a Filter
  row.
- A hop's or import's receipt, and its failure, are no longer covered by a notice: the result stays in the dialog and
  in the status row. Joining or leaving a room is said in the status row, without a notice over the composer.
- After a hop or an import, the session counts in the sidebar, the status row and Harnesses include the new session
  whichever button closes the receipt.
- The receipt warns when the same unchanged session was already written into that destination (a second copy), and
  when the hop registry could not record the write. `mukade serve` hop and import receipts carry `earlier` and
  `registry_error`.
- While a write's outcome is unknown, Hop and Import reopen that write until you confirm you checked its destination,
  instead of showing a form that would not run.
- A failed hop offers Try again with its choices kept, as a failed import does; an import's wait no longer says that a
  hop cannot be stopped.
- The hop dialog's Compaction is a select, so no option is cut off.
- Dates and times follow the app's language and use one 24-hour clock everywhere (lists, the feed, the reader,
  details).
- The time on the chosen session row is readable in light mode.
- When Mukade's background process ends, the message names it without its folder and says how it ended (exit code, or
  the signal that killed it).
- The window's Launch dialog offers every harness the command line launches, DeepSeek Harness and Hermes included.
  Harnesses are now picked from a list showing each harness's mark, and the dialog says that Hermes needs `mukade chat
  trust hermes` once.
- Launching an agent from the window needs the folder the agent works in. A folder that does not exist is refused, so
  a typo no longer starts the agent (or Antigravity's project hooks) in the window's own folder. The dialog shows the
  launch as the equivalent `mukade chat launch` command.
- When another program has taken the port the chat service used last, the window's chat says so and offers Start on a
  new port. `mukade chat start` reports this case as `port_unavailable` (exit 4, as before).
- The chat explains why a message or a room action failed in plain words, without the service's internal codes such as
  `secret_refused:` or `room_state:`.
- Counts read correctly in the singular: `1 member`, `1 event`, `1 session`, `1 message`, in the rooms, the sidebar,
  the search, the status row and after an export.
- A request the window sends to the command line, other than a hop, an import or a folder scan, now gives up after 5
  minutes without an answer and says so, instead of waiting forever. The command line keeps running for the next
  request. Folder scans wait until they finish, however long a large folder on a slow disk takes.
- When the window cannot be restored, Mukade now closes at once instead of waiting for a running hop or import. The
  command line still finishes that write.
- Scanning folders for portable copies at the same moment, in the window, with `vago scan`, or both, no longer loses
  registered copies. When `vago scan` and `vago forget` change the registry, they take turns through a
  `portables.json.lock` file beside it. A scan that finds nothing new writes nothing.
- A legacy `sandboxes.json` the window cannot read is reported once, not at every start.
- Output from the command line that is not valid UTF-8 no longer cuts the window off from it.
- The window's page can no longer open file dialogs directly. It opens them through the window, as before.

## 0.1.6

- `mukade ask --no-tools` now covers every harness. Hermes Agent runs with no toolset (`--toolsets=`), DeepSeek Harness with every tool and MCP plugin of its profile disabled, Pi with `--no-mcp` too. Codex CLI runs with every tool feature and MCP server disabled and a read-only sandbox, marked partial: the tools its model catalog gives (`apply_patch`, code mode's `exec`) remain. Antigravity CLI is refused (exit 2) with the reason.
- A harness argument after `--` that would give a tool back under `--no-tools` (`--tools`, `--agent`, `--toolsets`, `--profile`…) is refused (exit 2) instead of passed on.
- `mukade harnesses --json` says for each harness whether `--no-tools` runs it, in a new `no_tools` key (`supported`, `partial`, and `how` with `remaining`, or `reason`).

## 0.1.5

- Hermes Agent joins chat rooms: run `mukade chat trust hermes` once to install and enable mukade's plugin with Hermes's own commands, then `mukade chat launch hermes --room <name>`. It receives the room's messages with each turn, answers with the room's tools, and with `--listen` wakes when a message is addressed to it.
- DeepSeek Harness joins chat rooms with `mukade chat launch deepseek_harness`.
- Ctrl+C ends a launched instance that is waiting for the room, with nothing left running.
- The desktop app's agent chat and session handoff are clearer.
- Tested on Windows 11: the seven harnesses' whole lifecycle, the desktop app in its window, and Antigravity CLI in session hops with every other harness.

## 0.1.4

- `mukade harnesses --json` writes its inventory as compact JSON on one line. Muro and other JSON clients continue to read the `mukade.harnesses/1` schema.

## 0.1.3

- Listed each supported harness in the README with its logo, CLI ID, and session read/write support.

## 0.1.2

- Rewrote the README around the first session handoff and added light and dark screenshots of a fictional session.
- Updated the desktop toolkit dependency to Sigrid 0.0.30.

## 0.1.1

- Strict structured output for `mukade ask remote`: `--schema <file|{json}>` (with optional `--schema-name <name>`,
  default `response`) constrains the answer to a JSON Schema across `openai-chat`, `openai-responses` and `anthropic`,
  and checks that the returned text is valid JSON matching the schema's root `type` and `required` fields (exit 4 on
  mismatch or truncation).
- MCP tool-calling loop for `mukade ask remote`: repeatable `--mcp <url|file.json|{json}>` connects to Streamable HTTP
  and local stdio MCP servers (supporting both `mcpServers` maps and single server entries), exposes their tools to the
  remote model across multi-turn rounds up to `--max-tool-rounds <n>` (default 20, max 200), preserves provider
  reasoning/thinking blocks across rounds under `--effort`, and reports `tool_rounds` and `tool_calls` in `--json`
  output.
- Remote MCP security and lifecycle safeguards: credentials stay in environment variables (`bearer_env`, `headers_env`),
  non-loopback plain HTTP with credentials or `headers_env` is refused, spawned stdio servers do not inherit sensitive
  LLM/HTTP auth environment variables, configured secrets are redacted from tool outputs and withheld if echoed, tool
  results are bounded to 256 KiB, and Ctrl+C/`SIGTERM` cancels in-flight MCP calls and terminates stdio child process
  trees cleanly.

## 0.1.0

- `mukade ask <harness> <prompt>` sends one prompt to a harness's own program, headless, and prints its answer, as
  text or as JSON with the session it was kept in, the model the harness reports, the tokens and cost it counted.
  Choose the model, provider, effort and session, keep nothing in the harness's store with `--ephemeral`, offer no
  tools with `--no-tools`, pass any other setting after `--`. Claude Code, Codex CLI, OpenCode, Pi, Hermes Agent,
  DeepSeek Harness and Antigravity CLI can be asked; an option a harness cannot honour is refused, never dropped.
  `ask` reports the tokens of the run alone (including continued Codex or Hermes sessions) with cache reads and writes
  apart from input, cleans up child processes on Ctrl+C/`SIGTERM` (`kind: interrupted`), continues sessions from any
  folder (Pi too), refuses missing OpenCode session ids, and leaves no MCP tools to Claude Code or OpenCode under
  `--no-tools`.
- Remote OpenAI-compatible and Anthropic endpoints for `ask` and `models`: `mukade ask remote` and
  `mukade models remote` work against saved endpoint profiles (`mukade endpoints add|remove`) or ad-hoc
  `--base-url`/`--model`/`--protocol` arguments.
- `mukade models [<harness>]` lists the models a harness can be asked to use (Codex, OpenCode and Pi from their own
  commands, Claude Code's documented aliases from mukade's catalog, or every installed harness when omitted), and
  `mukade harnesses --json` reports `ask` and `models` capabilities per harness.
- Remote models as chat room members: `mukade chat remote <endpoint> --room <name>` joins an OpenAI-compatible or
  Anthropic model as a room member without tools, using profiles managed via `mukade endpoints` /
  `mukade chat endpoints`.
- `mukade serve` exposes the desktop window's operations as a JSON-lines service (`mukade.serve/1`); the desktop app
  (`mukade-ui`) now runs as a client of `mukade serve` with startup recovery.
- Harness catalog, executable discovery and portable detection are now powered by `vago-core` (`v0.1.0`), with
  hardened portable marker detection, scan persistence and deduplication; built-in sandbox management has been removed
  in favour of Vago.
- CLI reliability and safeguards: every command refuses unused options with exit 1, refusals exit 2 and failed starts
  exit 4, closed stdout ends quietly with exit 0, `--manifest` is written before receipts, store/reserved-id and
  session integrity checks are tightened, and the usage guide is split under `docs/usage/`.

## 0.0.1

- The numbering starts again from 0.0.1: the earlier releases (1.x) were withdrawn and their downloads are gone.
