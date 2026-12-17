# Remote room members

A room's members may be local or remote: a model reached over an API joins a
[chat room](chat.md) as one more member. Read this page to describe an endpoint once, put its model
in a room, and find the `endpoints add` line for your provider. See
[remote models and providers](remote-models.md) for all 42 adapters, model families, native
Gemini and Ollama examples, request formats and sources.

## Examples

```powershell
# Describe an endpoint once: the profile holds the name of the key's variable, never the key
mukade chat endpoints add gpt --protocol openai-chat --base-url https://api.openai.com/v1 --model gpt-6-luna --key-env OPENAI_API_KEY --context-window 1050000 --max-output 16000

# Every profile, one JSON line each; key_set says whether its variable is set in this terminal
mukade chat endpoints

# Put the model in the room "design", from a terminal where its variable is set
$env:OPENAI_API_KEY = 'YOUR_OPENAI_API_KEY'
mukade chat remote gpt --room design

# The same model again, named critic, as a lead: at most 3 answers, gone after 600 s with nothing for it
mukade chat remote gpt --room design --name critic --role lead --max-replies 3 --listen 600

# A member asks it: only a message addressed to it is answered
mukade chat send --room-id <id> --member-handle <handle> --text "@gpt is this plan sound?"

# Take a profile out
mukade chat endpoints remove gpt
```

On macOS or Linux the key is set with `export OPENAI_API_KEY=YOUR_OPENAI_API_KEY`; the rest is the
same.

## What a remote member is, and is not

Design: [ADR-0007](../adr/ADR-0007-remote-room-members.md) (Proposed).

- **It is** a room member like any other, run by its own process (`mukade chat remote`): it joins
  with harness `remote`, reads the room and answers with messages. It is a reviewer or a second
  opinion.
