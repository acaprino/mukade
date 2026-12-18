# Ask a model from the terminal

[Commands](commands.md) · [API profiles](remote-models.md) · [Model registry](model-registry.md) · [MCP tools](mcp-vision.md)

Use `mukade ask` for one prompt. Pick the path that controls where inference happens and which permissions the model gets.

| You have | Start with | What handles the request |
| --- | --- | --- |
| A configured coding agent | `mukade ask pi "Review this project"` | The installed agent, with its provider, credentials, settings and tools |
| A local inference server | `mukade ask remote --base-url http://127.0.0.1:11434/v1 --model MODEL_ID "Explain CSV quoting"` | Mukade's OpenAI-compatible client |
| A saved API profile | `mukade ask remote --endpoint local "Explain CSV quoting"` | The adapter, URL and credentials in the selected profile |

**Local execution and local inference are separate choices.** Check the provider configured in the agent or model server. A program running on this computer can still forward a prompt to a hosted model. `remote` means direct API access, including loopback.

## Ask a local model through an agent

Suppose Pi is already configured for a local Ollama provider. Find the provider and model ID in that profile first. Substitute those exact values for `ollama` and `MODEL_ID`.

```sh
mukade harnesses --json
mukade models pi --json
mukade ask pi --provider ollama --model MODEL_ID --no-tools --ephemeral "Suggest two edge cases for a CSV parser."
```

If the model you want is already the default, omit provider and model. To ask an agent to inspect a checkout, use `--cwd PATH` and allow tools. Read its permissions first.

## Ask a local model over HTTP

Start an OpenAI-compatible server with a chat model loaded. For a server exposing `/v1/models` on port 11434, use PowerShell in a terminal with Mukade on PATH.

```powershell
$api = 'http://127.0.0.1:11434/v1'
mukade models remote --base-url $api
$model = Read-Host 'Model ID returned by the server'
mukade ask remote --base-url $api --model $model "Suggest two edge cases for a CSV parser."
```

