# Compare models offline

The registry stores a local snapshot of [models.dev](https://models.dev/api.json). Use it to compare context limits, model IDs and advertised capabilities across providers. Use [models remote](remote-models.md) to ask a specific endpoint what it serves, or [models pi](ask-and-models.md#mukade-models) for an installed agent's choices.

## Find a model and save a profile

```sh
mukade models sync
mukade models status
mukade models search llama --offline
mukade models search gemini --provider google --offline --json
```

Search matches part of a reference, name, family or canonical ID without regard to case. The provider filter is exact. Choose a result you can actually access. For the Google route, replace `google/MODEL_ID` below with a full reference from the last command.

```sh
mukade models inspect google/MODEL_ID --offline --json
mukade endpoints add review --from google/MODEL_ID --key-env GEMINI_API_KEY --offline
mukade models inspect --endpoint review --offline
```

Inspect the resulting `origins`, URL, model, context window and output budget. Set the key in the named environment variable before making an [API call](remote-models.md). The profile stores only its name. A profile saved with `--vault --key-stdin` keeps its key sealed in the [vault](remote-models.md#keep-profiles-and-keys-in-the-vault) instead, and `origins.key_env` reads `vault`. Registry lookups need no provider credentials.

## What an import takes from models.dev

A **variant** is one provider's entry for one model. Only the first slash separates the provider from the model. For `openrouter/google/MODEL_ID`, OpenRouter receives `google/MODEL_ID`. The canonical ID helps you find related entries. It never replaces the ID sent to the endpoint.

| Field | How to choose it |
| --- | --- |
| Destination | Built-in roots are available for Google, Anthropic and OpenAI. For other services supply `--base-url` or inspect the catalog URL and consent with `--use-catalog-url`. Templates are refused. |
| Context | `limit.context` supplies the combined window. Set `--context-window` for a missing value or smaller deployment. |
| Reply budget | The default is the smallest of 1,024, half the window and a known positive `limit.output`. Choose `--max-output` within those limits. Override a single ask with `--max-tokens`. |
| Protocol | Use `--protocol` to override a suggestion or resolve an unknown shape. Only OpenAI Chat allows `--output-field` to choose between `max_tokens` and `max_completion_tokens`. |

Mukade reads model-specific metadata ahead of provider defaults. A completions shape suggests `openai-chat`. A responses shape with the OpenAI or OpenAI-compatible SDK suggests `openai-responses`. Without those shapes, OpenAI-compatible and OpenRouter SDKs suggest `openai-chat`, Anthropic suggests `anthropic` and Google suggests `gemini`. Choose the native `openrouter` adapter explicitly if needed. No package is installed.

## Structured answers and tools

A profile saved with `--from` links to an exact variant. [Schema selection](remote-models.md#structured-answers) can use its capability hints. Overriding the model skips hints for a different variant. Missing metadata stays unknown. The registry never grants permission to call tools or transmit images.

A refresh does not change existing profiles. Use `models status` to review a disappeared variant, a changed context length or an excessive saved budget. It compares the profiles of the [vault](remote-models.md#keep-profiles-and-keys-in-the-vault) too when `MUKADE_VAULT_PASSPHRASE` is set, and says so when the vault is sealed. Recreate the chosen profile with `--replace` only after reviewing the new values. Keep `mukade` and `mukade-chat` on matching versions so both understand saved fields.

## Refresh, offline use and recovery

- `search`, `inspect` and `endpoints add --from` check for an update on first use and after 24 hours. `--offline` suppresses that check. `ask`, `chat remote` and `models remote` never trigger a registry download.
- `MUKADE_MODELS_SYNC=off` disables automatic checks. An integer sets the interval in hours. Zero checks every time. `models sync` requests a manual refresh even with automatic checks off.
- `MUKADE_MODELS_URL` selects a trusted mirror. Use HTTPS or loopback HTTP without credentials, query or fragment. The source receives no search, prompt, profile or provider key.
- Downloads have a 64 MiB limit and 10-second automatic or 60-second manual deadline. Redirects are refused. ETags and content hashes prevent redundant updates.
- The [data folder](configuration.md) holds `models/registry.db`. SQLite retains the last valid snapshot if validation fails. `models status --json` reads local state, including rejected imports. If the cache is empty, run `models sync`. To swap the two last accepted snapshots offline, run `models sync --previous`.

All four registry commands accept `--json` and report `mukade.models.registry/1`. [Command reference](commands.md) · [Endpoint profiles](remote-models.md#save-an-endpoint)