- **It is not** an agent that edits: it has no tools, no files and no shell. For that, move the
  session into OpenCode or Pi, which can point at any endpoint
  ([moving a session](moving-sessions.md#mukade-hop)).
- Moving a session (`hop`, summaries, native compaction, export, import) never calls a remote
  model.

## Endpoint profiles

To import a profile from the [local models.dev registry](model-registry.md), run
`mukade endpoints add hydrogen --from google/gemini-4-hydrogen --key-env GEMINI_API_KEY`.
The profile fixes the destination, model, window and answer budget when you add it.
Room members use those saved values. They never refresh the catalog or run tools.

First describe the endpoint once. The key stays in an environment variable: the profile holds its
name, never its value.

```powershell
mukade chat endpoints add gpt --protocol openai-chat --base-url https://api.openai.com/v1 --model gpt-6-luna --key-env OPENAI_API_KEY --context-window 1050000 --max-output 16000
mukade chat endpoints add claude --protocol anthropic --base-url https://api.anthropic.com/v1 --model claude-sonnet-5-5 --key-env ANTHROPIC_API_KEY --context-window 1000000 --max-output 16000
mukade chat endpoints add local --protocol openai-chat --base-url http://127.0.0.1:8000/v1 --model qwen3-32b --context-window 32768
```

Each prints the profile as it was saved, the base URL ending with `/`:

```text
{"status":"added","name":"local","protocol":"openai-chat","base_url":"http://127.0.0.1:8000/v1/","model":"qwen3-32b","context_window":32768,"max_output":1024}
```

| command | what it does |
|---|---|
| `mukade endpoints` (`mukade chat endpoints`) | every profile, one JSON line each; `key_set` says whether its variable is set in this terminal, never its value |
| `mukade endpoints protocols` | list the installed protocol names as JSON without reading a profile or contacting a provider |
| `mukade endpoints add <name> …` | add a profile (also under `mukade chat endpoints add`); shared by `mukade chat remote`, `mukade ask remote --endpoint`, and `mukade models remote --endpoint` |
| `mukade endpoints remove <name>` | take one out (also under `mukade chat endpoints remove`); a name no profile has is refused (`unknown_endpoint`, exit 2) |

A profile's name is `a`-`z`, `0`-`9`, `-` and `_`, at most 32 characters, starting with a letter or
a digit, and not `all`. The profiles are kept in `<data folder>/endpoints.json`, private to the user
and written whole ([where its files go](configuration.md#where-its-files-go)), so these commands
refuse a data folder that chat refuses (`data_folder_refused`, exit 2;
[the data folder](chat.md#the-data-folder)). Concurrent edits take turns updating the profile file.
You can manage profiles while the room service is stopped. Set the key variable in the terminal
running `chat remote`, `ask remote` or `models remote`.

| option of `add` | rule |
|---|---|
| `--protocol` | choose a name from `mukade endpoints protocols`. The [adapter reference](remote-models.md#adapter-reference) gives each API root and authentication method. The choice stays fixed when the model changes |
| `--base-url` | the address the protocol's path is joined to, e.g. `https://api.openai.com/v1`; a `/` is added at its end. A credential in it is refused, and not repeated in the error: a user or a password, a key in a known format, a JWT, or a query parameter such as `key`, `api_key`, `token`, `code`, `subscription-key` or `sig`, or one whose value looks like a token. An account, gateway or deployment id in the host or the path (Cloudflare's AI Gateway, Vertex AI, an Azure deployment) is taken. With a key, plain `http` is accepted only to this computer (`localhost`, `127.0.0.1`, `::1`). Only `openai-chat` and `openai-responses` allow a query. Baidu and Z.ai require their exact API roots |
| `--model` | the provider's ID, up to 256 characters without spaces or `::`. Mukade refuses reasoning suffixes when the [selected adapter](remote-models.md#adapter-reference) would change the ID. OpenAI Chat shortens `o3-mini-high`, while native Ollama preserves `local-small-high` |
| `--key-env` | the name of the variable that holds the key (`OPENAI_API_KEY`, not `$OPENAI_API_KEY`): letters, digits and `_`, not starting with a digit. Omit it for `ollama`. It is optional for `omlx`, `openai-chat` and `openai-responses` and required for every other adapter. A value that looks like a key (a key's shape, more than 64 characters, or lowercase letters and digits over 24) is refused. `--key`, `--api-key`, `--token` and `--api-token` are refused; no error repeats a value typed on the command line |
| `--from` | link a provider/model variant instead of passing `--model`. `--offline` uses a local snapshot. Check the destination before opting in to `--use-catalog-url` |
| `--schema-mode` | optional default for `ask remote --schema` only. See [structured answers](model-registry.md#structured-answers-and-tools) |
| `--context-window` | required unless imported from `limit.context`. The model's window in tokens, as its provider documents it, from 1024 to 100,000,000: mukade never guesses one |
| `--max-output` | the most output tokens of one answer: 1024 by default, at most half the window. Imported profiles also respect a positive `limit.output`. A reasoning model spends part of it before it writes: give it several thousand |
| `--output-field` | `openai-chat` only: the name the request gives the output limit, `max_tokens` or `max_completion_tokens`. Left out, the provider library picks `max_completion_tokens` for a model named `gpt-5…`, `gpt-6…`, `o1…`, `o3…` or `o4…` and `max_tokens` otherwise; a gateway's or Azure's alias of a reasoning model (`gpt5-prod`) needs `max_completion_tokens`, or OpenAI answers 400 |
| `--replace` | change the profile of that name (the line says `"status":"replaced"`); without it, a name already taken is refused (`endpoint_exists`, exit 2) |

A profile that breaks a rule is refused before anything is written: `invalid_endpoint` and the rule
(exit 2), or a usage message (exit 1) for a missing option, a key given as an option or a bad name.
These refusals were tried on 2026-12-08 against a scratch data folder: a key over `http` to another
computer, a credential in the query, a model the library would rename, `--key`, an `anthropic`
profile without `--key-env`, `--output-field` on `anthropic`, an output limit over half the window,
a window missing or under 1024, a key given to `--key-env`, a bad name, and a name already taken.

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
  warn ([what it does](#what-it-does), point 4).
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

## Put a model in a room

From a terminal where its variable is set:

```powershell
mukade chat remote gpt --room design
mukade chat remote claude --room design --name critic --role lead --max-replies 3 --listen 600
```

| option | what it does |
|---|---|
| `--room <name>` | the room to join; opened when there is none. The service is started when it is not running |
| `--name <name>` | its name in the room; by default the profile's, or the same with `-2` … `-9` when the room used it already. A room never gives a name twice, so a member started again has a new name: address the one its `joined` line shows. After `-9`, choose one with `--name` |
| `--role <role>` | `peer` (default) or `lead`: a remote member answers with messages, so it is never a worker or an observer |
| `--max-replies <n>` | the answers it gives before it leaves (10 by default, at most 1000) |
| `--max-tokens <n>` | the output limit of one answer (the profile's `--max-output` by default) |
| `--listen <seconds>` | it leaves after this long with nothing addressed to it (3600 by default, at most 86400) |

Before it joins, and before it starts the service, it reads the profile and the key. Nothing is
written to the room when:

- the profile does not exist (`unknown_endpoint`, exit 2);
- the variable the profile names is not set (`key_missing`, exit 2), or holds a control character
  inside the key (`key_unusable`, exit 2); spaces and line breaks around the key are removed;
- `--max-tokens` is above half the window, or the window leaves too little for the conversation
  ([what it does](#what-it-does), point 3): `invalid_arguments`, exit 2.

A mistake in the command line itself, such as `--role worker` or `--listen 0`, is a usage message
(exit 1).

A run with the `local` profile above, no server listening and nothing addressed to it (Linux,
2026-12-08, the same debug build as the recipes), shows the three kinds of line it writes: `joined` and
`done` on standard output, the notice on standard error:

```text
> mukade chat remote local --room design --listen 2
{"status":"joined","room":"design","room_id":"69baa0da…","member":"local","member_id":"46dd9954…","harness":"remote","role":"peer","endpoint":"local","model":"qwen3-32b","max_replies":10,"max_tokens":1024,"listen_seconds":2}
mukade: local (qwen3-32b, remote) is in room design: what is addressed to it goes to http://127.0.0.1:8000/v1/; Ctrl-C makes it leave
{"status":"done","reason":"listen","replies":0,"member":"local","left":true}
```

## What it does

1. It joins with harness `remote`, so `members`, the join event and an export show it as remote,
   and with the member credential, never the host's: what it writes is never the user's.
2. It waits for a message or a signal addressed to it (`@gpt …`). One written to the whole room is
   no reason to call the model: it is read with the next addressed one.
   It reads one page at a time and keeps a bounded history for the model. The first page fixes the
   last event for the turn. New arrivals can trigger another turn after the current reply.
3. It sends the model the room as one conversation: its own earlier messages as its turns, the
   others' as the user's, each headed with the sender, `(the user)` for the host, `to you` when
   addressed to it.
   - It fits the declared window, less the output limit, a margin (a twentieth of the window, at
     least 256 tokens) and its own instructions, counted on an estimate measured to be at least what
     the common tokenizers count (OpenAI's, Qwen, DeepSeek, Llama 3, Mistral Nemo, Gemma 3, GLM,
     gpt-oss). A window that leaves fewer than 256 tokens for the conversation is refused before the
     member joins. When nothing is left to send, no call is made (`"status":"skipped"`).
   - The estimate: a token for each digit, at least one for each word or run of punctuation, a
     little under half a token for each letter, a token for each character of a long word mixing
     letters and digits (an id, a hash, base64), and what its script takes for a character outside
     ASCII. It counts about 1.8 times what OpenAI counts for English and code, more for some
     scripts: the model then reads less of the history, never more than fits.
   - The newest message addressed to it and the one that woke it have priority. Mukade can cut
     their starts to make room. It spends the rest of the window on the messages around them.
   - Its own answer comes right after what it answered, even when another question arrived during
     the call; its notices are not part of it.
   - Every text is masked (`[masked: …]`) where it looks like a credential, and loses its control
     characters. Reasoning the model writes before its answer (`<think>…</think>`) is left out,
     whatever the protocol.
4. It answers the senders with one message, and prints one JSON line on standard output
   (`"status":"replied"`): the event it sent, the events it answered, the range of events the model
   read with the estimate of their tokens, and the usage the provider reported (prompt, completion,
   cached and reasoning tokens). mukade computes no cost and keeps no price.
   - Several messages addressed to it in one batch get one answer, to all their senders. If some
     addressed events did not fit in the prompt, `out_of_context` lists their IDs. An answer longer
     than a room message (65,536 bytes) is cut and ends with
     `[mukade cut this answer: it was longer than a room message]`.
   - A `warning` says when the provider counted fewer than half the prompt tokens it counted before
     for as much text (on the first answer, fewer than an eighth of the estimate): the server may
     have cut the context (Ollama does it silently: raise its context length).
   - An answer the provider stopped at the output limit (`"truncated":true`) reaches the room with
     `[the model stopped at its output limit: this answer may be incomplete]` at its end.
   - The member withholds an answer that contains its configured key or matches the room's
     credential filter (`"status":"withheld"`) and sends a notice. A provider-reported model name
     containing that key is omitted from the report. Other rejected replies are reported as
     `"status":"unsent"`. Both withheld and unsent replies count against `--max-replies`.
5. Failures:
   - A 408, 409, 429, 5xx, a timeout (300 s for a call, 10 s to connect) or a lost
     connection is tried again up to three times in all, after the `Retry-After` the provider asked
     for (at most 30 s), else after 2 s and 4 s.
   - When a batch cannot be answered, its line says `"status":"failed"`, and the senders read
     `<name> could not answer: <reason>`, with the HTTP status and never the provider's text.
   - A 400, 413 or 422 for a conversation of at least 512 estimated tokens may mean it is longer than
     the model takes: the batch is asked again with half of it, at most twice, and the member keeps
     that limit (`context_limit` and a `warning` on the `replied` line: declare the window the model
     really has).
   - Any other 4xx, a redirect (never followed), or three batches in a row that failed, end it
     (exit 4, `provider_failure`).
   - A call the provider answered with no text was paid for: its line has the `usage`, and it counts
     against `--max-replies`. When the model spent the whole output limit before writing
     (`"reason":"output_limit"`), the senders read that `--max-tokens` must be raised.
6. It leaves the room at `--max-replies`, after `--listen`, on Ctrl-C, SIGTERM or SIGHUP (on Windows
   also Ctrl-Break, closing the console, logging off and shutting down).
   - It listens for these from its start: one that comes while it joins makes it leave as soon as it
     has joined. Started with SIGHUP ignored (`nohup`) or SIGINT ignored (a background job of a
     script), it keeps ignoring them.
   - A stop that comes within a second of the first is the same one told twice (a closing terminal
     sends SIGHUP twice); a later one does not wait for the leave, and neither does a room that does
     not answer it within 10 seconds.
   - The last line is `{"status":"done","reason":…,"left":…}`. `max_replies`, `listen`, `stopped`,
     `room_closed`, `retired` (the host retired it) or `role_changed` (the host made it a worker or
     an observer: it checks before every call and spends nothing then) exit 0; `provider_failure`
     exits 4; `error`, when the room itself failed, exits with that error's code.
   - `"left":false` says it could not leave (the service was stopped first): it stays listed in
     `members` until the host retires it or the room is closed.
   - Its lines are a report for whoever runs it: a standard output closed early does not stop it,
     unlike the other commands, which end there. It keeps answering in the room until one of the
     ends above.

## Limits

| limit | detail |
|---|---|
| what leaves the machine | the room's text, masked, goes to the provider of every remote member in it: everyone in the room should know. The room's members see the `remote` harness in `members` |
| one call per answer | no streaming, no tools, no response format, no temperature, no reasoning setting |
| proxy | `HTTPS_PROXY` and `NO_PROXY` are honoured for a remote host. An endpoint on this computer is reached directly, never through a proxy, so a key sent over plain `http` stays on the machine. The Windows system proxy is not read |
| desktop | the desktop app does not start remote members yet; it shows one in the room like any member |
| verified | an in-process service with a mock provider in the test suite, and the command run on Linux against a mock server. A real provider, the Windows build and a corporate proxy are not yet tried **[U]** |

## See also

- [Local chat between harness instances](chat.md): the service, rooms, roles, the host, launch and connect.
- [Stores, executables and files](configuration.md): the data folder, where `endpoints.json` is kept.
- [Exit codes and troubleshooting](troubleshooting.md#remote-members): `key_missing`, `invalid_endpoint`, `endpoints_unreadable`, a member that answers nothing.
- [Moving a session](moving-sessions.md#mukade-hop): `hop` into OpenCode or Pi, for a model that should edit.
- [Automation and hosts](automation.md#using-mukade-as-a-library): the cargo feature `remote`, on by default.
- [ADR-0007](../adr/ADR-0007-remote-room-members.md): the decision, its rules and what is not yet verified.
