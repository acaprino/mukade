# Query local servers and hosted APIs

[Ask through a harness](ask-and-models.md) · [42 adapters](#adapter-reference) · [Request limits](#output-limits-tools-and-json) · [Provider recipes](chat-remote.md#provider-recipes)

`mukade ask remote` is an API client. It can reach an OpenAI-compatible server on the same laptop, a private deployment or a hosted provider. You supply an API root and a model ID. The protocol determines how Mukade sends the request and reads the reply. A one-off prompt needs no saved profile.

## Find a model and try it

For a keyless local server with the OpenAI Chat Completions API, use the root including `/v1`. Mukade appends the operation path. Replace `MODEL_ID` with a chat model from the first command.

```sh
mukade models remote --base-url http://127.0.0.1:11434/v1
mukade ask remote --base-url http://127.0.0.1:11434/v1 --model MODEL_ID "Explain how quoted CSV fields work."
```

Native Ollama uses a different path. Use the root **without** `/v1` and keep the tag on the model name.

```sh
mukade models remote --protocol ollama --base-url http://127.0.0.1:11434
mukade ask remote --protocol ollama --base-url http://127.0.0.1:11434 --model MODEL_TAG "Give one example."
```

For a hosted service, set the appropriate environment variable in the calling terminal. Pass only the variable **name**. For example, with an Anthropic account and a valid Messages model ID, use the following command. The service receives the prompt and can charge for the call.

```sh
mukade ask remote --protocol anthropic --base-url https://api.anthropic.com/v1 --key-env ANTHROPIC_API_KEY --model MODEL_ID --max-tokens 2048 "Explain the trade-off in two sentences."
```

## Save an endpoint

A profile lets `ask`, `models` and [room members](chat-remote.md) use the same settings. The example assumes a server configured for an 8,192-token window. Use your actual deployment limit.

```sh
mukade endpoints add local --protocol openai-chat --base-url http://127.0.0.1:11434/v1 --model MODEL_ID --context-window 8192 --max-output 1024
mukade endpoints list
mukade models remote --endpoint local --json
mukade ask remote --endpoint local --system "Give concise examples." --max-tokens 512 --json "When do CSV fields need quoting?"
```

Check `key_set` for a keyed profile. The [data folder](configuration.md) holds `endpoints.json`, and [`endpoints.vault`](#keep-profiles-and-keys-in-the-vault) once you seal profiles there. The same folder restrictions apply as for [chat](chat.md#the-data-folder). `mukade chat endpoints` accesses these same profiles, even while the service is stopped.

- **Name** profiles with up to 32 lowercase letters, digits, hyphens or underscores. Start with a letter or digit. `all` is reserved. Use `--replace` to change an existing profile and `mukade endpoints remove local` to forget it.
- **Address** the service by its real API root. Keep credentials out of URLs. Use HTTPS for keys outside loopback. Only OpenAI Chat and Responses accept a query string. Redirects are refused.
- **Model** IDs can include deployment paths up to 256 characters without spaces or `::`. A one-call `--model` override keeps the destination, protocol and credentials. Use [registry import](model-registry.md) if you have a provider/model reference.
- **Context** is the actual combined window, from 1,024 to 100,000,000 tokens. The saved reply budget may use up to half. Reasoning can consume tokens before any answer appears. Use `--output-field max_completion_tokens` if an OpenAI Chat alias requires that field.
- **Extra request fields** go in `--extra-body '<JSON object>'`, merged into every request of the profile. Use it for a provider's own options, such as OpenRouter's routing. Mukade refuses a field it sets itself (`model`, `messages`, `tools`, `response_format`, the output limit and the others) and anything shaped like a credential.
- **System prompt.** `--system TEXT` or `--system-file FILE` sends it in the system role. For a model that refuses or ignores that role, save the profile with `--system-mode prepended`: the system prompt then goes ahead of the first user message.

### Keep profiles and keys in the vault

Pre-configure profiles with their keys in `endpoints.vault`, an encrypted file in the same data folder. Nothing in it is bound to one computer: copy the data folder, or `endpoints.vault` alone, onto another computer, set the same passphrase there, and the profiles are ready.

In PowerShell:

```powershell
$env:MUKADE_VAULT_PASSPHRASE = [Net.NetworkCredential]::new('', (Read-Host 'Vault passphrase' -AsSecureString)).Password
mukade endpoints add openrouter-1 --vault --key-stdin --protocol openai-chat --base-url https://openrouter.ai/api/v1 --model qwen/qwen3.5-27b --context-window 262144 --max-output 16384
mukade ask remote --endpoint openrouter-1 "When do CSV fields need quoting?"
```

In Bash or zsh:

```sh
read -rs MUKADE_VAULT_PASSPHRASE && export MUKADE_VAULT_PASSPHRASE
mukade endpoints add openrouter-1 --vault --key-stdin --protocol openai-chat --base-url https://openrouter.ai/api/v1 --model qwen/qwen3.5-27b --context-window 262144 --max-output 16384
mukade ask remote --endpoint openrouter-1 "When do CSV fields need quoting?"
```

`add` asks `API key for openrouter-1 (not shown):`. Paste the key and press Enter.

- **The key.** `--key-stdin` seals the key with the profile, so it needs no `--key-env`. In a terminal, Mukade asks for it and does not show what you type or paste. It also reads the key from a pipe or a file: `< openrouter.key` in Bash, `Get-Content openrouter.key | mukade endpoints add …` in PowerShell. Delete that file once the key is sealed, and never keep it in the portable folder. A byte order mark and the line break at the end are ignored. A vault profile may name `--key-env` instead and keep only its settings sealed.
- **The passphrase.** A vault takes at least 12 characters. Set `MUKADE_VAULT_PASSPHRASE` in every terminal that uses a vault profile. `mukade` and `mukade-chat` take it out of their environment when they start, and the desktop window takes it out too, so the harnesses, MCP servers and other programs they run never see it. A lost passphrase cannot be recovered: to start over, remove every vault profile, and the file goes with the last one.
- **Changing the passphrase.** With the current one in `MUKADE_VAULT_PASSPHRASE`, `mukade endpoints passphrase` asks for the new one twice without showing it, seals the vault again and reminds you to set `MUKADE_VAULT_PASSPHRASE` to the new one. From a pipe it takes the new passphrase as one line. A copy of the vault made before, on a stick or on another computer, still opens with the old passphrase: copy the new file over it.
- **With the passphrase set,** `mukade endpoints list` marks vault profiles with `"vault": true`, and `ask`, `models` and [room members](chat-remote.md) use them as any other profile. A wrong passphrase stops every saved profile, `endpoints.json`'s included, until you correct or unset it.
- **Without it,** the vault stays sealed and the profiles of `endpoints.json` work as before. `list` says the vault is sealed. Adding a profile to `endpoints.json` needs the passphrase while a vault exists, so that the two files never hold the same name.
- **Changing a profile.** `--replace` without `--key-stdin` keeps the sealed key, as long as the protocol and the base URL stay the same; to send the key to another address, give it again. `mukade endpoints remove NAME` removes a profile from whichever file holds it.
- **Where it opens.** Like the rest of the [data folder](chat.md#the-data-folder), the vault opens from a private folder on a local disk with file permissions, owned by the account that runs Mukade. FAT32 and exFAT, the usual formats of a USB stick, keep no file permissions: copy the folder onto the computer first. On Windows, a stick formatted NTFS works as it is. The file holds at most 64 KiB, enough for dozens of profiles; Mukade refuses a change that would go past it and keeps the vault as it was.
- **How it is sealed.** Argon2id (64 MiB, 3 passes) stretches the passphrase into the key of XChaCha20-Poly1305. Every save draws a new salt and nonce, and a file changed by hand does not open. The passphrase is read in Unicode composed form (NFC), so the same passphrase typed on macOS, Windows or Linux opens the same vault. Keys, the passphrase and the opened profiles are wiped from Mukade's memory once it is done with them. See [ADR-0009](../adr/ADR-0009-portable-profile-vault.md).

### Choose the OpenRouter provider

OpenRouter routes one model to several providers, which do not all behave alike. On 2026-12-18 the Alibaba endpoint of `qwen/qwen3.5-27b` dropped the system message whenever the request carried a JSON schema. Keep a profile off such a provider, or pin the ones you trust:

```sh
mukade endpoints add qwen-27b --protocol openai-chat --base-url https://openrouter.ai/api/v1 --model qwen/qwen3.5-27b --key-env OPENROUTER_API_KEY --context-window 262144 --max-output 16384 --extra-body '{"provider": {"ignore": ["alibaba"]}}'
mukade endpoints add qwen-27b-deepinfra --protocol openai-chat --base-url https://openrouter.ai/api/v1 --model qwen/qwen3.5-27b --key-env OPENROUTER_API_KEY --context-window 262144 --max-output 16384 --extra-body '{"provider": {"only": ["deepinfra/fp8"], "allow_fallbacks": false}}'
```

`reported_provider` in the `--json` answer names the provider that served the call. `tests/system_prompt_live.rs` checks that a profile's answers read the system prompt, by a code word and by the prompt tokens it adds.

## Structured answers

`--json` formats the CLI report. `--schema` describes the answer inside `text`. To use both, save the following as `answer.json`.

```json
{
  "type": "object",
  "properties": {"example": {"type": "string"}},
  "required": ["example"],
  "additionalProperties": false
}
```

```sh
mukade ask remote --endpoint local --schema answer.json --schema-name csv_case --schema-mode auto --json "Give one CSV field containing a comma."
```

Check `ok`, `truncated`, `warnings` and `structured_via`. Parse `text` as JSON and validate it against your schema before using it. Mukade checks JSON syntax, root type and required keys, with exceptions for complex roots such as `$ref`, `anyOf` and `oneOf`. The endpoint controls schema enforcement.

| Mode | How the request works |
| --- | --- |
| `strict` | Uses the adapter's native schema format where supported |
| `tool` | Forces one function whose arguments form the answer. Requires an object schema, no MCP and OpenAI Chat, Responses or Anthropic without effort. No external action runs. |
| `json` | Requests an object and supplies the schema as instructions on OpenAI Chat or Responses |
| `prompt` | Adds instructions and the schema to the system prompt. The model may ignore them. |
| `auto` | Starts with strict unless the exact registry variant explicitly lacks structured output. Then tries to select tool if advertised and allowed, JSON if available, or prompt. |

A call's setting overrides the profile. Automatic selection happens once before the request. A rejection does not trigger a retry in another format. To let the model choose actual tools, see [MCP and Vision](mcp-vision.md).

## Which models are available?

Run `mukade endpoints protocols` offline for the installed adapters. The [registry](model-registry.md) describes advertised models. `mukade models remote` reads a live endpoint. A listing may include models for other tasks or omit deployments that still accept prompts. Use `--json` to check `source`, protocol, IDs, windows and any truncation note. Discovery reads up to 10 pages and 10,000 entries under one `--timeout` deadline (default 120 seconds, zero disables it).

| Adapter | Where the list comes from |
|---|---|
| `gemini`, `gemini-ix` | `GET models`, with page tokens. Mukade drops the `models/` prefix from IDs. An input token cap alone cannot establish the combined context window. |
| `ollama`, `ollama-cloud` | `GET api/tags`, using each model's name including its tag |
| `anthropic`, `minimax` | `GET models` with the Messages headers and `after_id` pagination |
| `cohere` | `GET models` with `page_token` pagination |
| `github-copilot` | GitHub Models uses `/catalog/models` on the same host for a base path of `/inference`. Other bases use `GET models`. |
| `vertex`, `bedrock-api` | Use the provider's catalog and pass `--model` directly. Mukade refuses discovery on these inference endpoints. |
| Other adapters | `GET models` relative to the base, expecting an OpenAI-style `data` array with `id` fields. Gateways may omit this route. |

## Adapter reference

The roots below come from the [pinned SDK](#sources-and-verification). Supply `--base-url`
explicitly and check the address with your provider before sending a key. Mukade adds a trailing
slash. Use `--key-env`, or a key sealed in the [vault](#keep-profiles-and-keys-in-the-vault), for
every adapter except `ollama` (keyless) and `omlx`, `openai-chat` or `openai-responses` (key
optional). Keyed requests require HTTPS outside loopback. Mukade refuses redirects and reads only
the named key variable or the profile's sealed key.

The tables use canonical names from `mukade endpoints protocols`. The SDK's lowercase
names, such as `gemini_ix` and `open_router`, are also accepted. Use plain IDs without an SDK
namespace such as `gemini::`. Mukade refuses `::` and filters out IDs that the selected
adapter would silently shorten. For example, OpenAI Chat interprets `o3-mini-high` as
`o3-mini` with high effort. Use `--model o3-mini --effort high` instead. The SDK preserves
IDs such as `deepseek-r1-zero` and `qwen3.8-max` on this route. Native Ollama accepts
literal tags such as `local-small-high`. Discovery and saved profiles use the same rules.

**Where the IDs come from.** Hosted examples use the [models.dev catalog](https://models.dev/api.json)
consulted on 2026-12-17. IDs marked *SDK* come from the [genai examples](https://docs.rs/crate/genai/0.7.7/source/README.md)
or its [Baidu model table](https://docs.rs/crate/genai/0.7.7/source/src/adapter/adapters/baidu/adapter_impl.rs).
Local examples depend on what you installed. See the [provider documentation](#sources-and-verification)
before assuming an ID is still offered.

### Native APIs and local servers

| Protocol | Model family and example ID | Example base URL | Request and authentication |
|---|---|---|---|
| `openai-chat` | GPT, o-series, compatible servers · `gpt-4o-mini` | `https://api.openai.com/v1` | `chat/completions`, Bearer |
| `openai-responses` | GPT, o-series · `gpt-6-luna` | `https://api.openai.com/v1` | `responses`, Bearer |
| `anthropic` | Claude Haiku, Sonnet, Opus · `claude-sonnet-5-5` | `https://api.anthropic.com/v1` | `messages`, `x-api-key` |
| `minimax` | MiniMax · `MiniMax-M2.7-highspeed` | `https://api.minimax.io/anthropic/v1` | `messages`, `x-api-key` |
| `gemini` | Gemini and compatible Gemma models · `gemini-4-hydrogen` | `https://generativelanguage.googleapis.com/v1beta` | `models/{id}:generateContent`, `x-goog-api-key` |
| `gemini-ix` | Gemini Interactions · `gemini-4-hydrogen` | `https://generativelanguage.googleapis.com/v1beta` | `interactions`, `x-goog-api-key`, `store=false` |
| `vertex` | Gemini or Claude · `gemini-4-hydrogen` | `https://aiplatform.googleapis.com/v1/projects/PROJECT/locations/global` | Google publisher `generateContent` or Anthropic `rawPredict`, Bearer access token |
| `bedrock-api` | Bedrock Converse, e.g. Nova, Claude, Llama · `amazon.nova-lite-v1:0` | `https://bedrock-runtime.us-east-1.amazonaws.com` | `model/{id}/converse`, Bedrock API key as Bearer |
| `cohere` | Command · `command-r-08-2024` | `https://api.cohere.com/v1` | `chat`, Bearer |
| `ollama` | Installed tag · `gpt-oss:20b` | `http://localhost:11434` | `api/chat`, keyless |
| `ollama-cloud` | Hosted tag · `nemotron-3-super` | `https://ollama.com` | `api/chat`, Bearer |
| `omlx` | Local MLX models, use the ID served by oMLX | `http://127.0.0.1:8000/v1` | `chat/completions`, optional Bearer |

For Vertex, replace `PROJECT` and choose a supported location. Use a current token and a bare
`gemini…` or `claude…` ID. For Bedrock, choose the correct region and model or inference profile ID.
Mukade's build uses API keys for Bedrock. Mukade exposes neither the optional SigV4 feature nor the SDK's
indexed `Custom` adapters. For vLLM, llama.cpp, LM Studio, Azure deployments or a private
OpenAI-compatible gateway, see the [additional recipes](chat-remote.md#provider-recipes).

### Hosted model families

These adapters send Bearer credentials to `chat/completions`. The examples use the provider's ID
format.

| Protocol | Family and example ID | Base URL |
|---|---|---|
| `deepseek` | DeepSeek · `deepseek-v4-pro` | `https://api.deepseek.com/v1` |
| `mistral` | Mistral · `mistral-large-latest` | `https://api.mistral.ai/v1` |
| `xai` | Grok · `grok-4.6` | `https://api.x.ai/v1` |
| `kimi` | Kimi international · `kimi-k3` | `https://api.moonshot.ai/v1` |
| `moonshot` | Moonshot China · `kimi-k3` | `https://api.moonshot.cn/v1` |
| `mimo` | Xiaomi MiMo · `mimo-v2.6-pro` | `https://api.mimo.com/openai/v1` |
| `aliyun` | Qwen China · `qwen-plus` | `https://dashscope.aliyuncs.com/compatible-mode/v1` |
| `qwen-cloud` | Qwen international · `qwen-plus` *SDK* | `https://dashscope-intl.aliyuncs.com/compatible-mode/v1` |
| `bigmodel` | GLM · `glm-4.5-air` | `https://open.bigmodel.cn/api/paas/v4` |
| `zai` | GLM · `glm-4.5-air` | `https://api.z.ai/api/paas/v4` |
| `baidu` | ERNIE · `ERNIE-4.0-8K` *SDK* | `https://qianfan.baidubce.com/v2` |

**Baidu and Z.ai require the exact bases above.** The pinned SDK replaces a custom base for
these adapters. Mukade rejects any mismatch before sending the prompt or key. An OpenAI-compatible
proxy for these services can use `openai-chat` with its own address.

### Inference services and gateways

These services host multiple families. They use `chat/completions` and Bearer authentication,
with one exception below. Keep the provider prefix in an ID such as `openai/gpt-oss-120b`.

| Protocol | Example model ID | Base URL |
|---|---|---|
| `groq` | `openai/gpt-oss-120b` | `https://api.groq.com/openai/v1` |
| `fireworks` | `accounts/fireworks/models/glm-5p1` *SDK* | `https://api.fireworks.ai/inference/v1` |
| `together` | `stepfun-ai/Step-5` | `https://api.together.xyz/v1` |
| `nebius` | `Qwen/Qwen3-235B-A22B` *SDK* | `https://api.studio.nebius.ai/v1` |
| `github-copilot` | `openai/gpt-5.4-mini` *SDK* | `https://models.github.ai/inference` |
| `opencode-go` | `minimax-m3.1-flash` | `https://opencode.ai/zen/go/v1` |
| `openrouter` | `cohere/command-a` | `https://openrouter.ai/api/v1` |
| `aihubmix` | `gemini-3.1-pro-preview` | `https://aihubmix.com/v1` |
| `atlascloud` | `qwen/qwen3.5-flash` *SDK* | `https://api.atlascloud.ai/v1` |
| `requesty` | `openai/gpt-4o-mini` *SDK* | `https://router.requesty.ai/v1` |
| `api-route` | `claude-fable-5-1` *SDK* | `https://global.api-route.com/v1` |
| `heabsy` | `qwen38` *SDK* | `https://api.heabsy.com/v1` |
| `runcrate` | `meta-llama/Llama-3.3-70B-Instruct-Turbo` | `https://api.runcrate.ai/v1` |
| `cloudgpu` | `deepseek-v4.1-flash` *SDK* | `https://cloudgpu.app/v1` |
| `cheapaimodel` | `glm-5.3-flash` | `https://api.cheapaimodel.ai/v1` |
| `standardcompute` | `z-ai/glm-5.3-flash` | `https://api.stdcmpt.com/v1` |
| `uberllm` | `deepseek/deepseek-v4-flash` *SDK* | `https://api.uberllm.dev/v1` |
| `llmtr` | `qwen3-6-35b` | `https://llmtr.com/v1` |
| `morse` | `deepseek/deepseek-v4.1-flash` *SDK* | `https://inference.trymorse.ai/v1` |

- OpenCode Go uses `messages` and `x-api-key` for `minimax-…` model IDs.
- The SDK calls the GitHub Models adapter `github-copilot`. Use a GitHub Models token with
  inference access. This command runs independently of the local Copilot harness.
- Fireworks adds `accounts/fireworks/models/` to short names without a slash.
- Some services have several roots. For example, [Nebius Token Factory](https://docs.tokenfactory.nebius.com/)
  can use `https://api.tokenfactory.nebius.com/v1`. Check the endpoint issued for your account.

## Output limits, tools and JSON

A model's **capacity** and a request's **budget** serve different purposes. For a saved budget of 1,024 tokens,
`--max-tokens 512` on `ask remote` overrides that budget for the call. Reasoning may consume part
of it. For each profile, choose `--context-window` for the deployment and `--max-output` between 1
and half that window. The default is 1,024 when the window permits. An ad-hoc ask without a budget
leaves the default to the adapter and provider.

| API | Where the adapter puts the budget | Tool definitions | JSON Schema request |
|---|---|---|---|
| OpenAI Chat Completions | `max_tokens` or `max_completion_tokens` | `tools[].function` | `response_format` |
| OpenAI Responses | `max_output_tokens` | `tools[]` | `text.format` |
| Anthropic Messages | `max_tokens` | `tools[].input_schema` | `output_config.format` |
| Gemini generateContent | `generationConfig.maxOutputTokens` | `tools[].functionDeclarations` | `generationConfig.responseJsonSchema` |
| Gemini Interactions | `generation_config.max_output_tokens` | `tools[]` with type `function` | `response_format.schema` |
| Ollama | `options.num_predict` | `tools[].function` | `format` |
| Bedrock Converse | `inferenceConfig.maxTokens` | `toolConfig.tools` | Unavailable with this adapter |
| Cohere v1 | `max_tokens` | Unavailable with this adapter | Unavailable with this adapter |

`--output-field` overrides the field name only for `openai-chat`. Mukade checks known
incompatible combinations before starting an MCP process or contacting a server. They return
exit code 2 with `kind: "unsupported"`. Mukade never increases the output budget automatically.

| Route | How to choose `--effort` |
|---|---|
| Claude with a fixed thinking budget, including Sonnet 4.5 on Anthropic, Vertex and Bedrock | The output limit must exceed 1,024 for `minimal` or `low`, 8,000 for `medium`, and 24,000 for `high`, `xhigh` or `max`. For example, use `--effort high --max-tokens 32000` if your deployment allows it. The default profile limit of 1,024 leaves no room for an answer even at low effort. |
| Claude with adaptive thinking | The fixed budgets above do not apply. Mukade rejects `zero` and its alias `none` where the SDK cannot disable thinking reliably, including Sonnet 5.5 and Opus 5.5. |
| Gemini 4 Hydrogen | Use `low`, `medium` or `high`. Both Google APIs map `xhigh` and `max` to high in `genai 0.7.7`. Mukade refuses `zero`, `none` and `minimal`. |
| Bedrock Converse | The adapter forwards effort for Claude, Nova 2 and OpenAI. Leave it unset for other publishers such as Meta and Mistral. With Nova, the SDK drops the output limit at `high`, `xhigh` or `max`, so Mukade refuses that combination. |
| Cohere v1 and OpenCode Go's MiniMax route | Omit both `--effort` and `--schema`. Cohere v1 also requires omitting `--mcp`. |

```powershell
# Request a JSON object from the model. The shell quotes preserve the inline schema.
mukade ask remote --endpoint local --schema '{"type":"object","properties":{"answer":{"type":"string"}},"required":["answer"]}' "Give one example of a parser."

# Allow calls to tools on a trusted MCP server, for this run only
mukade ask remote --endpoint local --mcp http://127.0.0.1:8765/mcp --max-tool-rounds 3 "Use the status tool and summarize the result."
```

`--json` wraps Mukade's own output for scripts. `--schema` asks the model for structured text.
Use [`--schema-mode`](model-registry.md#structured-answers-and-tools) to control how the schema
is sent. Enforcement depends on the route and model. Mukade locally parses JSON and checks only the
root type and required keys, skipping those checks for a root with `$ref`, `oneOf` or `anyOf`.
Validate nested fields in your application before acting on them.

`--mcp` offers the server's tools and returns their results until the model answers or hits
a limit. Verify support for tools, schemas, their combination and [images](mcp-vision.md)
on your exact route. See [ask options and failure reports](ask-and-models.md#use-the-answer).

- After tool discovery, Mukade refuses names that would enable hosted tools. Rename
  `web_search` on your MCP server for OpenAI Responses, Anthropic, Vertex Claude, MiniMax
  and OpenCode Go's MiniMax route. Gemini reserves names such as `googleSearch`
  (generateContent) and `google_search` (Interactions).
- Gemini generateContent must finish a tool request with `STOP`. Interactions must report
  `requires_action` with fresh function call IDs. A failed, cancelled or pending interaction
  cannot trigger an MCP action. A repeated ID, echoed result or unsupported step stops the batch.
- With `store=false`, Interactions replays ordered text, thought signatures, summaries, calls
  and results from memory. Only the next request receives this round's tool images.
- Native Ollama and Ollama Cloud receive one tool message per result, in call order.
  OpenCode Go receives one `x-opencode-session` identifier across all turns of the same ask.

## Sources and verification

- **Adapter coverage and request shapes** come from [Mukade's dependency pin](../../Cargo.toml),
  the [genai 0.7.7 adapter table](https://docs.rs/crate/genai/0.7.7/source/src/adapter/adapter_kind.rs),
  [shared adapters](https://docs.rs/crate/genai/0.7.7/source/src/adapter/adapters/all_adapters.rs)
  and [native implementations](https://docs.rs/crate/genai/0.7.7/source/src/adapter/adapters/).
  [Mukade's provider module](../../src/chat/remote/provider.rs) maps each profile to its adapter.
- **Compatibility rules** follow [Claude thinking budgets](https://platform.claude.com/docs/en/build-with-claude/extended-thinking),
  [Hydrogen thinking levels](https://aistudio.google.com/docs/whats-new-gemini-4-hydrogen#understanding-thinking-levels)
  and [stateless function calls](https://aistudio.google.com/docs/function-calling#stateless-function-calling).
  Upstream describes the pinned SDK limitations for [Claude thinking](https://github.com/jeremychone/rust-genai/pull/416),
  [parallel Ollama results](https://github.com/jeremychone/rust-genai/pull/419) and
  [OpenCode Go sessions](https://github.com/jeremychone/rust-genai/pull/421).
- **Example IDs** come from the [SDK examples](https://docs.rs/crate/genai/0.7.7/source/README.md),
  the [models.dev catalog](https://models.dev/api.json) and the [provider recipes](chat-remote.md#where-the-recipes-come-from).
  In models.dev, `limit.context` and `limit.output` describe capacities. `tool_call` and
  `structured_output` guide `--schema-mode auto` for linked profiles. The
  [local registry](model-registry.md) refreshes on catalog commands and imports. Mukade never
  learns settings from failures or silently changes saved profiles. The selected endpoint
  supplies live listings.
- **Provider details** are in [OpenAI's model guide](https://developers.openai.com/api/docs/models),
  [Claude models](https://platform.claude.com/docs/en/models/overview),
  [Gemini 4 Hydrogen](https://aistudio.google.com/docs/models/gemini-4-hydrogen),
  [Google Interactions](https://ai.google.dev/api/interactions),
  [Vertex AI](https://cloud.google.com/vertex-ai/generative-ai/docs/models),
  [Bedrock](https://docs.aws.amazon.com/bedrock/latest/userguide/models-supported.html),
  [GitHub Models](https://docs.github.com/en/rest/models/catalog),
  [Cohere](https://docs.cohere.com/docs/models) and [Ollama](https://docs.ollama.com/api/chat).
- **What we test** is the adapter mapping against the pinned SDK and
  [requests to a loopback server](../../tests/ask_remote.rs), including Gemini structured output
  and signed tool continuation. For Baidu and Z.ai the tests check the fixed-address restriction.
  These tests use no live provider credentials and cannot establish account access or uptime.
