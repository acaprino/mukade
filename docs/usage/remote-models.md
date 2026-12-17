# Remote models and providers

Mukade can send a prompt directly to a model with `mukade ask remote` or invite the model into a
[room](chat-remote.md). Both use the **42 built-in adapters** enabled in Mukade's build of
`genai 0.7.7`. This page covers text answers, including tool calls and structured output where
supported. Embeddings, audio generation and image generation are outside these commands.

Three choices determine what happens when you ask a question.

| Option | What to choose | Example |
|---|---|---|
| `--protocol` | The adapter that builds the request, handles authentication and reads the answer | `gemini` |
| `--base-url` | The API root supplied by the service, including its version or deployment path | `https://generativelanguage.googleapis.com/v1beta` |
| `--model` | The exact model ID or deployment name accepted at that root | `gemini-4-hydrogen` |

Choose an adapter explicitly or use [`endpoints add --from`](model-registry.md) to import
one from the provider's metadata. For example, Claude through Anthropic uses `anthropic` and
`claude-sonnet-5-5`. Claude through Vertex uses `vertex`, a Google access token and a Vertex ID
such as `claude-sonnet-5-5@default`. The native OpenRouter adapter uses `openrouter` and OpenRouter's
own ID. Changing just `--model` keeps the same adapter, address and credentials.

## Find a model and try it

In the examples, set the named environment variables in the terminal that will make the call.
Pass only the **variable name** to `--key-env`. A prompt goes to the selected endpoint verbatim.
Calls may be billed.

```powershell
# Offline, one JSON object with the protocol names in this installation
mukade endpoints protocols

# Ask Google's catalog which IDs it advertises
mukade models remote --protocol gemini --base-url https://generativelanguage.googleapis.com/v1beta --key-env GEMINI_API_KEY --json

# Save a profile, then ask Gemini 4 Hydrogen through generateContent
mukade endpoints add hydrogen --protocol gemini --base-url https://generativelanguage.googleapis.com/v1beta --model gemini-4-hydrogen --key-env GEMINI_API_KEY --context-window 1048576 --max-output 8192
mukade ask remote --endpoint hydrogen "Give me two ways to test a parser."
mukade models remote --endpoint hydrogen

# The same model through Interactions, with no saved profile
mukade ask remote --protocol gemini-ix --base-url https://generativelanguage.googleapis.com/v1beta --model gemini-4-hydrogen --key-env GEMINI_API_KEY --max-tokens 8192 "Suggest a boundary test."

# Claude through Anthropic Messages
mukade ask remote --protocol anthropic --base-url https://api.anthropic.com/v1 --model claude-sonnet-5-5 --key-env ANTHROPIC_API_KEY --max-tokens 8192 "Review this invariant."

# Local Ollama, using a tag installed on this machine
mukade models remote --protocol ollama --base-url http://localhost:11434
mukade ask remote --protocol ollama --base-url http://localhost:11434 --model gpt-oss:20b "Explain a race condition."
```

A saved profile is local to this user. `mukade endpoints list` shows profiles and whether their
key variables are set. `mukade chat remote hydrogen --room design` uses the saved profile as a
room member with no tools. [Profile management and room limits](chat-remote.md#endpoint-profiles)
also cover changing the model, choosing the output field and using local servers.

## Which models are available?

**The tables list every adapter and give example model IDs.** Mukade accepts other IDs, including
new deployments, without a release. Availability varies by service, account, region and date.
Use the provider's catalog to confirm that an ID supports chat and the features you need. A listing
may include models for other tasks. An endpoint can also accept chat requests while offering no
model list.

Use [`mukade models search`](model-registry.md) to compare variants in a local snapshot of
models.dev. `mukade models remote` reads the selected endpoint on demand. With `--json`, look for
`source: "endpoint"`, the protocol, the URL, the model IDs and the note about the source or
truncation. A missing limit means the endpoint supplied no usable value. The command keeps up to
10,000 models and follows up to 10 pages on paginated routes. One `--timeout` covers the
entire listing, including all pages and response bodies. Use `--timeout 0` for no deadline.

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
slash. Use `--key-env` for every adapter except `ollama` (keyless) and `omlx`, `openai-chat` or
`openai-responses` (key optional). Keyed requests require HTTPS outside loopback. Mukade
refuses redirects and reads only the named key variable.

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

A model's **capacity** and a request's **budget** serve different purposes. For Gemini 4 Hydrogen,
Google documents 1,048,576 tokens shared by input and output and 65,536 tokens of default synchronous
output capacity. The example profile requests up to 8,192 per answer. A smaller
`--max-tokens 2048` on `ask remote` overrides that budget for the call. Reasoning may consume part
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
mukade ask remote --endpoint hydrogen --schema '{"type":"object","properties":{"answer":{"type":"string"}},"required":["answer"]}' "Give one example of a parser."

# Allow calls to tools on a trusted MCP server, for this run only
mukade ask remote --endpoint hydrogen --mcp http://127.0.0.1:8765/mcp --max-tool-rounds 3 "Use the status tool and summarize the result."
```

`--json` wraps Mukade's own output for scripts. `--schema` asks the model for structured text.
Use [`--schema-mode`](model-registry.md#structured-answers-and-tools) to control how the schema
is sent. Enforcement depends on the route and model. Mukade locally parses JSON and checks only the
root type and required keys, skipping those checks for a root with `$ref`, `oneOf` or `anyOf`.
Validate nested fields in your application before acting on them.

`--mcp` offers the server's tools and returns their results until the model answers or hits
a limit. Verify support for tools, schemas, their combination and [images](mcp-vision.md)
on your exact route. See [ask options and failure reports](ask-and-models.md#remote-api-endpoints-mukade-ask-remote-and-mukade-models-remote).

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
