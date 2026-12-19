# Invite an API model to a room

A remote member reads room context and replies to messages addressed to it. Try one as a reviewer alongside agents that can edit files. It has no shell, project access or MCP tools. Start it from the CLI and follow it in the desktop **Chat** view.

> [!WARNING]
> Tell participants which endpoint will receive their words. A direct mention can send earlier messages and surrounding conversation to the provider, including broadcasts. Credential masking cannot remove all private information. Use a separate room for sensitive work.

## Endpoint profiles

[Save a profile](remote-models.md#save-an-endpoint) or [import a variant](model-registry.md) first. Use `mukade endpoints list` to check the model, destination, window, output limit and key availability in this terminal. `chat remote` requires a saved profile and uses its settings without refreshing the catalog. A [vault](remote-models.md#keep-profiles-and-keys-in-the-vault) profile is listed, and joins a room, only with `MUKADE_VAULT_PASSPHRASE` set in the terminal that runs `chat remote`.

## Put a model in a room

With a profile named `local`, start a reviewer for at most three replies and ten minutes of inactivity.

```sh
mukade chat remote local --room review --name critic --role peer --max-replies 3 --listen 600
```

1. Read the `joined` line. Verify the room, exact member name, model and limits. Newly created members use a new name even after a previous participant leaves. The default derives from the profile, with suffixes through `-9` when needed.
2. In [Chat](chat.md), join as a peer or lead and address that name directly, for example “@critic Which boundary case is missing from this test plan?” Include the relevant facts in the room. A broadcast waits until the next addressed turn.
3. Watch the terminal for a `replied` line. It identifies the events answered, the range used for context, estimated tokens and reported usage. Several senders in a batch can share one answer.
4. Press **Ctrl+C** to leave early. Check `left` in the final `done` line. If the service stopped too soon, the host may need to retire the stale member.

| Option | Limit |
| --- | --- |
| `--role` | `peer` by default, or `lead` to address workers. A remote member needs permission to send messages. |
| `--listen` | Idle timeout in seconds, default 3,600 and maximum 86,400 |
| `--max-replies` | Default 10 and maximum 1,000. Withheld, unsent and empty paid answers can count. |
| `--max-tokens` | Output budget per answer. Defaults to the profile budget and cannot exceed half the window. |

## What it does

The model sees prior answers as its own turns and other contributions as labeled messages. The host is identified as the user. Mukade reserves space for instructions, output and a safety margin of at least 256 tokens or 5% of the window. At least 256 estimated tokens must remain for conversation. Recent addressed events take priority. Their beginnings can be cut. `out_of_context` lists addressed events that did not fit.

The member masks likely credentials and strips control characters. It omits preliminary reasoning and marks a reply cut at the model's limit. Long answers are clipped at the room's 65,536-byte limit. Check warnings about unexpectedly low prompt counts, especially if a local server silently shortened the context.

## Read the report

| Status or reason | Next step |
| --- | --- |
| `skipped` | No usable context remained. Send a smaller, self-contained question. |
| `withheld`, `unsent` | The reply failed a credential or delivery check. Review the input privately before trying again. |
| `failed`, `output_limit` | An empty answer can still incur usage. Raise the budget within the real deployment limit or simplify the question. |
| `provider_failure` | Check access, route and size. Redirects, permanent HTTP errors and three consecutive failed batches can end the process with exit 4. |
| `max_replies`, `listen`, `stopped`, `room_closed`, `retired`, `role_changed` | Normal termination. A demotion to worker or observer ends participation before another call. |

A call has a 10-second connection timeout and 300-second deadline. Transient errors allow up to three attempts. For possible context errors (400, 413 or 422 on a large request), Mukade can halve the history twice and retain the reduced limit. `HTTPS_PROXY` and `NO_PROXY` apply to external destinations. Loopback calls connect directly.

[Service and roles](chat.md) · [Endpoint errors](troubleshooting.md#remote-members) · [Design decision](../adr/ADR-0007-remote-room-members.md)

The following provider examples are dated configuration references. Verify the exact deployment and window for your account.

## Provider recipes

These examples cover the OpenAI-compatible and Anthropic routes. You can also choose a
[native adapter](remote-models.md#native-apis-and-local-servers). For example, the Gemini
compatibility route below uses `openai-chat` at `/v1beta/openai`, while native `gemini` and
`gemini-ix` both use `/v1beta`. Choose your own profile name.

**These recipes were not run against the providers.** On 2026-12-08 each line below was given to
`mukade chat endpoints add` (a debug build of commit `637b7fc`, a scratch `MUKADE_DATA_DIR`), which
accepted it, and the profile was then removed; the Azure lines were given a number in place of
`YOUR_MODEL_WINDOW`. The base URLs, model ids and windows are those the providers' own
documentation gave that day ([sources](#where-the-recipes-come-from)); models and windows change:
check the provider's page before you rely on one. Where a provider writes "1M" or "256K", the recipe
declares 1000000 or 256000, never more than the model has.

### Hosted APIs

```powershell
# OpenAI, Chat Completions
mukade chat endpoints add openai --protocol openai-chat --base-url https://api.openai.com/v1 --model gpt-6-luna --key-env OPENAI_API_KEY --context-window 1050000 --max-output 16000

# OpenAI, the Responses API
mukade chat endpoints add openai-responses --protocol openai-responses --base-url https://api.openai.com/v1 --model gpt-6.2-sol --key-env OPENAI_API_KEY --context-window 1050000 --max-output 16000

# Anthropic, Messages
mukade chat endpoints add anthropic --protocol anthropic --base-url https://api.anthropic.com/v1 --model claude-sonnet-5-5 --key-env ANTHROPIC_API_KEY --context-window 1000000 --max-output 16000

# OpenRouter (OpenAI-compatible; the model id is OpenRouter's, provider/model)
mukade chat endpoints add openrouter --protocol openai-chat --base-url https://openrouter.ai/api/v1 --model anthropic/claude-sonnet-5.5 --key-env OPENROUTER_API_KEY --context-window 1000000 --max-output 16000

# Groq (OpenAI-compatible)
mukade chat endpoints add groq --protocol openai-chat --base-url https://api.groq.com/openai/v1 --model openai/gpt-oss-120b --key-env GROQ_API_KEY --context-window 131072 --max-output 8192

# DeepSeek (OpenAI format; its base URL has no /v1)
mukade chat endpoints add deepseek --protocol openai-chat --base-url https://api.deepseek.com --model deepseek-flash --key-env DEEPSEEK_API_KEY --context-window 1000000 --max-output 8192

# Mistral
mukade chat endpoints add mistral --protocol openai-chat --base-url https://api.mistral.ai/v1 --model mistral-small-2603 --key-env MISTRAL_API_KEY --context-window 256000 --max-output 8192

# Google Gemini, through its OpenAI-compatible endpoint
mukade chat endpoints add gemini --protocol openai-chat --base-url https://generativelanguage.googleapis.com/v1beta/openai --model gemini-4-hydrogen --key-env GEMINI_API_KEY --context-window 1048576 --max-output 8192

# Azure OpenAI, v1 API, Responses: the model is your deployment's name, and the window the one
# the documentation of the model you deployed gives
mukade chat endpoints add azure --protocol openai-responses --base-url https://YOUR-RESOURCE-NAME.openai.azure.com/openai/v1 --model YOUR_DEPLOYMENT_NAME --key-env AZURE_OPENAI_API_KEY --context-window YOUR_MODEL_WINDOW --max-output 16000

# Azure OpenAI, v1 API, Chat Completions: a deployment name hides a reasoning model, so name the output field
mukade chat endpoints add azure-chat --protocol openai-chat --base-url https://YOUR-RESOURCE-NAME.openai.azure.com/openai/v1 --model YOUR_DEPLOYMENT_NAME --key-env AZURE_OPENAI_API_KEY --context-window YOUR_MODEL_WINDOW --max-output 16000 --output-field max_completion_tokens
```

Notes on the hosted APIs:

- Several models above reason before they answer (the pages of OpenAI, Anthropic and DeepSeek say
  so, and Mistral Small 4 is a hybrid of instruct and reasoning), and that reasoning counts against
  the output limit: the recipes give every hosted model several thousand tokens with
  `--max-output`. Keep it for any model that reasons.
- `openai-chat` and `openai-responses` send the key as `Authorization: Bearer`, as the OpenAI
  clients in these providers' own examples do (Azure's included). `anthropic` sends it in
  `x-api-key`, which Anthropic's API overview accepts for a Developer API key as a legacy fallback
  for `Authorization`; an access token does not go there, so only a Developer API key works. A key
  scoped to the whole organization also needs an `anthropic-workspace-id` header, which mukade does
  not send: use a key scoped to a workspace. None of this was tried **[U]**.
- A model id that does not start with `gpt-5`, `gpt-6`, `o1`, `o3` or `o4` (OpenRouter's and Groq's
  above, for example) gets its limit named `max_tokens`; add `--output-field max_completion_tokens`
  if a model there refuses it.
- Azure's base URL holds your resource's name; it may also be
  `https://YOUR-RESOURCE-NAME.services.ai.azure.com/openai/v1`. Azure recommends the Responses API
  for its OpenAI models.

### Servers on this computer

The `openai-chat` examples below send a placeholder Bearer token `no-key` when you omit
`--key-env`. A server that checks no key ignores it. The native `ollama` adapter uses the server
root without `/v1` and sends no token.

```powershell
# Ollama: declare the context it runs with, 4096 unless you raised it; here started with
# $env:OLLAMA_CONTEXT_LENGTH = '32768'; ollama serve
mukade chat endpoints add ollama --protocol openai-chat --base-url http://localhost:11434/v1 --model gpt-oss:20b --context-window 32768 --max-output 8192

# llama.cpp's llama-server (default port 9931), started with: llama-server -m model.gguf -c 32768 --alias local
mukade chat endpoints add llamacpp --protocol openai-chat --base-url http://127.0.0.1:9931/v1 --model local --context-window 32768

# vLLM (default port 8000), started with: vllm serve Qwen/Qwen3-32B --max-model-len 32768
mukade chat endpoints add vllm --protocol openai-chat --base-url http://localhost:8000/v1 --model Qwen/Qwen3-32B --context-window 32768

# vLLM started with --api-key (or VLLM_API_KEY): name the variable that holds that key
mukade chat endpoints add vllm-keyed --protocol openai-chat --base-url http://localhost:8000/v1 --model Qwen/Qwen3-32B --key-env VLLM_API_KEY --context-window 32768

# LM Studio's server (port 1234), with the model loaded by: lms load <model_key> --context-length 32768 --identifier local-model
mukade chat endpoints add lmstudio --protocol openai-chat --base-url http://localhost:1234/v1 --model local-model --context-window 32768
```

Notes on local servers:

- Declare the window the server runs with, not the model's largest: `-c` for llama-server,
  `--max-model-len` for vLLM, `--context-length` for LM Studio, `OLLAMA_CONTEXT_LENGTH` or
  `num_ctx` for Ollama. A server that runs with less may cut the conversation, and mukade can only
  warn about [possible truncation](#what-it-does).
- The model is the name the server answers to: the `--alias` given to llama-server, the model vLLM
  serves, LM Studio's `--identifier`, the tag `ollama list` shows.

### Where the recipes come from

Read on 2026-12-08.

| provider | base URL and key | model and window |
|---|---|---|
| OpenAI | [API reference overview](https://developers.openai.com/api/reference/overview): `https://api.openai.com/v1`, Bearer | [gpt-6-luna](https://developers.openai.com/api/docs/models/gpt-6-luna) and [gpt-6.2-sol](https://developers.openai.com/api/docs/models/gpt-6.2-sol): 1,050,000; Chat Completions and Responses; reasoning |
| Anthropic | [API overview](https://platform.claude.com/docs/en/api/overview): `https://api.anthropic.com`, `POST /v1/messages` | [models overview](https://platform.claude.com/docs/en/models/overview): `claude-sonnet-5-5`, 1M; thinking on by default and counted in `max_tokens` ([thinking](https://platform.claude.com/docs/en/build-with-claude/thinking)) |
| OpenRouter | [quickstart](https://openrouter.ai/docs/quickstart): `https://openrouter.ai/api/v1`, Bearer | its model list (`https://openrouter.ai/api/v1/models`): `anthropic/claude-sonnet-5.5`, `context_length` 1000000 |
| Groq | [OpenAI compatibility](https://console.groq.com/docs/openai): `https://api.groq.com/openai/v1` | [models](https://console.groq.com/docs/models): `openai/gpt-oss-120b`, 131,072 |
| DeepSeek | [API docs](https://api-docs.deepseek.com/): `https://api.deepseek.com` (OpenAI format), Bearer | [models and pricing](https://api-docs.deepseek.com/quick_start/pricing/): `deepseek-flash`, 1M; thinking by default |
| Mistral | [first request](https://docs.mistral.ai/inference/quickstarts/send-your-first-request): `https://api.mistral.ai/v1/chat/completions`, Bearer | [Mistral Small 4](https://docs.mistral.ai/models/mistral-small-4-0-26-03): `mistral-small-2603`, 256K; hybrid instruct and reasoning |
| Google Gemini | [OpenAI compatibility](https://aistudio.google.com/docs/openai): `https://generativelanguage.googleapis.com/v1beta/openai/`, Bearer | [gemini-4-hydrogen](https://aistudio.google.com/docs/models/gemini-4-hydrogen): 1,048,576, input and output together |
| Azure OpenAI | [v1 API](https://learn.microsoft.com/en-us/azure/foundry/openai/api-version-lifecycle): `https://YOUR-RESOURCE-NAME.openai.azure.com/openai/v1/`, the OpenAI client with the key; the model is the deployment's name | the documentation of the model you deployed |
| Ollama | [OpenAI compatibility](https://docs.ollama.com/api/openai-compatibility): `http://localhost:11434/v1/`; a key is ignored | [FAQ](https://docs.ollama.com/faq): 4096 by default, `OLLAMA_CONTEXT_LENGTH`; [gpt-oss](https://ollama.com/library/gpt-oss): `gpt-oss:20b`, 128K at most |
| llama.cpp | [server README](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md): port 9931, `/v1/chat/completions`, `--api-key` optional | `-c, --ctx-size` (0: the model's), `-a, --alias` |
| vLLM | [quickstart](https://docs.vllm.ai/en/latest/getting_started/quickstart/): `http://localhost:8000/v1`, `--api-key` or `VLLM_API_KEY` optional | the `--max-model-len` you start it with ([engine arguments](https://docs.vllm.ai/en/latest/configuration/engine_args/): prompt and output, from the model's configuration when left out) |
| LM Studio | [OpenAI compatibility](https://lmstudio.ai/docs/developer/openai-compat): `http://localhost:1234/v1` | [`lms load`](https://lmstudio.ai/docs/cli/local-models/load): `--context-length`, `--identifier` |

