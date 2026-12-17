# Local model registry

Use the registry to compare providers, find the ID each one expects and save an endpoint.
A variant is one provider's entry for a model. Google and OpenRouter can advertise the same
Gemini family with different IDs, features and limits. Mukade keeps the two entries separate.

| Question | Command | Source |
|---|---|---|
| Which models and features does the catalog describe? | `mukade models search hydrogen` | A local snapshot of [models.dev](https://models.dev/api.json) |
| Which adapters can this build use? | `mukade endpoints protocols` | [42 adapters in genai 0.7.7](remote-models.md#adapter-reference) |
| What does my endpoint advertise? | `mukade models remote --endpoint hydrogen` | The selected service, where it offers a listing |
| What can a local harness use? | `mukade models pi` | The [harness's own listing](ask-and-models.md#mukade-models) |

A catalog entry alone cannot establish account access, deployment availability or compatibility
with a particular combination of options. The adapter formats requests and reads replies.
The service decides which calls it accepts.

## Find a model and save a profile

```powershell
mukade models sync
mukade models status
mukade models search hydrogen --provider google --offline
mukade models inspect google/gemini-4-hydrogen --offline --json

mukade endpoints add hydrogen --from google/gemini-4-hydrogen --key-env GEMINI_API_KEY --offline
mukade models inspect --endpoint hydrogen --offline --json

mukade models inspect openrouter/google/gemini-4-hydrogen --offline
mukade endpoints add routed --from openrouter/google/gemini-4-hydrogen --base-url https://openrouter.ai/api/v1 --key-env OPENROUTER_API_KEY --offline
```

Only the first command above uses the network. The examples use IDs from models.dev.
Use the exact result of a new search if an ID has changed. Search matches a substring of the
reference, display name, family or canonical ID, ignoring case. The provider filter is exact.
The first slash splits `provider/model`. For `routed` the ID sent to OpenRouter is
`google/gemini-4-hydrogen`. The canonical ID helps search and never replaces that ID.

The key variable's **name** goes in the profile. Set its value in your terminal before making
a call. A call may incur charges.

```powershell
mukade ask remote --endpoint hydrogen --max-tokens 4096 "Suggest two parser tests."
mukade ask remote --endpoint hydrogen --schema .\answer-schema.json --schema-mode auto --json "Extract the fields."
```

## What an import takes from models.dev

`--from` supplies the exact model ID. Use `--protocol`, `--base-url` and `--context-window`
to supply missing values or override suggestions. Use `--replace` to replace an existing
profile explicitly. Check the `origins` in the output of `endpoints add`.

- **Destination.** Mukade has built-in API roots for `google`, `anthropic` and `openai`.
  Otherwise provide `--base-url`. To accept the catalog's `api` address, inspect the host first
  and opt in with `--use-catalog-url` instead of `--base-url`. Mukade refuses templates and
  applies the [profile URL checks](chat-remote.md#endpoint-profiles). A sync never changes the
  destination or selects a key variable.
- **Window.** The catalog's `limit.context` supplies the window in tokens. Supply a window
  yourself when it is missing or zero.
- **Budget.** `limit.output` is the model's advertised maximum. A new profile defaults to
  the smallest of 1,024 tokens, half the window and the positive output limit when known.
  For example, a 128,000-token window and a 16,384-token output limit give a default of 1,024.
  `--max-output` sets the saved budget within both bounds. `ask remote --max-tokens` overrides
  the budget for one call. An over-limit request can fail at the service.
- **Wire field.** The [adapter](remote-models.md) maps the budget to the appropriate request
  field. Only `openai-chat` allows `--output-field max_tokens` or
  `--output-field max_completion_tokens` for aliases and gateways.

Mukade reads the model's provider settings before provider defaults. It treats `npm` and
`shape` as metadata and never installs a package. This is the automatic selection order.

| Metadata | Suggested protocol |
|---|---|
| `shape: completions` | `openai-chat` |
| `shape: responses` with `@ai-sdk/openai` or `@ai-sdk/openai-compatible` | `openai-responses` |
| Other packages declaring `responses` | Supply `--protocol` |
| `@ai-sdk/openai-compatible` or `@openrouter/ai-sdk-provider` | `openai-chat` |
| `@ai-sdk/anthropic` | `anthropic` |
| `@ai-sdk/google` | `gemini` |
| Other packages, including `@ai-sdk/openai` without a shape | Supply `--protocol` |

For example, select `--protocol openrouter` explicitly for the native OpenRouter adapter.
For a manual profile use the existing [endpoint commands](chat-remote.md#endpoint-profiles).
Only `--from` links a profile to a variant. Existing profiles keep working. Older binaries
that reject unknown profile fields cannot read a file containing `registry` or `schema_mode`.
Keep `mukade` and `mukade-chat` on the same version.

## Structured answers and tools

`--json` formats Mukade's own output. `--schema` describes the answer you want from the model.
With a schema, Mukade chooses the mode from the call's `--schema-mode`, then the saved
`--schema-mode`, then `auto`. An explicit `auto` on the call also overrides a saved mode.

| Mode | What Mukade requests |
|---|---|
| `strict` | The adapter's schema format. Support and enforcement depend on the route. |
| `tool` | One forced function whose arguments form the answer. Runs no external tool. Requires an object schema, no MCP and OpenAI Chat, OpenAI Responses or Anthropic without effort. |
| `json` | JSON object format plus the schema in the system prompt. Requires an object schema and OpenAI Chat or Responses. |
| `prompt` | Instructions and schema in the system prompt. The model may ignore them. |

`auto` starts with `strict` unless the exact variant explicitly reports
`structured_output: false`. In that case it selects `tool` if `tool_call` is true and the
call permits it, then `json` if available, otherwise `prompt`. Missing metadata stays unknown.
A different `--model` skips that variant's hints. A missing database or variant leaves the
saved profile usable. With `--mcp`, automatic selection skips the forced function so the
model can choose real tools. The registry never enables MCP, images or reasoning by itself.

Mukade picks one mode before sending the request. A rejection does not trigger an automatic
retry with another format. No provider response changes future settings. The local JSON checks
cover [root type and required keys](remote-models.md), with exceptions for complex schemas.
Validate field values in your application. Successful `ask remote --json` results include
`structured_via` for schema requests and `warnings` when applicable. Warnings cover deprecation,
tool or image support, effort and the advertised output limit.

## Refresh, offline use and recovery

- `models sync` downloads [api.json](https://models.dev/api.json) on demand, even with automatic
  refresh disabled. `search`, `inspect` and `endpoints add --from` check on first use and after
  24 hours. There is no background process. `ask`, `chat remote` and `models remote` never
  contact models.dev to refresh the registry.
- `--offline` skips the check for one lookup or import. Set `MUKADE_MODELS_SYNC=off` to disable
  automatic checks, or specify an interval in whole hours. Zero checks on every eligible command.
  `MUKADE_MODELS_URL` selects a trusted mirror with the same format. Use HTTPS or loopback HTTP
  without credentials, a query or a fragment.
- `models status` reads local state. It shows the current and previous snapshots, latest rejected
  import, refresh interval and differences for linked profiles. A missing variant, a changed
  window or a budget above the current output limit calls for review. Saved settings stay fixed.
  `models sync --previous` swaps the last two accepted snapshots offline.
- The private [data directory](configuration.md#where-its-files-go) holds `models/registry.db`.
  One writer at a time validates the download before changing the current snapshot in SQLite.
  An automatic refresh failure produces a warning and uses the last good copy. Without one,
  a lookup fails with instructions to run `models sync`.
- Downloads use an ETag for the same source, SHA-256 for identical content, no redirects,
  a 64 MiB limit and a 10-second automatic or 60-second manual timeout. The source receives
  no prompt, profile, provider key or search text. A snapshot contains at most 100,000 chat
  variants. Explicit non-chat entries are excluded. Invalid or empty catalogs, over 5% invalid
  chat entries, or fewer than half the current provider or variant count fail validation.
  Mukade retains metadata for up to 20 rejected imports.

For scripts, add `--json` to `sync`, `status`, `search` or `inspect`. The envelope uses
`schema: "mukade.models.registry/1"`, `source: "models_dev"`, `command` and `ok`. Results include
snapshot metadata, `models` or `variant` depending on the command. `inspect --endpoint` includes
the saved profile and a preview in `object_schema` for an object schema without MCP or effort.
Check `warning` for a failed refresh and `error` on failure. Existing harness and live listings
keep their `mukade.models/1` contract.
