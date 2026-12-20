# CLI examples by task

[Manual](README.md) · [Flags and defaults](commands.md) · [Interactive recipes](recipes.md) · [Exit codes](troubleshooting.md)

Each row is a separate example. Replace uppercase placeholders with your own values. Quote paths and text. Check the selected profile before running a command that writes files or starts a process.

Use `mukade --version` to identify the release. On Windows, open PowerShell in the extracted folder and use `.\mukade.exe` and `.\vago.exe`. On Bash add the binaries to `PATH` or use their full paths.

## Discover and copy sessions

| Command | What to look for |
| --- | --- |
| `mukade harnesses` | Executables, stores, versions and counts |
| `mukade harnesses pi --json` | Pi capabilities and limits |
| `mukade detect "./profile"` | Evidence that a particular harness uses this folder |
| `mukade scan "./profiles" --depth 3` | Installations below a folder and search limits |
| `mukade list codex --children --archived true` | Full IDs, projects and child sessions, one JSON record per session |
| `mukade overview codex ID` | Session metadata |
| `mukade resume codex ID` | Continue that thread in Codex in the current terminal |
| `mukade dump codex ID --clip 4096` | A preview with shortened strings |
| `mukade dump codex ID --stream` | A JSON line per entry followed by metadata |
| `mukade dump codex ID --output copy.json` | Writes a sensitive, importable document |
| `mukade write pi copy.json --cwd .` | Imports a document into Pi and returns a receipt |
| `mukade hop claude_code ID pi --dest-root "./trial" --cwd .` | Writes a new session to a separate Pi store |
| `mukade document opencode claude_code ID --model-provider anthropic --model claude-sonnet-4-5 --project-id global --cwd .` | Produces an OpenCode document. Use your actual project ID and available provider and model |
| `mukade intents` | Lists instructions available to the summarizer |
| `mukade work codex ID --json` | Inspects the repository, branches and changes |
| `mukade handoff codex ID claude_code` | Writes a note and proposes a command. Adding `--run` starts Claude Code |
| `mukade serve` | Waits for JSON requests on stdin. [Send a request](recipes.md#read-the-inventory-from-a-script) |

Use `--root PATH` to select the source store. On `write` it selects the destination. On `hop` the destination is `--dest-root`. Check the [harness guides](harnesses/README.md) before choosing paths.

## Select the history to transfer

| Command | Effect |
| --- | --- |
| `mukade dump pi ID --compaction portable` | Reuses the saved summary and recent turns when available |
| `mukade dump pi ID --compaction summary --keep-turns 2` | Asks the source model for a summary. This can incur charges |
| `mukade hop claude_code ID pi --compaction native --context-window 128000` | Writes using the stated limit. Use the actual target model window |
| `mukade dump claude_code ID --children --output family.json` | Includes supported subagents. Use `--children` on import too |
| `mukade hop codex ID pi --without-tools --dest-root "./trial" --cwd .` | Writes a copy without historical tool calls and results. Review the remaining text before sharing |

See [transfer rules](what-travels.md) for branches, interrupted work, reasoning and tool mapping. `--without-tools` is available on `hop`, `write` and `document`.

## Models and API profiles

| Command | Effect |
| --- | --- |
| `mukade models pi --offline --json` | Asks the installed Pi for models in offline mode |
| `mukade models remote --endpoint local` | Queries the server in a saved profile |
| `mukade models sync` | Downloads and saves the registry. Add `--previous` to restore the previous snapshot instead |
| `mukade models status --json` | Shows snapshot status |
| `mukade models search llama --offline` | Searches local model records |
| `mukade models inspect PROVIDER/MODEL --offline` | Shows model limits and variant details |
| `mukade endpoints protocols` | Lists API adapters |
| `mukade endpoints list` | Shows stored profiles |
| `mukade endpoints add local --protocol openai-chat --base-url http://127.0.0.1:11434/v1 --model MODEL --context-window 8192` | Saves a server profile. Supply its actual context size |
| `mukade endpoints add trial --from google/MODEL --key-env GEMINI_API_KEY --offline` | Creates a profile using the registry and the name of a key variable |
| `mukade endpoints add sealed --vault --key-stdin --protocol openai-chat --base-url https://openrouter.ai/api/v1 --model MODEL --context-window 262144` | Seals a profile and its key in the [vault](remote-models.md#keep-profiles-and-keys-in-the-vault). Set `MUKADE_VAULT_PASSPHRASE` first. Mukade asks for the key and does not show it |
| `mukade endpoints passphrase` | Seals the vault again under a new passphrase, asked twice. Then set `MUKADE_VAULT_PASSPHRASE` to the new one |
| `mukade endpoints remove trial` | Removes the profile. Check dependent scripts first |
| `mukade ask pi --ephemeral --no-tools "Reply OK"` | Starts Pi and queries its provider in a temporary session |
| `mukade ask pi --session ID --prompt-file prompt.txt` | Continues an existing session with the file contents |
| `mukade ask remote --endpoint local --json "What is 2+2?"` | Queries the server directly. Check `ok`, `text` and `truncated` |

Provider requests may use your account and incur charges. See the [API recipes](recipes.md#request-json-and-call-a-tool) for structured answers, tools and images.

## Chat service and launch

`mukade-chat` also accepts the operations under `mukade chat`. `mukade-chat serve` runs the service in the foreground. `mukade-chat --serve` speaks the desktop JSON protocol.

| Command | Effect |
| --- | --- |
| `mukade chat status` | Checks the service and its data folder |
| `mukade chat start` | Starts the background service |
| `mukade chat serve --port 49152` | Runs in the foreground on a free port until Ctrl+C |
| `mukade chat stop` | Stops the service for everyone and keeps the history |
| `mukade chat tools` | Prints operation arguments in JSON |
| `mukade chat connect pi --dry-run` | Previews MCP integration |
| `mukade chat disconnect pi --dry-run` | Previews removal |
| `mukade chat trust codex --dry-run` | Shows hook permissions |
| `mukade chat launch pi --room review --role worker --listen 120 --max-wakes 3` | Starts Pi with a limit on automatic wakeups |
| `mukade chat endpoints list` | Reads the profiles shared with `mukade endpoints` |
| `mukade chat remote local --room review --name critic --role peer --max-replies 2` | Invites the model in the profile. This may send chat content to its provider |

Remove `--dry-run` only after reviewing the proposed profile changes. [Harness setup](chat.md).

## Room operations

`RID` is the room ID, `MID` a member ID and `HANDLE` the secret from `join` or `rejoin`. Use separate handles for the host, worker and observer. Replace `HOST` with the handle of a member created with `--host`. [Try the full sequence without a model](swarm.md).

| Command | Effect |
| --- | --- |
| `mukade chat rooms --json` | Lists rooms, IDs and revisions |
| `mukade chat open --name review` | Creates a room |
| `mukade chat join --room-id RID --harness desktop --role lead --name planner --host` | Registers the host |
| `mukade chat rejoin --room-id RID --member-id MID --host` | Recovers the host with a new handle |
| `mukade chat members --room-id RID` | Lists roles, IDs, departures and recent signals |
| `mukade chat candidates --harness pi` | Finds sessions available to link |
| `mukade chat bind --room-id RID --member-handle HANDLE --harness pi --session-id ID` | Links a session to a member |
| `mukade chat unbind --room-id RID --member-handle HANDLE` | Unlinks the session |
| `mukade chat send --room-id RID --member-handle HOST --recipients test --text "Check the CSV"` | Creates a message. Keep the `event_id` for the reply |
| `mukade chat peek --room-id RID --member-handle WORKER` | Previews unread messages |
| `mukade chat read --room-id RID --member-handle WORKER` | Acknowledges messages after printing them |
| `mukade chat wait --room-id RID --member-handle WORKER --timeout-seconds 10` | Waits for a message or the timeout |
| `mukade chat signal --room-id RID --member-handle WORKER --instruction-event-id EVENT --signal blocked --reason "Missing file"` | Reports a blocker against a specific assignment |
| `mukade chat observe --room-id RID --member-handle OBSERVER --target-member-id MID --last-turns 2` | Reads a limited view of two turns from a linked session |
| `mukade chat ack --room-id RID --member-handle HANDLE --batch-id BATCH` | Confirms a pending batch from a custom client |
| `mukade chat ledger --room-id RID --since 2026-01-01T00:00:00Z --limit 30` | Filters by timestamp. Use `--cursor` for subsequent pages |
| `mukade chat export --room-id RID --output review.jsonl` | Writes history to a new file |
| `mukade chat set-role --room-id RID --member-handle HOST --member-id MID --role peer` | Changes an active non-host member's role |
| `mukade chat retire --room-id RID --member-handle HOST --member-id MID` | Removes a member and invalidates their handle |
| `mukade chat leave --room-id RID --member-handle HANDLE` | Leaves the room |
| `mukade chat close --room-id RID` | Closes the room and keeps its history |
| `mukade chat reopen --room-id RID` | Reopens a closed room |
| `mukade chat delete --room-id RID --expected-revision REV --confirm` | **Permanently deletes a closed room.** Export it and check the revision first |

## Vago and the desktop

On Windows `mukade-ui.exe --scan "D:\Profiles" --turns 30` opens the window with an extra search folder and 30 recent turns. Use `--turns 0` for the whole history, or `--background` for a background start. [Keyboard shortcuts](../desktop.md#keyboard-shortcuts).

Get `TARGET` from `vago list --json`. Review a maintenance proposal before replacing `--dry-run` with `--confirm PLAN_ID`. Available operations depend on the platform, program and installation method.

| Command | Effect |
| --- | --- |
| `vago list pi --json` | Lists copies of Pi |
| `vago describe TARGET --json` | Shows executable, paths, version and shared profiles |
| `vago scan "./portable"` | Registers recognized portable copies |
| `vago forget "./portable/pi"` | Removes the registration and keeps files |
| `vago versions pi --offline` | Reads cached version information |
| `vago install pi --method npm --dry-run` | Previews a new installation |
| `vago update TARGET --dry-run` | Shows the candidate version |
| `vago repair TARGET --dry-run` | Identifies files needing repair |
| `vago rollback TARGET --dry-run` | Previews a return to the previous version |
| `vago clean TARGET --dry-run` | Lists disposable data |
| `vago reset TARGET --dry-run` | Lists settings and sessions at risk |
| `vago recover TARGET --dry-run` | Examines interrupted recovery work |
| `vago uninstall TARGET --dry-run` | Lists paths that would be removed |
| `vago run TARGET` | Starts the selected copy |
| `vago history --json` | Shows recent operations |

## Plugins and factory

Run `muro list` for the registry or `muro projects` for projects. `muro factory --help` lists package commands. The same operations are available through `mukade plugins` and `mukade factory`, which run `muro`. See [action payloads and factory examples](plugin-cli.md), [complete syntax](factory.md#command-syntax) and [review before sync](recipes.md#review-a-plugin-sync).
