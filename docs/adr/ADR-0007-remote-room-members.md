---
adr_id: ADR-0007
version: 1
title: A room member may be a remote model, reached through genai with no tools; moving a session stays between harnesses
status: Proposed
author: Alfio Caprino
scope:
  paths:
    - src/chat/remote/**
    - src/cli/chat.rs
    - src/chat/lifecycle.rs
    - src/bus/chat_domain.rs
    - src/bus/secrets.rs
    - Cargo.toml
    - .github/verify.json
  modules:
    - "mukade::chat::remote"
    - "mukade::cli::chat"
  domains:
    - local-mcp-chat
    - remote-members
    - dependency-policy
governs_symbols:
depends_on:
  - ADR-0003
  - ADR-0004
created_from_task: remote-chat-members
proposed_on: 2026-12-08
proposed_at_sha: 6d66633d391d404d33feff582f4bd5fac159a5e1
accepted_on: null
accepted_at_sha: null
last_verified_sha: null
retired_on: null
retired_reason: null
supersedes:
superseded_by: null
changes:
---

# ADR-0007: A room member may be a remote model, reached through genai with no tools; moving a session stays between harnesses

<!-- adr-header:start -->
Version 1 · Proposed 2026-12-08 by Alfio Caprino · not yet Accepted
<!-- adr-header:end -->

This record stays Proposed until the owner has run a remote member against a real provider on a
released Windows build; `accepted_on` is then set and the run is recorded under `docs/verification/`.

## Context and Problem Statement

A chat room (ADR-0003) holds harness instances: Claude Code, Codex, OpenCode, Pi and Antigravity,
each with its own tools, its own session and its own model. The owner wants a room's members to be
local or remote without the room caring: a model reached over an API (OpenAI, Anthropic, a local
vLLM or llama.cpp server, OpenRouter, the owner's own gateway) should be able to take part in a
conversation as a member, for example as a reviewer or a second opinion.

Until this record, mukade called no model: "mukade holds no API key and calls no provider"
(`src/summary.rs:4-5`). A summary is written by the source harness's own program.

The owner asked on 2026-12-08 whether a library should carry the provider protocols, so that mukade
does not maintain them as the owner's LLM gateway had to. The survey of that day found no official
Rust SDK from OpenAI or Anthropic, and three serious crates on reqwest 0.13, the major version mukade
already pins: `async-openai` 0.43 (typed on OpenAI's own API; compatible servers need its raw-JSON
mode), `genai` 0.7.7 (native adapters for OpenAI Chat and Responses, Anthropic, Gemini and some forty
more, plus any OpenAI-compatible endpoint) and `rig-core` 0.47 (an agent framework, twenty breaking
minors in 2026). No crate gives a model's context window or its price.

The owner also drew the line: a chat is one thing, moving a session into a harness another. A hop
creates a native session in a harness, and the harness calls its own provider; that stays as it is.

## Decision Drivers

- The room treats every member alike: being local or remote must not change the room's protocol.
- No second gateway inside mukade: no tool loop, no streaming, no reasoning replay, no price table,
  no model catalog. (A room member still has none. `mukade ask remote --mcp`, added later, runs a
  bounded tool loop with the MCP servers its caller names; see `docs/usage/ask-and-models.md`.)
- A key is never written to a file, a room, a log or a report.
- What a remote member reads leaves the machine; whoever is in the room must be able to see that a
  remote member is there.
- A remote member spends money with no person in the loop: its spending has a bound.
- The Windows release builds with what its runner has: no NASM, no CMake, no global set-up.
- Moving a session, summaries, native compaction, export and import keep their behaviour
  (ADR-0003 INV-008).

## Decision

1. **A remote member is a process of its own: `mukade chat remote <endpoint> --room <name>`.** It
   starts the service when needed, joins the room with the member credential (never the host's) as
   harness `remote`, with role `peer` or `lead` only (a worker or an observer cannot send), and never
   binds a native session. By default its name is the endpoint profile's name, or that name with
   `-2` … `-9` when the room already used it. It waits for messages addressed to it
   (`wait` with `addressed_only`), reads the room up to its end and acknowledges what it read,
   answers the senders with one message per batch, and leaves the room when it stops: at its bounds,
   on Ctrl-C, SIGTERM or SIGHUP (on Windows also Ctrl-Break, the console's close, the log-off and
   the shutdown), which it listens for from its start, so that one coming while it joins is kept;
   the last line says whether it could leave (`"left"`). A SIGHUP or SIGINT the process started
   with ignored (`nohup`, a background job of a script) stays ignored. The stops are counted: one
   that comes within a second of the first is the same one told twice (a closing terminal sends
   SIGHUP from the shell and again from the kernel, a fraction of a millisecond apart) and does not
   cut the leave; a later one does, and a leave the room does not answer within 10 seconds is given
   up. Nothing written to a terminal that is gone stops the leave. The service it starts is detached from the
   terminal on every platform (its own process group on Unix, as `CREATE_NO_WINDOW` already did
   on Windows): a Ctrl-C sent to the terminal's group would otherwise stop the service every room
   shares before the member could leave. The room
   closed, the member retired by the host, or given a role that cannot send end it with that reason
   and exit 0; it checks its role before every call, so a member made an observer spends nothing.
2. **The provider is called through `genai`, pinned to `=0.7.7` with its default features off.** Only
   `src/chat/remote/provider.rs` names it, and no genai type is part of mukade's public API, so an
   upgrade touches one file. Each profile names its protocol and the adapter is set from it, never
   inferred from the model's name: `openai-chat` (Chat Completions, for any OpenAI-compatible server,
   Ollama's `/v1/` included), `openai-responses` and `anthropic` (Messages). One non-streaming call
   per answer, with the profile's output limit and nothing else: no tools, no response format, no
   temperature, no reasoning setting. On `openai-chat` the library names the limit from the model's
   name (`max_completion_tokens` for `gpt-5`, `gpt-6`, `o1`, `o3`, `o4`, `max_tokens` otherwise); a
   profile may name it instead (`--output-field`), for a gateway's or Azure's alias of a reasoning
   model. Reasoning written before the answer (`<think>…</think>` at its start) is left out by
   mukade, the same for every protocol; the library's own extraction, which only its OpenAI adapter
   has and which takes the first pair anywhere in the text, is not used.
3. **Endpoint profiles live in `<data dir>/endpoints.json`, written private and atomically** by
   `mukade chat endpoints add` and `remove`. A profile holds the protocol, the base URL, the model,
   the *name* of the environment variable that holds the key (never the key), the context window and
   the output limit. The window and the limit are declared by the user: mukade never guesses a
   window and computes no cost. A key is refused over plain `http` to a host that is not this
   computer, and a base URL that holds a credential is refused without being repeated: a user or a
   password, a recognized key format at the start of a word, a JWT or a bearer token, a query
   parameter that names one (`key`, `api_key`, `token`, `code`, `subscription-key`, `sig`, …), or a
   query value that looks like a token. A long mix of letters and digits in the host or the path is
   not refused: Cloudflare's AI Gateway, Workers AI, Vertex AI and Azure put account, gateway and
   deployment ids there. A `--key-env` value that looks like a key (a key's shape, more than 64
   characters, or lowercase letters mixed with digits over 24) is refused, never repeated and never
   written: a key typed there, or expanded by the shell from `$OPENAI_API_KEY`, would otherwise be
   saved as a variable's name and printed with the profile. A key is trimmed when read; one with a control character inside is refused
   (`key_unusable`). A file holding a profile that no longer checks is refused whole for a member and
   for the list, but `endpoints add --replace` and `endpoints remove` can still mend it.
4. **What the model reads is built from the room's messages and signals.** The member's own messages
   are the assistant's turns; the others are the user's, each with its sender's name and whether it
   is addressed to the member or comes from the user. Every text passes through
   `bus::secrets::mask` and loses its control characters. It fits the declared window minus the
   output limit, a margin (a twentieth of the window, at least 256 tokens) and the system text,
   counted on an estimate measured as an upper bound (`context::estimate`). It cuts text as the
   tokenizers do: every ASCII digit is a token (Qwen, Mistral and Gemma give each its own), every
   run of letters and every run of punctuation at least one, an ASCII letter 0.45 of one, a mark
   0.75 (0.5 right before a word, which it joins), a run of whitespace one unless it is a single
   space before a word, every ASCII character of a word of twelve or more letters and digits mixed
   (an id, a hash, base64) one, and a character outside ASCII what its script takes in the
   tokenizer that knows it least (0.75 for Cyrillic, 1 for accented Latin, 1.25 for Greek, Hebrew,
   Arabic and CJK, 1.6 for the scripts of India, 3 for Ethiopic, 2 for other symbols, 4 beyond the
   first 65,536, emoji). Measured on 2026-12-08 against o200k, cl100k, Qwen 2.5 and 3, DeepSeek V3,
   Llama 3, Mistral Nemo, Gemma 3, GLM 4.5 and gpt-oss, on prose in twenty-four languages, code,
   YAML, diffs, logs, CSV and JSON numbers, hex, IP addresses, UUIDs, hashes, base64, tables, paths,
   URLs and emoji, cut in pieces of 600 characters: no piece passes it by more than 3 in a hundred,
   which the margin covers; only random letters with no digit, random printable characters and
   hundreds of emoji in a row pass it by more (up to 1.6 times). The older 32k vocabularies
   (Mistral 7B v0.3, Anthropic's published Claude 2 one) pass it by up to 1.7 times on Thai and 1.3
   on Tamil, Vietnamese, Urdu and Korean, and Anthropic's current tokenizer is not public: for those
   the second try of decision 6 is the bound. The estimate before it (a third of the ASCII
   characters) undercounted numbers, hex and emoji by up to three times. The newest message
   addressed to the member (the question) is always in it, its start cut if it alone
   is too long; what came after it follows, newest first, each cut to what is left or left out; then
   what came before it, newest first, until one does not fit. The member's own answer is placed
   right after what it answered, even when the room put it after a question that came during the
   call; its notices (a failure, an answer withheld) are not part of the conversation. The
   conversation starts and ends with the user's turn, and no call is made when nothing is left to
   send. A window that leaves fewer than 256 tokens for the conversation, with the longest name the
   member may take and the longer role text, is refused before the member joins.
5. **Spending is bounded.** At most `--max-replies` answers (10 by default), each with at most
   `--max-tokens` output tokens (the profile's limit by default, at most half the window). The member
   calls the provider only for a batch that holds a message or a signal addressed to it by another
   member. A call the provider answered without text was paid for, and counts as one of the
   answers. It leaves after `--listen` seconds with nothing addressed to it (3600 by default).
6. **Failures are bounded too.** A 408, 409, 429, 5xx, a timeout or a broken connection is tried
   again up to three times in all, after the `Retry-After` the provider gave (at most 30 s) or 2 s and
   4 s. When a batch cannot be answered, the senders get a short notice with the reason (the status,
   never the provider's body) and the batch stays acknowledged. A refusal (any other 4xx, a redirect,
   which is never followed, or a call the library refuses) or three failed batches in a row end the
   member: it leaves and exits 4 (`provider_failure`), except a 400, 413 or 422 for a conversation
   of at least 512 estimated tokens, which may mean the context is longer than the model takes (a
   window declared larger than the server's, or text the estimate undercounts): the batch is asked
   again with half of what was sent, at most twice, and the member keeps that limit for the batches
   after it; the `replied` line carries `context_limit` and a warning. The body that would say why
   is never read. An answer with no text that stopped at the
   output limit (a reasoning model that spent it all before writing) is told apart
   (`output_limit`): the senders read that `--max-tokens` must be raised. A missing key stops it
   before it joins (exit 2, EX-004).
7. **What it did is reported, not priced.** One JSON line on standard output per answer: the event it
   sent, the events it answered, the range of events the context covered, the estimate of its tokens,
   and the usage the provider reported (prompt, completion, cached and reasoning tokens). An answer
   paid for but not posted is reported too: `withheld` when the room refused it as a credential,
   `unsent` when the room refused it otherwise; a failed call the provider answered carries its
   usage. An answer the provider stopped at the output limit reaches the room with a mark that says
   it may be incomplete. A final line gives the reason it stopped, `error` when the room itself
   failed. A warning says the server may have cut the context (Ollama does that silently) when the
   provider counts fewer than half the prompt tokens it counted before for as much estimated text,
   which is what its tokenizer gives the room's text; on the first answer, when it counts fewer
   than an eighth of the estimate, which can be six times what a tokenizer counts (the scripts of
   India with Gemma). A fixed fraction of the estimate would warn about every Hindi room.
8. **TLS is reqwest's `native-tls`**: SChannel on Windows, OpenSSL on Linux. The proxy variables
   (`HTTPS_PROXY`, `NO_PROXY`) are honoured for a remote host. An endpoint on this computer is
   reached directly, never through a proxy: reqwest does not exempt the loopback address, and a key
   sent over plain `http` to it would otherwise reach the proxy in clear. The Windows system proxy is
   not read.
9. **The cargo feature `remote` holds it, and is on by default.** It implies `chat`. Every release and
   CI build uses the default features, so a non-default feature would never reach the shipped
   program; `default-features = false` still builds the session library alone (ADR-0004).
10. **Moving a session stays between harnesses.** `hop`, `summary`, native compaction, `export` and
    `import` make no remote call; a session moved into a harness is resumed with the harness's own
    provider, as before.

## Rejected Alternatives

- **A client of mukade's own (reqwest and JSON)**: smallest dependency set, but every provider's
  difference (paths, auth headers, reasoning fields, usage fields, error shapes) would be mukade's to
  find and keep, which is the gateway the owner wants to avoid.
- **`async-openai`**: the most used crate, but typed on OpenAI's own API: its stream chunks require
  OpenAI's fields and it has no `reasoning_content`; for other servers its README points to raw JSON,
  which leaves only the HTTP plumbing. Eleven breaking releases in 2026.
- **`rig-core`**: an agent framework of about 145k lines with twenty breaking minors in 2026; mukade
  needs one call.
- **A bundled model or price catalog (models.dev, LiteLLM)**: mukade's own rule is never to read
  another product's catalog or guess a window (`src/cli.rs:1729`), and the catalogs disagree on the
  same model's price by 2x on 2026-12-08 (DeepSeek's peak and off-peak tariffs).
- **Streaming**: the room receives whole messages, so tokens as they arrive serve nobody, and
  streaming is where the providers differ most.
- **Tools for the remote member**: a model that edits files or runs commands is a harness. For that,
  a session is moved into OpenCode or Pi, which the owner can point at any endpoint.
- **Running the remote member inside the chat service**: the service binds only to the loopback
  address and holds no provider key; a member of its own keeps the network and the key in one
  process the user started.
- **A `remote` column in the member table**: the harness label already shows it in `members`, the
  join event and the export, and a column is as self-declared as the label, at the cost of a schema
  version an older mukade refuses.
- **rustls with aws-lc-rs** (genai's default TLS): needs NASM on the Windows runner. **rustls with
  ring**: every reqwest client in the process, the loopback chat client included, panics unless a
  crypto provider was installed first.

## Enforceable Invariants

- **INV-001**: no key value is written to a file, sent to a room, printed or reported: a profile holds
  the name of an environment variable, a base URL that holds a credential is refused, an error never
  repeats a value from the command line, and the value is read only in the member's process.
- **INV-002**: every text sent to a provider has passed through `bus::secrets::mask`.
- **INV-003**: a remote member joins with harness `remote`, never with `host` and never with a
  `session_id`.
- **INV-004**: the provider is called only for a batch that holds a message or a signal addressed to
  the member by another member.
- **INV-005**: a member sends at most `--max-replies` answers, and every request carries an output
  limit no larger than half the profile's window.
- **INV-006**: only `src/chat/remote/provider.rs` names the `genai` crate.
- **INV-007**: nothing outside `src/chat/remote`, `src/cli/chat.rs`, `src/ask.rs`, `src/models.rs` and `src/cli/ask.rs` uses `chat::remote`: hop,
  summary, native compaction, export and import call no provider.
- **INV-008**: a provider's response body is never printed, reported or sent to the room. Only the
  answer's text goes to the room, and the report holds only the token counts and the model name the
  provider gives, cut to the characters of a model id (at most 128).

## Examples

- **EX-001** (nominal): `mukade chat endpoints add gpt --protocol openai-chat --base-url
  https://api.openai.com/v1 --model gpt-5-mini --key-env OPENAI_API_KEY --context-window 400000`
  -> `endpoints.json` holds `gpt` with the base URL `https://api.openai.com/v1/` and `key_env`
  `OPENAI_API_KEY`; no key is read.
- **EX-002** (nominal): `mukade chat remote gpt --room design`, then `codex-1` writes `@gpt is this
  plan sound?` -> `gpt` answers `codex-1` with one message; standard output has a `joined` line and a
  `replied` line with the provider's usage.
- **EX-003** (boundary): a message to the whole room that does not mention `gpt` -> no provider call;
  it is read, and acknowledged, with the next message addressed to `gpt`.
- **EX-004** (error): `OPENAI_API_KEY` is not set -> exit 2, `key_missing: environment variable
  OPENAI_API_KEY is not set; …`; the member never joins.
- **EX-005** (error): the provider answers 401 -> the senders read `gpt could not answer: the provider
  answered HTTP 401`, the member leaves, exit 4 (`provider_failure`).
- **EX-006** (boundary): the eleventh message addressed to a member started with the default limit ->
  no call; after the tenth answer the member left and printed `{"status":"done","reason":"max_replies",…}`.
- **EX-007** (error): `--base-url http://10.0.0.5:8000/v1 --key-env VLLM_KEY` -> exit 2: a key would
  travel unencrypted to another computer.
- **EX-008** (error): `--base-url "https://gateway.example/v1?api_key=…"` -> exit 2: the base URL
  holds what looks like a credential; the message does not repeat it.
- **EX-009** (boundary): `codex-1` writes `@gpt first`, and `@gpt second` while the provider is still
  answering -> the second call reads `first`, `gpt`'s answer, `second`, in that order.
- **EX-010** (boundary): the host makes `gpt` an observer, then `codex-1` writes `@gpt …` -> no call;
  `{"status":"done","reason":"role_changed",…}`, exit 0.
- **EX-011** (boundary): a profile declares 32,000 tokens for a server that takes 8,192, and a log of
  6,000 tokens addressed to `gpt` -> the provider answers 400; the batch is asked again with half of
  it and answered; the `replied` line has `"attempts":2`, `context_limit` and a warning naming
  `--context-window`; the next batch is sent within the limit at once.
- **EX-012** (error): `--key-env "$GROQ_API_KEY"` (the shell put the key there) -> exit 2: the value
  looks like a key; the message does not repeat it and `endpoints.json` is not written.

## Consequences

- `mukade` gains `genai` and TLS: 48 new entries in `Cargo.lock` (no existing version changes), about
  42 crates compiled on Windows (schannel, no OpenSSL) and 47 on Linux (with OpenSSL). Linux builds
  need `libssl-dev` and `pkg-config`, and the Linux binary links `libssl.so.3`.
- Through cargo's feature unification genai turns on reqwest's `gzip`, `charset` and `http2` and
  tokio's `test-util`, `io-std` and `io-util` for the whole binary. The loopback chat client then
  offers `accept-encoding: gzip`; HTTP/2 is negotiated only over TLS, so the loopback stays HTTP/1.1.
- genai rewrites a model name that ends in `-zero`, `-none`, `-low`, `-medium`, `-high`, `-xhigh`,
  `-max` or `-minimal` into a reasoning setting, and strips a `name::` prefix. Such model names are
  refused when a profile is added, so `o3-mini-high` cannot be used as it is named.
- On `openai-chat` without `--output-field`, genai names the output limit from the model's name, so
  a reasoning model reached through an alias gets `max_tokens` and OpenAI answers 400: the profile
  names the field then.
- A room never gives a member name twice, so each run of a remote member takes the next default
  name (`gpt`, `gpt-2` … `gpt-9`, then `--name`), and the other members must address the new one.
- genai may break its API even in a patch release (its CHANGELOG for 0.7.2, 0.7.5, 0.7.7). It is
  pinned exactly and upgraded on purpose, in `provider.rs` alone.
- A remote member has no native session, so it cannot be observed (`target_unbound`), and its
  context is not stored: the `replied` line names the events it covered, which the room's ledger
  keeps.
- The room's text, masked, goes to the provider of every remote member in it.
- `secret_refused` on an answer (the model wrote something that looks like a credential) sends the
  senders a notice instead, and the answer counts against the limit.
- Several messages addressed to the member in one batch get one answer, to all their senders. An
  answer longer than a room message (65,536 bytes) is cut, with a mark.
- The estimate counts about 1.8 times what o200k counts for English and code, and up to six times
  what Gemma counts for the scripts of India: a member reads less of a long room than its window
  could hold. That is the price of a bound that holds for a tokenizer mukade cannot know.
- The desktop app does not launch remote members yet; it shows one with the generic mark of an
  unknown harness.

## Confirmation

Run on GitHub Actions (`cargo test --locked --no-fail-fast -p mukade`, Ubuntu; `cargo clippy --locked
--workspace --all-targets`, Windows):

- `src/chat/remote/profile.rs`: names, protocols, URLs (slash, query, credentials in the user part,
  the path or a query parameter or value, plain `http`, EX-008; gateway, Vertex and Azure ids
  taken), a key given to `--key-env` refused unrepeated, this computer's addresses, model names
  genai would rewrite, windows and limits, the key trimmed or refused, and the private atomic file
  (INV-001).
- `src/chat/remote/context.rs`: roles, senders, the user's mark, masking (INV-002), the window, the
  cut of an oversized message, the question kept when a long message follows it, an answer kept
  after a later question, the estimate against eighteen texts with the most any of ten tokenizers
  counted for them (prose, code, numbers, hex, IP addresses, a UUID, a hash, base64, emoji,
  Japanese, Chinese, Hindi, Amharic, Korean), an estimate that never shrinks as text is added in
  front, and a cut that fits.
- `tests/chat_remote.rs`, against an in-process service and a local mock provider: an answer to an
  addressed message, with the room as the provider received it, the key only in its header, never
  in the body, the room or any output, and the member marked `remote` (EX-002, INV-001, INV-003); no call for an unaddressed
  message (EX-003, INV-004); a retry after 429; a refusal with its notice and no provider text
  anywhere (EX-005, INV-008); the reply limit (EX-006, INV-005); a question asked during a call
  (EX-009); a notice left out of the next conversation; three failed batches; an answer that looks
  like a key, withheld; a context refused as too long and sent again with half, then the limit
  kept, and a short one refused once (EX-011); a context cut by the server, reported against the
  earlier count and, on a first answer, against the estimate; a member made an observer (EX-010),
  retired, or in a closed room; the wait
  `Retry-After` asked for, and the member's own wait without one; the output limit under the field
  a profile names; a limit spent on reasoning and an answer cut by the limit; an answer sent to the
  room when its sender left; the room closed during a call (`unsent`, then `room_closed`); several
  batches read in a row; an answer cut to one room message; numbered names; the failures of a call
  (no connection, a timeout, broken JSON, HTML, an error object) and what they lead to; Anthropic
  and the Responses API carrying the limit and the key in its header; the program itself for
  EX-001, EX-004, EX-007, EX-008 and EX-012 (`CARGO_BIN_EXE_mukade`, no service); the command
  lines of `chat remote` and `chat endpoints` (`--key`, `--api-key=…` and `--token` are refused, and
  no error repeats a key typed in the wrong place). The room refuses a credential in a message, so
  masking (INV-002) is shown on the context in `context.rs`.
- `src/chat/remote/provider.rs`: what is tried again, what ends the member (a redirect included),
  the ceiling on `Retry-After`, reasoning before the answer left out alike, a limit spent on
  reasoning; `src/chat/remote/member.rs`: names, the window check, an answer cut to one message.
- Run by hand on Linux on 2026-12-08, the debug build against a mock server: `endpoints add` (EX-001
  shape, EX-007), EX-004, an answer and Ctrl-C (`done`, `stopped`, the member left), a 401 (notice,
  exit 4).
- INV-006 and INV-007 are held by review: `grep -rnE "genai::|use genai" src` finds only
  `provider.rs` (other files name the library in comments only), and `grep -rn "remote::" src`
  finds only `src/chat/remote` and `src/cli/chat.rs`.
- Run by hand on Linux on 2026-12-08, after the review: a Ctrl-C sent to the whole process group of
  the terminal, SIGHUP and SIGTERM each made the member leave (`"left":true`) while the service it
  had started kept running; with `HTTP_PROXY` and `ALL_PROXY` naming a recording server, a keyed
  profile on `127.0.0.1` sent its one request to the endpoint and none to the proxy.
- Run by hand on Linux on 2026-12-08, after the second review: two SIGHUPs back to back, a SIGHUP to
  a member started with SIGHUP ignored (then a SIGTERM), a SIGINT to one started with SIGINT
  ignored (then a SIGTERM), and a SIGHUP with standard error a closed pipe: the ignored signals left
  the member running, and every stop made it leave (`"left":true`, exit 0). The estimate's Rust code
  gave the same count as the model it was measured with on 8,445 texts and pieces of them.
- Windows: `cargo clippy --workspace --all-targets` compiled the Windows code (Verify, run
  48133681010, before this change) with no warning in these files; the program was not linked or
  run there.
- Not verified at the time of this record [U]: a real provider (OpenAI, Anthropic, OpenRouter, a local
  server), and so which status and which counts a real server gives an overflow; Anthropic's
  current tokenizer; the Windows program linking schannel and its Ctrl-Break, console-close,
  log-off and shutdown handling; and a run behind a corporate proxy.
