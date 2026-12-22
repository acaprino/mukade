# Let an API model use tools and read images

[Direct API calls](remote-models.md) · [Test server](../verification/mcp_vision.py) · [Recorded measurements](../verification/2026-12-16-mcp-vision.md)

Use `mukade ask remote --mcp` to make a trusted MCP server's tools available for one prompt. Mukade discovers the tools, sends their definitions to the endpoint, executes the calls requested by the model and returns the results until an answer or a limit ends the run. [Remote room members](chat-remote.md) have no tools.

## Start with a read-only tool

With a saved `local` profile and an existing Streamable HTTP MCP server exposing a status tool, allow one round first.

```sh
mukade ask remote --endpoint local --mcp http://127.0.0.1:8765/mcp --max-tool-rounds 1 --timeout 120 --json "Read the status and summarize any failures."
```

Read `tool_rounds` and `tool_calls` in the `mukade.ask/1` response. Check each `name`, `is_error` and `duration_ms`. Check `ok` and `truncated` before relying on `text`. A call may have performed an action even if the answer later failed. Enforce permissions and validate arguments on the server.

Repeat `--mcp` for several servers. The value can be a Streamable HTTP URL, inline JSON or the path to a JSON configuration. Legacy SSE transport is unsupported. A file can contain one server or an `mcpServers` map. Map keys supply names. For a keyed HTTP service, store its token in the named environment variable.

```json
{
  "mcpServers": {
    "monitor": {
      "url": "http://127.0.0.1:8765/mcp",
      "bearer_env": "APP_MCP_TOKEN"
    }
  }
}
```

Pass this as `--mcp servers.json`. HTTP supports `headers_env` and static `headers`. For a local process use `command`, `args` and optionally `cwd` and `env`. Inspect the executable and arguments before starting it. A stdio server runs for this ask.

## Run a complete example

The checkout includes a tool that generates an image of four random digits. Use Python 3.10+, Pillow and DejaVu Sans Bold. Create a [profile](remote-models.md#save-an-endpoint) called `local-vl` for a deployment that supports both images and tool calls through `openai-chat`, `openai-responses` or `anthropic`.

From the repository root in a POSIX shell, run the following command.

```sh
mukade ask remote --endpoint local-vl --vision --max-vision-bytes 8388608 \
  --mcp '{"command":"python3","args":["docs/verification/mcp_vision.py","--stdio","A"]}' \
  --max-tool-rounds 1 --timeout 120 --json \
  'Call screen once. Read the four digits in the image. Answer with those digits only.'
```

Look for a successful `screen` call and a four-digit `text` answer. A working transport alone cannot establish that the model read the digits. Use the [visual checks](../verification/2026-12-16-mcp-vision.md) on your exact route for that.

> [!WARNING]
> `--vision` allows **every server in this invocation** to send images to the chosen endpoint. Use separate invocations for different trust levels. Remove secrets from pixels and file metadata before returning the image. Provider retention rules still apply.

## What the model receives

Without `--vision`, an inline image becomes a placeholder such as `[image: image/png]`. With it, valid PNG or JPEG files go to the endpoint unchanged in the next request alongside ordered tool results. Only text, call history and provider continuation metadata survive to later turns. Request another observation when an earlier visual detail matters. Vision permission expires with the invocation. An endpoint rejection ends the run without a text-only retry.

Return a standard inline MCP block with padded base64 of the original file. Replace the illustrative data below. Use separate text for captions. Mukade never fetches a file or URL from a resource reference.

```json
{
  "content": [
    {"type":"text","text":"Current window"},
    {"type":"image","mimeType":"image/png","data":"BASE64_FILE_BYTES"}
  ],
  "structuredContent":{"width":1280,"height":720},
  "isError":false
}
```

Recognizable PNG or JPEG data embedded in text, schemas or JSON can be withheld or refused. An echo in a continuation can stop the run. These protections cannot detect every transformation or mask visible secrets. Avoid payload logging in the application, server, proxy and endpoint.

## Bounds and failures

| Scope | Limits |
| --- | --- |
| Transport | 16 MiB per SDK stdio line, HTTP JSON body or SSE event, including applicable framing |
| Single image | Static PNG or JPEG, 4 MiB before base64, 4,096 pixels per side, 8,388,608 pixels total. One complete file with no trailing bytes. PNG decoder budget 8 MiB. JPEG maximum 32 scans. |
| One tool result | Four images and 256 KiB for text, captions and structured JSON together |
| Context window | With a saved profile and its own model, Mukade measures the answers of each round against `--context-window` and the tokens the provider reported. An answer that does not fit is replaced by an error that asks the model for less, and its entry in `tool_calls` has `is_error`. If the window is already full, a model that keeps calling tools stops the run (exit 4). The measure is an upper estimate and does not count images. |
| One model round | Eight images and 8 MiB of file bytes across calls |
| Whole run | `--max-vision-bytes` defaults to 134,217,728 and can only be reduced to a positive integer. `--max-tool-rounds` defaults to 20 and allows at most 200. The ask deadline includes validation and provider calls. |

Incompatible flags, `--no-tools` with `--mcp` or invalid budgets can fail before connection (exit 2). A bad file or exceeded image limit stops the run before the next provider request (exit 4). Blank or duplicate call IDs invalidate the batch before actions run. Earlier actions are never rolled back. Check reported usage even after an empty or truncated answer. File byte limits do not measure token charges or process memory.

## Integration from another application

For a structured reply add [a schema](remote-models.md#structured-answers) and validate the JSON in `text` after checking for failure and truncation. Forced function mode conflicts with actual tools. The report leaves pixels and arguments out of `tool_calls`.

Rust callers set `RemoteAskOpts.vision` and optionally `max_vision_bytes` alongside `mcp_servers`. Use `..Default::default()` when appropriate. For a pinned connection with rmcp 3.15, `ChatClient::from_pinned_running` and `ChatClient::running` use the `ClientConfig` service type. Servers can speak the 2025-11-25 protocol.