The API receives the prompt directly. It gets no local tools unless you explicitly add [MCP servers](mcp-vision.md). To reuse the route or invite it to a room, [save a profile](remote-models.md#save-an-endpoint). Use a known deployment ID directly if the server has no model list.

## Mukade models

`mukade models` prints the installed harness and model on each line. Name one harness to print the values accepted by `--model`. Use `--offline` for local catalog data and `--timeout SECONDS` to change the 120-second deadline. Zero disables it.

| Look here | What you learn |
| --- | --- |
| `mukade harnesses --json` | Which programs, versions and profiles Mukade found. Inspect `ask`, `models` and `no_tools`. This does not scan conversations. |
| `mukade models codex --json` | Models reported by the harness or a built-in catalog. A catalog alias may require access you do not have. |
| `mukade models remote --endpoint local --json` | The selected endpoint's live list, if available |
| `mukade models search llama --offline` | Variants in a downloaded [models.dev snapshot](model-registry.md) |

In `mukade.models/1` check each entry in `harnesses` for `ok`, `source` and `note`. Pick a model's `spec` for `--model`. Compare `id`, `provider`, `name`, `efforts`, `default_effort`, `context_window`, `max_output_tokens` and capability hints. Missing information is unknown. A successful listing cannot guarantee a successful generation.

## Mukade ask

Pass one prompt as an argument, a UTF-8 file with `--prompt-file FILE` or standard input using `-`, `--prompt-file -` or a pipe. For example, after saving a profile called `local`, ask it to review only the text you supply.

```sh
mukade ask remote --endpoint local --prompt-file review.txt --timeout 90 --json
```

A harness normally receives the prompt on stdin. Antigravity CLI uses an argument, which must not begin with a dash. Avoid passing secrets in command arguments. The default generation deadline is 600 seconds. `--timeout 0` removes it.

### Which options work where

One option has the same name for a harness and for an API call wherever both can honour it. An option used on the wrong side is refused with exit 2, never ignored.

| Option | Local harness | `remote` |
| --- | --- | --- |
| `--model` | Yes | Yes |
| `--system`, `--system-file` | Yes, [each harness its own way](#system-prompt) | Yes, in the system role |
| `--no-tools` | Yes, where the harness can [enforce it](#no-tools) | Yes. It is the default without `--mcp`. |
| `--effort` | Yes, in the harness's own words | Yes, in fixed words: `zero`, `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max` |
| `--prompt-file`, `--timeout`, `--json` | Yes | Yes |
| `--ephemeral` | Claude Code, Codex, OpenCode and Pi | Accepted. An API call keeps nothing. |
| `--provider`, `--session`, `--cwd`, `--root`, `--HARNESS-exe`, arguments after `--` | Yes | No. They name a local program, its store or its session. |
| `--endpoint`, `--base-url`, `--protocol`, `--key-env` | No. They name where an API call goes. | Yes |
| `--schema`, `--schema-mode`, `--schema-name` | No. Pass the harness's own option after `--` where it has one. | Yes |
| `--max-tokens`, `--output-field` | No | Yes |
| `--mcp`, `--max-tool-rounds`, `--vision`, `--max-vision-bytes` | No. A harness uses the MCP servers of its own configuration. | Yes |

### Continue a session

Take the native ID from [list](finding-sessions.md) or a previous `session_id`. Select the same [store and executable](configuration.md) when multiple profiles exist.

```sh
mukade ask claude_code --session SESSION_ID --cwd PROJECT "Summarize what remains."
mukade ask pi --root PI_STORE --pi-exe PI_PROGRAM --session SESSION_ID --ephemeral "What would you test next?"
```

A normal continuation may change history. `--ephemeral` controls the harness store. It cannot undo changes to the checkout or control provider logs. Direct API calls have no resumable harness session.

### What each harness takes

| Harness | Model, provider and effort | Continued or ephemeral run |
| --- | --- | --- |
| Claude Code | `--model` and `--effort`. Set the provider in Claude's environment. | Resumes by ID. Ephemeral mode disables session persistence. |
| Codex | Model, provider and reasoning effort | Resumes by ID. Ephemeral continuation forks. |
| OpenCode | Use `provider/model` or give provider with model. Effort selects a variant. Avoid a second variant on a model with `#variant`. | Deletes the temporary session or fork after an ephemeral run. Check cleanup errors. |
| Pi | Give provider with model. Effort selects the thinking level. | Resolves the session file. An ephemeral continuation forks into a temporary directory. |
| Hermes Agent | Model, provider and reasoning | Can resume. Keeps each run. |
| DeepSeek Harness | Supply both model and provider for a run-specific patch. Set effort in the profile. | Can resume. Keeps each run. |
| Antigravity CLI | Uses its own settings. No Mukade model, provider or effort override. | Resumes a conversation in its fixed store. Keeps each run. |

Antigravity IDE and VS Code Copilot have no headless ask adapter. For other local runs, `--` separates harness-specific arguments from Mukade options. An unsupported combination can fail before launch.

### No tools

Check `no_tools.supported`, `partial` and `remaining` in `mukade harnesses --json`. For each harness, `no_tools.how` describes enforcement and `no_tools.args` lists permitted passthrough names and argument forms. Only approved passthrough options are accepted with `--no-tools`. See [recorded tool-suppression tests](../verification/no-tools-live.md) for version-specific observations. A blocked configuration needs review before retrying.

- **Claude Code** disables built-ins, MCP and advisor tools, restricts file references and checks managed settings.
- **Codex is partial.** Mukade requests a read-only sandbox and disables configurable tools and MCP servers. The model catalog can still expose tools.
- **OpenCode** uses a restricted agent. Plugins, custom request bodies and conflicting configuration can prevent enforcement.
- **Pi** disables tools, MCP and extensions. Check the selected profile and any tools recorded in a resumed session.
- **Hermes** clears toolsets. Plugins, gateway state and prompt references that load context can block the run.
- **DeepSeek Harness** checks the effective headless profile and applies a final patch to disable tool plugins.
- **Antigravity CLI** refuses the option. A direct API call already has no tools by default. Combining `--no-tools` and `--mcp` is invalid.

### System prompt

`--system TEXT` or `--system-file FILE` gives the model instructions beside the harness's own. Check `system.mode` in `mukade harnesses --json`.

| Harness | How the system prompt reaches the model | `system.mode` |
| --- | --- | --- |
| Claude Code | `--append-system-prompt-file`, a file of the run. The harness keeps its own rules for the tools. | `native` |
| Codex | `-c developer_instructions=TEXT`, sent as a developer message. A `.cmd` launcher cannot carry every text: then it goes ahead of the prompt. | `native` |
| OpenCode | A file of the run added to `instructions` in `OPENCODE_CONFIG_CONTENT`. An inline configuration you set is kept. | `native` |
| Pi | `--append-system-prompt`, given a file of the run | `native` |
| Hermes Agent | The variable `HERMES_EPHEMERAL_SYSTEM_PROMPT`. For that run it takes the place of `agent.system_prompt` and of a personality. A text over 30,000 bytes goes ahead of the prompt. | `native` |
| DeepSeek Harness | A patch of the run that sets `personaSuffix` of the `system-prompt` plugin, in place of one your profile sets. A text that holds `{{` goes ahead of the prompt. | `native` |
| Antigravity CLI | No switch: the text goes ahead of the prompt, as the user's words | `prepended` |

With `native` the text is added to the harness's own system prompt and never replaces it. See the [recorded system prompt tests](../verification/system-prompt-live.md) for where each harness's request carries it.

## Use the answer

Plain output contains the reply. `--json` returns one `mukade.ask/1` object. Check the process exit code and `ok` before reading `text`. Compare requested `model` and `provider` with `reported_model` and `reported_provider` when present. For an API call through a gateway such as OpenRouter, `reported_provider` names the provider that served it. Record `duration_ms` and available `usage` counts. A missing count does not mean zero.

Use `session_id` for a later local turn when present. For API calls check `truncated` and, for structured answers, [validate the returned JSON](remote-models.md#structured-answers). On exit 5, inspect `leftover` and the recovery instructions before repeating a call.

[Integration examples](automation.md) · [Recorded ask and model tests](../verification/ask-and-models-live.md) · [Troubleshooting](troubleshooting.md)
