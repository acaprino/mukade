# MCP images in remote asks, 2026-12-16

Based on `develop` at `77af35d3`. See [usage, bounds and integration](../usage/mcp-vision.md).
One local model completed a 40-screen run. Another navigated four screens through each of three
HTTP interfaces. Exact recognition of a four-digit string was unreliable. A successful HTTP
response alone would have overstated the results.

## What the libraries and protocols can carry

| Layer | Native capability | Gap and decision |
|---|---|---|
| [MCP tools](https://modelcontextprotocol.io/specification/2025-11-25/server/tools) and [rmcp](https://docs.rs/rmcp/3.15.0/rmcp/model/struct.ImageContent.html) | Ordered `content`, `structuredContent`, `isError`. An image has base64 `data`, `mimeType`, optional annotations and metadata. Both 2.2.0 and 3.15.0 expose those types. | The original formatter kept a MIME placeholder and skipped structured data when a caption existed. Move enabled image blocks out in order and keep numbered references and bounded text in place. Keep metadata private. Pin 3.15.0 for built-in input bounds on stdio, HTTP JSON and SSE. Retain the 2025-11-25 protocol at initialization. |
| [genai 0.7.7](https://docs.rs/genai/0.7.7/genai/chat/enum.ContentPart.html) | `ContentPart::from_binary_base64` supplies native image input through the existing adapters. | [ToolResponse](https://docs.rs/genai/0.7.7/genai/chat/struct.ToolResponse.html) holds one string, also in 0.8.0-alpha.2. Keep the stable pin and use a labeled user content part after complete tool results. Only `provider.rs` uses genai. |
| Mukade | `ToolResult` pairs text with tool name and ID. The MCP loop already accounts for calls, usage, deadlines and limits. | A per-conversation image budget moves validated blocks into one outgoing copy. Preserve the existing text history, error prefix, reasoning and public JSON. Reference number, tool and ID relate each image to its source. |
| Profiles and context | An endpoint names a route and default model. Either can be provided at invocation. A catalog entry cannot establish that a gateway accepts tools and images together. | Require per-run `--vision`. No model-name inference or persistent permission. The room context builder handles text for room members. It does not estimate or trim the remote ask loop. |
| Decoding | The MCP and model SDKs carry encoded files. | Neither validates untrusted rasters for this use. Reuse locked base64 and png crates and add a pure Rust JPEG decoder under `remote`. Check file bytes, dimensions, decoding and budgets before forwarding. |

Images are **tool observations**. Only fixed labels with JSON-escaped identifiers and binary
parts are added outside the tool results. The labels identify each image as untrusted MCP
output. Captions, structured data and error status stay in the result for that call.
MCP annotations and `_meta` stay local. File metadata inside the encoded image travels with it.
After a round with parallel calls, all results precede any visual
parts. Mukade executes those calls in the order received. Turning on Vision does not grant
a room member access to tools.

| Protocol | Official input and tool output | Serialized by Mukade via genai | Evidence |
|---|---|---|---|
| [OpenAI Chat Completions](https://github.com/openai/openai-python/blob/main/src/openai/types/chat/chat_completion_tool_message_param.py) | User `image_url` accepts a data URI. Tool content accepts text. | One `tool` per ID, then one `user` with alternating labels and `image_url.url` data URIs. | HTTP assertions, real local A–D. Hosted OpenAI untested. |
| [OpenAI Responses](https://github.com/openai/openai-python/blob/main/src/openai/types/responses/response_input_param.py) | User `input_image`. The API can also take a list including images in `function_call_output.output`. | String outputs with original call IDs, then user `input_image.image_url` data URIs. The adapter defaults to `store: false`. | HTTP assertions, real local A–C. Hosted OpenAI untested. |
| [Anthropic Messages](https://github.com/anthropics/anthropic-sdk-python/blob/main/src/anthropic/types/tool_result_block_param.py) | Images in user content or nested inside a `tool_result`. | One user message beginning with all `tool_result` blocks, then labels and sibling `image` blocks with `source.type=base64`, `media_type`, `data`. | HTTP assertions, real local A–C. Hosted Anthropic untested. |
| [OpenRouter Chat](https://github.com/OpenRouterTeam/typescript-sdk/blob/main/src/models/chattoolmessage.ts) and other compatible gateways | OpenRouter's [content union](https://github.com/OpenRouterTeam/typescript-sdk/blob/main/src/models/chatcontentitems.ts) includes images. Accepted combinations depend on the routed model. | Use the Chat layout above through `openai-chat`. | Local compatible server and mock Chat requests including `reasoning_details`. No live OpenRouter route verified. |

The HTTP tests exercise PNG, JPEG, parallel calls, strict schemas and continuation metadata
(Chat reasoning details, Responses encrypted reasoning and Anthropic signed thinking).
These are serialization checks. The local model trials used PNG and ordinary tool calling.
They establish neither hosted compatibility nor a model's ability to combine reasoning, schema,
images and parallel calls. No authorized paid keys were available. No paid API was called.

## Reproduce the live runs

Use the [b13385 CPU build of llama.cpp](https://github.com/ggml-org/llama.cpp/releases/tag/b13385)
and the Qwen [2B](https://huggingface.co/Qwen/Qwen3-VL-2B-Instruct-GGUF) or
[4B](https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct-GGUF) Instruct GGUF files.
Run the matching model and projector together. The example uses 2B. For 4B set
`n=4`, `port=18653` and `ctx=8192`. Start in the directory containing the files.

| Model | SHA-256 of weights | SHA-256 of projector |
|---|---|---|
| 2B | `089d75c52f4b7ffc56ba998ffc50aae89fcafc755f9e7208aacca281dca6c2ae` | `f9a68fabba69c3b81e153367b2c7521030b0fa8bb0de400c9599c8e6725f9c82` |
| 4B | `66358cb18bb6b3b1b6675aa412c7a88ef01d228f481184d13668e5201c730a0a` | `30ba2c7dd3127a4561b6cba9d13d0f711c91bdb38742e2f56d73c8cb596bd06d` |

```sh
n=2
port=18652
ctx=16384
llama-server -m "Qwen3VL-${n}B-Instruct-Q4_K_M.gguf" \
  --mmproj "mmproj-Qwen3VL-${n}B-Instruct-Q8_0.gguf" \
  --alias local-vl --port "$port" --host 127.0.0.1 -c "$ctx" -np 1 -t 4 \
  --temp 0 --jinja --log-disable
```

From the repository root in another shell, with DejaVu Sans Bold installed, run the following
in a cloud build environment. The script is an opt-in experiment outside CI.

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked -p mukade --bin mukade
python3 -m venv .venv-vision
. .venv-vision/bin/activate
python3 -m pip install Pillow==13.0.0
python3 docs/verification/test_mcp_vision.py
python3 docs/verification/mcp_vision.py --base-url http://127.0.0.1:18652/v1 \
  --model local-vl --cases A B C D

# With the 4B server running. The dummy key is only for keyless loopback.
for protocol in openai-responses anthropic openai-chat; do
  MUKADE_DUMMY=dummy-local python3 docs/verification/mcp_vision.py \
    --base-url http://127.0.0.1:18653/v1 --model local-vl --protocol "$protocol" \
    --key-env MUKADE_DUMMY --cases A B C
done
```

The [script](mcp_vision.py) runs a temporary Streamable HTTP MCP server and a counting relay
on loopback. It parses each serialized request and checks that the latest user message contains
exactly one copy of the pending PNG in the native field for the selected protocol. A text copy,
wrong role, stale frame, duplicate, truncated reply or unsuccessful process fails the trial.
It prints one line of aggregate JSON per case, omitting
screens, credentials, answers and tool arguments. A failing case gives the script exit 1 even
when Mukade returned 0. For an authorized remote trial use the endpoint's HTTPS API base
including the path prefix, actual model and key **variable name**. The local relay handles
that credential in memory. Use a trusted machine and get authorization for any paid runs first.

Each frame is a fresh 320 × 192 RGB PNG. The expected answer stays in the server's memory.
No filenames, tool descriptions, text blocks, prompts or image metadata carry the solution.
Randomness makes the task repeatable with different answers on each run.

- **A** requires the exact four random digits as the final answer.
- **B** checks the predicted center in 0–1000 coordinates from the top left. The early runs
  scored the button's bounding rectangle. The current script checks the blue pixel itself
  to exclude the rounded corners.
- **C** advances only for the digit on the last screen. Three correct actions and the final
  answer complete four screens. A wrong action cannot unlock the next frame.
- **D** continues for 40 screens even after an incorrect choice, counting each mistake.
  Consecutive digits differ. The first call uses a fixed start action, then the model must
  choose 39 actions and read the last digit. The server signals only NEXT or LAST.
- **E** reruns the text regression suite separately, without model inference.

## Results from the local llama.cpp server

Linux x86_64 container with four CPU cores of quota and 16 GiB RAM. Python 3.12.14,
Pillow 13.0.0, Rust 1.100.1, dev build with debug info off. Both models used the alias
`local-vl`. Runs used different random challenges. The first 2B series and the first 4B Chat
series overlapped other CPU-intensive work, including each other. Times include that contention.
The second 4B series used one protocol at a time. This is a functional check with small samples,
so timings and accuracy should not be generalized to another machine, model or application.

Each row lists correct observations over screens returned. Requests include the initial
tool selection and final answer. Input counts are **uncached + cache reads** from
`mukade.ask/1`. No cache writes were reported above zero. The server reported no dollar
cost. Body sizes are the sum and maximum of serialized requests to the model, in bytes,
excluding headers and MCP traffic. Memory is the CLI process's high-water RSS in KiB
(`VmHWM` sampled at about 10 ms until exit, potentially missing a final peak). It excludes
the Python server and inference process. Seconds are elapsed wall time from spawning the CLI.

| Qwen3-VL Instruct | Protocol | Case | Correct | Requests | Input + cache | Output | Body total / peak | KiB | s |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| 2B | Chat | A | 0/1 | 2 | 276 + 166 | 20 | 7,424 / 7,059 | 37,712 | 5.45 |
| 2B | Chat | B | 0/1 | 2 | 165 + 316 | 34 | 2,326 / 1,908 | 37,772 | 5.78 |
| 2B | Chat | C | 3/4 | 5 | 780 + 1,226 | 213 | 23,638 / 6,868 | 38,156 | 22.48 |
| 2B | Chat | D | 40/40 | 41 | 6,974 + 56,018 | 1,681 | 438,844 / 18,733 | 37,464 | 451.00 |
| 4B | Chat, first | A | 1/1 | 2 | 281 + 166 | 20 | 8,736 / 8,371 | 37,948 | 218.12 |
| 4B | Chat, first | B | 1/1 | 2 | 161 + 316 | 26 | 2,314 / 1,896 | 37,772 | 29.06 |
| 4B | Chat, first | C | 4/4 | 5 | 697 + 1,088 | 78 | 19,896 / 6,009 | 38,384 | 33.40 |
| 4B | Responses | A | 0/1 | 2 | 133 + 317 | 20 | 9,005 / 8,650 | 38,092 | 6.01 |
| 4B | Responses | B | 0/1 | 2 | 130 + 351 | 26 | 2,283 / 1,875 | 38,184 | 7.13 |
| 4B | Responses | C | 4/4 | 5 | 579 + 1,205 | 78 | 15,470 / 4,624 | 38,340 | 23.68 |
| 4B | Messages | A | 0/1 | 2 | 128 + 317 | 20 | 9,788 / 9,467 | 38,272 | 5.55 |
| 4B | Messages | B | 1/1 | 2 | 127 + 351 | 26 | 2,214 / 1,840 | 37,960 | 6.72 |
| 4B | Messages | C | 4/4 | 5 | 616 + 1,163 | 78 | 20,542 / 5,947 | 38,020 | 23.84 |
| 4B | Chat, repeat | A | 0/1 | 2 | 129 + 317 | 20 | 10,748 / 10,383 | 38,128 | 5.53 |
| 4B | Chat, repeat | B | 1/1 | 2 | 132 + 351 | 26 | 2,326 / 1,908 | 37,852 | 5.79 |
| 4B | Chat, repeat | C | 4/4 | 5 | 578 + 1,205 | 78 | 21,580 / 6,545 | 38,560 | 21.80 |

These initial runs checked the presence of the PNG bytes and counted image markers. They
found no missing or replayed frames. The stricter checks below also verify the typed field.
A and B failures were incorrect answers with exit 0. In C the 2B model made three correct
transitions but failed to finish within four rounds (exit 4). An additional 2B diagnostic
repeat missed A and passed B. In D the 40 files totaled 97,355 bytes. The 41 requests used
62,992 input tokens including cache reads. There were zero wrong actions, missing frames or
observed failures to follow the sequence. D tests continuity of action selection. It does
not test arbitrary recall of old pixels.

## Repeat run and history size

The 2B model ran the four cases again on its own, after the build and tests finished. This
time the button check used actual pixel color. The additional A probes exercised the other
two API formats on that model. Columns have the same units as above.

| Qwen3-VL Instruct | Protocol | Case | Correct | Requests | Input + cache | Output | Body total / peak | KiB | s |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| 2B | Chat | A | 1/1 | 2 | 130 + 317 | 20 | 9,524 / 9,159 | 39,644 | 2.88 |
| 2B | Chat | B | 1/1 | 2 | 131 + 351 | 26 | 2,314 / 1,896 | 39,592 | 3.15 |
| 2B | Chat | C | 4/4 | 5 | 600 + 1,282 | 102 | 25,316 / 6,638 | 39,768 | 12.70 |
| 2B | Chat | D | 40/40 | 41 | 6,930 + 57,697 | 1,761 | 482,088 / 19,786 | 39,136 | 211.94 |
| 2B | Responses | A | 1/1 | 2 | 130 + 317 | 20 | 7,849 / 7,494 | 39,340 | 3.71 |
| 2B | Messages | A | 0/1 | 2 | 129 + 317 | 20 | 6,584 / 6,263 | 39,404 | 2.87 |

The second D run delivered all 40 PNGs again, with no old images, no incorrect choices
and no missing responses. The files totaled 112,543 bytes. Total input including cache reads
was 64,627 tokens. The on-wire base64 payloads alone used **150,124 bytes**. Projected on
those same files, retaining four frames would have sent **580,128 bytes** of base64 and
retaining all frames **3,080,464 bytes**. These projections exclude labels, framing and text.
They do not predict provider tokens or cache discounts. The Messages A probe delivered the
correct file, but the final answer missed the four-digit code.

## Larger files and rejection paths

Run `python3 -B docs/verification/mcp_vision_load.py` from the checkout using the same build
and Pillow environment. This separate [loopback test](mcp_vision_load.py) uses a scripted
Chat endpoint so the measurements cover the CLI and transport without inference. A white
4K raster exercises high compression. Seeded grayscale noise exercises the byte budgets.
The mock now checks both the user image URLs and the original base64 occurrence count.
Every initial call used 265 bytes.

| Input | File bytes each | Copies | Follow-up bytes | CLI peak KiB | s | Result |
|---|---:|---:|---:|---:|---:|---|
| 3840 × 2160 PNG | 29,369 | 1 | 39,815 | 39,716 | 0.45 | accepted |
| 3840 × 2160 JPEG | 130,227 | 1 | 174,292 | 64,452 | 0.94 | accepted |
| 1920 × 1080 PNG | 2,077,615 | 1 | 2,770,811 | 49,540 | 0.45 | accepted |
| 1920 × 1080 PNG | 2,077,615 | 4 | 11,081,825 | 65,680 | 0.85 | accepted |
| 4096 × 2160 PNG | 30,999 | 1 | none | 37,404 | 0.05 | pixel limit |
| 2400 × 1800 PNG | 4,327,889 | 1 | none | 44,636 | 0.08 | file limit |
| 2000 × 1100 PNG | 2,204,220 | 4 | none | 60,984 | 0.71 | round budget |
| 1920 × 1080 PNG | 2,077,615 | 7 | none | 38,396 | 0.10 | HTTP body limit before image counting |

A compressed 4K JPEG needed more memory than the 4K PNG. JPEG validation decodes the raster,
while PNG validation consumes rows. The 8 MiB file budget per round allows four of the measured
Full HD noise files. The 128 MiB run budget allows 40 such single-frame observations, with
room for variation. A client with tighter limits should lower the budget. Other inputs
and builds may use more memory than the samples here.

## History and budget decision

With exactly one screenshot per round and no server-side state, replaying history changes the
number of images submitted to the model as follows. The script computes base64 bytes for the
same files under different retention rules using `4 × ceil(file_bytes / 3)` per occurrence.
These are projections for the alternatives. Only the chosen policy was sent to inference.

| Policy | Images transmitted in 40 rounds | Consequence |
|---|---:|---|
| All frames | 820 | Retain visual history, with growing requests and repeated visual input. |
| Last frame only | 40 | Fits a single screen. Discards other images in the same result or parallel calls. |
| Last four frames | 154 | More recent context, still repeats most frames four times. May split one round. |
| Current round, then text only | 40 | Chosen. All results share one consistent observation step. Past actions, captions, JSON, IDs and continuation metadata persist. |

For a measured four-screen Chat run on 4B, the latest round used 15,436 base64 bytes. All four
would have used 36,752 over those requests. The size of text history continues to grow. The
older action text may itself need summarizing by the client in a new run. The file limits are
independent of text tokens, provider context windows and image pricing.

The design avoids any replay cache. Sharing identical buffers locally could save RAM but would
still serialize the same image whenever referenced. A provider might charge for each copy.
Skipping identical images on the wire would remove a potentially meaningful observation that
a screen stayed the same. Compression reduces transfer bytes. Cropping or resizing may reduce
visual tokens depending on the provider and can discard text or change coordinates. The
producer knows the necessary detail and the coordinate transform, so it chooses the encoding
and dimensions. Mukade validates the original file and leaves it unchanged.

## E and adapter checks

```sh
cargo test --locked -p mukade --no-fail-fast
cargo test --locked -p mukade --test chat_mcp live_network_sdk_clients -- --ignored --exact
cargo test --locked -p mukade-chat
cargo test --locked -p mukade --no-default-features --features plugins --test forward
cargo check --locked --no-default-features -p mukade --lib
cargo clippy --locked -p mukade --all-targets
```

The main test run passed **1,561** tests with zero failures and seven normally ignored.
The 21 remote ask tests include existing text flows and three new Vision integration tests.
The ignored two-client loopback test also passed separately. The other six ignored cases
involve local stores, a large release-only exercise or an example. The companion CLI passed
three tests. One more test verified forwarding the new flags and stdin from the build without
the HTTP stack. The library check and Clippy completed with existing warnings outside the changed
files. Rustfmt passed on the edited Rust files. These are Linux results. Windows packaging was
outside this run.

The container's PID 1 did not reap orphaned subprocesses. In an initial run the process-tree
test saw a killed child still listed as a zombie. The successful run used a Linux child
subreaper around Cargo (`prctl(PR_SET_CHILD_SUBREAPER, 1)` and `wait` for adopted children).
No test assertion or timeout was relaxed. A normal reaping init suffices.

The saved-profile stdio example completed in 3.887 s with one successful tool call, four
digits returned and 129 uncached input, 317 cache-read and 20 output tokens. This checks
transport and profile handling. The HTTP trial provides the independent correctness check.

## Verification after the code review

The final Linux run of `cargo test --locked --no-fail-fast -p mukade -p mukade-chat`
passed **1,571** tests with zero failures and seven normally ignored. This includes
24 remote ask tests and the subscriber test. The two-client TCP test and the forwarding
test without the HTTP stack passed separately. The no-default-features library check
and Clippy completed with existing warnings outside the changed files. Rustfmt passed
on the changed Rust files. The [seven benchmark tests](test_mcp_vision.py) passed.

The original review reproduced eleven failures in fourteen independent checks against
`9d79c3b`. All fourteen passed after the fixes. In particular, a real TRACE subscriber
received neither raw MCP images with Vision on or off nor a provider's echoed response
body. The host still received its own TRACE event. The separate
[subscriber test](../../tests/ask_remote_trace.rs) runs in its own process. Both HTTP and
stdio were also exercised with a subscriber outside the CLI. A stress run opened 60 pools,
including 10 abandoned connections, and found zero MCP worker threads left after cleanup.

The repeated-prefix caption used 6,000 copies of `task-` followed by an image. With Vision
off it previously took 3,588 ms on a one-second deadline. It completed in 79 ms after the
fix. A separate 12,000,000-byte caption hit the one-second timeout and exited in 1,045 ms.
An interrupted synchronous ask no longer waits for abandoned blocking work. These are
single-run timings on the same host under varying load.

The three adapters rejected blank and duplicate IDs before executing any tools. Results
with the same caption beginning with “Error rate” carried distinct success and failure
text on the wire. Image data in reasoning stopped the run before the next tool call,
while ordinary reasoning survived a three-request sequence with image counts of 0, 1, 0.
Empty answers and truncated calls retained both turns' usage. All seven PNG modes and
six baseline/progressive JPEG variants passed. Both formats rejected joined files and
trailing data. All eight load cases above passed again.

### Transport control

Run `python3 docs/verification/mcp_vision_control.py` in the same environment as the
live benchmark. This optional loopback exercise replaces inference with an HTTP fixture
that decodes the native image field and matches the RGB pixels against the nine possible
digit templates. It determines each digit from the decoded pixels. Each protocol completed
40 rounds in 41 requests, with no missing, duplicated or replayed PNGs. The control has
no token accounting and measures only the transport and tool loop.

| Protocol | Correct | Body total / peak, bytes | CLI peak KiB | s |
|---|---:|---:|---:|---:|
| Chat | 40/40 | 360,339 / 14,267 | 39,968 | 3.32 |
| Responses | 40/40 | 304,573 / 12,841 | 39,924 | 4.47 |
| Messages | 40/40 | 351,419 / 14,297 | 39,408 | 2.77 |

### Live runs with the stricter grader

The same local llama.cpp setup ran one model at a time. Rust builds and tests shared
the CPU during parts of these trials. Each generated PNG appeared once in the correct
user image field, and no earlier frame reappeared. The sample sizes are small. The
denominator below is the number of screens requested by each trial, including all 40
for D even when a model finished early. Input counts again separate uncached tokens
from cache reads. No paid endpoints were used.

| Qwen3-VL Instruct | Protocol | Case | Correct | Delivered | Requests | Input + cache | Output | Body total / peak | KiB | s |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 2B | Chat | A | 0/1 | 1 | 2 | 283 + 166 | 20 | 6,012 / 5,647 | 38,524 | 3.68 |
| 2B | Chat | B | 0/1 | 1 | 2 | 164 + 316 | 34 | 2,326 / 1,908 | 38,708 | 3.18 |
| 2B | Chat | C | 3/4 | 4 | 5 | 799 + 1,250 | 209 | 26,010 / 7,270 | 39,496 | 19.23 |
| 2B | Responses | C | 3/4 | 4 | 5 | 727 + 1,405 | 262 | 20,814 / 5,902 | 39,216 | 20.47 |
| 2B | Messages | C | 3/4 | 4 | 5 | 758 + 1,360 | 254 | 20,488 / 6,086 | 38,948 | 29.84 |
| 2B | Chat | D | 16/40 | 17 | 18 | 2,532 + 9,134 | 349 | 113,762 / 9,450 | 39,232 | 69.03 |
| 4B | Chat | A | 0/1 | 1 | 2 | 280 + 166 | 20 | 6,976 / 6,611 | 38,812 | 14.28 |
| 4B | Chat | B | 1/1 | 1 | 2 | 163 + 316 | 26 | 2,318 / 1,900 | 39,184 | 7.49 |
| 4B | Chat | C | 4/4 | 4 | 5 | 689 + 1,088 | 78 | 22,180 / 7,229 | 39,288 | 69.63 |
| 4B | Responses | C | 3/4 | 4 | 5 | 586 + 1,205 | 85 | 21,310 / 6,228 | 39,856 | 71.12 |
| 4B | Messages | C | 4/4 | 4 | 5 | 615 + 1,163 | 78 | 22,938 / 7,158 | 39,200 | 38.27 |
| 4B | Chat | D | 6/40 | 8 | 9 | 1,178 + 2,823 | 154 | 43,616 / 7,329 | 39,748 | 62.86 |
| 2B | Chat, repeat | D | 39/40 | 40 | 41 | 7,055 + 55,584 | 1,689 | 478,644 / 19,281 | 41,196 | 355.35 |

Both models missed A. The 4B model located the button and completed C on Chat and
Messages. It missed the last answer on Responses. The first attempts at D ended early
after 17 screens on 2B and eight on 4B. On a fresh 2B server, running D alone with the
same prompt and grader completed all 40 rounds with one incorrect response. The strict
grader marked all three D attempts as failures. A client should validate the task's
completion independently of the CLI exit code.

The completed repeat sent 128,430 bytes of PNG data as 171,300 bytes of base64. On
the same sequence, keeping the last four screens would cost 659,252 base64 bytes and
keeping all screens would cost 3,582,216. The server counted 62,639 total input tokens
including cache reads. Those projected byte counts imply no specific token savings.
