# Integrate Mukade into a client or script

[Command reference](commands.md) · [Rust library](#using-mukade-as-a-library) · [Architecture](../architecture.md)

Use the ordinary CLI for a single operation. Use `mukade serve` to keep a listing and transcript cache across requests, as the desktop app does. A Rust host can call the same session pipeline directly. All three interfaces can write native history. Keep IDs and receipts until you have verified the destination.

## Mukade serve

Start the process with pipes for stdin and stdout. It accepts no arguments. Set the [store and data variables](configuration.md) before startup. For a read-only trial from a POSIX shell in the repository root, point Claude Code at the sample store.

```sh
printf '%s\n' '{"id":1,"op":"sessions","args":{"installation":"claude_code"}}' |
  CLAUDE_CONFIG_DIR="$PWD/fixtures/claude_code/subagents" mukade serve
```

Read one JSON object per line. The first is a greeting like `{"schema":"mukade.serve/1","version":"0.1.11"}`. Check the schema. Accept additional fields within the same schema version. The next line is the reply to request 1. Its result includes the sample conversation and related sessions.

### The protocol

Send a unique unsigned integer `id`, operation `op` and an `args` object. Omit `args` for operations that take no arguments. Each reply includes the request ID, `ok` and either `result` or `error`. Error objects contain `kind`, `message` and sometimes `exit_code`.

- **Wait for dependencies.** Up to 32 operations can run together. Replies arrive in completion order. If a transcript depends on a listing, wait for that listing first.
- **Stay below 16 MiB per request line.** Empty lines are skipped. Invalid or oversized lines can return a null ID. Unknown operations and extra arguments are refused.
- **Refresh deliberately.** `sessions` can use an earlier listing. Call `installations` again after a write. The process also caches its last session. Use `fresh` for a new transcript read.
- **Close stdin to finish.** Accepted operations drain. Closing stdout cannot cancel a write already in progress. Inspect each reply independently of the server's own exit status.

| Error kind | Response |
| --- | --- |
| `refused` | Correct the invalid or unsupported request |
| `not_found` | Refresh the installation and check its session ID or configured destination |
| `failed` | Inspect the failure message before retrying |
| `outcome_unknown` | Inspect the destination for a completed or partial write |
| `unreachable` | Check the chat service and data directory |

### An exchange

The following Python client reads the last turn of the sample session. Run from the repository root. It waits for the listing and uses the same process for the transcript.

```python
import json
import os
from pathlib import Path
import subprocess

env = dict(os.environ, CLAUDE_CONFIG_DIR=str(Path("fixtures/claude_code/subagents").resolve()))
with subprocess.Popen(
    ["mukade", "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
    encoding="utf-8", env=env
) as proc:
    def call(number, op, **args):
        line = json.dumps({"id": number, "op": op, "args": args})
        print(line, file=proc.stdin, flush=True)
        reply = json.loads(proc.stdout.readline())
        if reply["id"] != number or not reply["ok"]:
            raise RuntimeError(reply.get("error", "unexpected reply ID"))
        return reply["result"]

    hello = json.loads(proc.stdout.readline())
    if hello["schema"] != "mukade.serve/1":
        raise RuntimeError("Unknown schema")
    store = "claude_code"
    rows = call(1, "sessions", installation=store)
    wanted = "5ab1c0de-0000-4000-8000-000000000001"
    row = next(item for item in rows if item["id"] == wanted)
    turn = call(2, "transcript", installation=store, id=row["id"], turns=1)
    print(turn)
    proc.stdin.close()
```

## Operations

Use the installation keys returned by `installations`. Standard keys are [harness IDs](harnesses/README.md). List the source before acting on a session. The [dispatcher](../../src/serve/mod.rs) and [desktop types](../../apps/desktop/src/types.ts) define the request and response shapes.

| Read operation | Arguments and result |
| --- | --- |
| `harness_inventory` | No arguments. Executables, versions, stores, variables and an `ask_session` flag for compatible installations. |
| `system_roots` | No arguments. Directories scanned for a system inventory. |
| `scan_folder` | `dir`. Finds installations below that directory. |
| `installations` | Optional `scan` array of folders. Refreshes installations, counts, scan results and listing errors. Each installation can include up to 20 `recent_folders` with `cwd` and `at` (Unix milliseconds, zero when unknown). |
| `sessions` | `installation`. Returns rows including subagents and forks. |
| `transcript` | `installation`, `id`, `turns` and optional `fresh`. Zero turns selects all. |
| `session_stamp` | `installation`, `id`. File size and modification time as `size:modified-ms`, or null. |
| `raw` | `installation`, `id`, `offset`, `limit`. Native entries in pages of 1–200. |

| Session operation | Arguments and effect |
| --- | --- |
| `ask_session` | Only `harness` and `prompt` (nonempty, up to 96 KiB). Review and authorize the full prompt before calling. Runs Claude Code, OpenCode or Pi with tools disabled in an ephemeral session. The provider may receive the text and charge for the request. Returns `text`, `model`, `duration_ms` and a cleanup command in `leftover` if needed. |
| `hop_options` | `source`, `id`. Lists destinations, compactions, intents, branches, children and forks. |
| `hop` | Nested `args` as shown below. Creates a new session and returns a receipt. |
| `export` | `installation`, `id` and optional `to`. Exports a fresh read and returns path and message count. Defaults to `exports` in the data folder. |
| `import` | `document` path and `into` installation, with optional `prompt`, `cwd`, `model`, `model_provider` and `dest_version`. Writes a full export and returns a receipt. |
| `resume` | `installation`, `id`. Launches a terminal or reports a refusal and alternative command. Can find a newly written session. |
| `work` | `installation`, `id`. Inspects the [Git workspace](work-and-handoff.md). |
| `handoff_options` | `installation`, `id`. Returns possible destinations, draft note and any refusal. |
| `handoff` | `installation`, `id`, `dest`, `note`. Saves the edited note and launches the agent. |

The `hop` operation wraps its parameters in a second `args` object. This example performs a real write once you replace the IDs and configure both stores.

```json
{"id":3,"op":"hop","args":{"args":{"source":"claude_code","id":"SESSION_ID","dest":"pi","compaction":"none"}}}
```

Optional fields are `children`, `all_branches`, `reasoning`, `dest_shell`, `without_tools`, `interrupted`, `intent`, `summary_model`, `keep_turns`, `context_window`, `max_output_tokens`, `model`, `model_provider`, `dest_version`, `cwd` and `prompt`. Native compaction needs a context window. Use an absolute folder. A prompt starts the destination. Check `warning`, `earlier` and `registry_error` even after success. [Interpret the receipt](moving-sessions.md#reading-the-receipt-and-the-manifest).

### Plugins and chat

Send [plugin actions](plugins.md#action-reference) to **`mukade-plugin-cli --serve`**, which speaks the same protocol and answers only `plugins`, for example `{"id":4,"op":"plugins","args":{"action":"snapshot","payload":{}}}`. Use the current registry revision for edits. `mukade serve` no longer answers `plugins`.

The Windows release handles chat operations through **`mukade-chat --serve`**. The default source build of `mukade serve` handles them directly. This line protocol is separate from the [MCP chat service](chat.md).

| Operation | Arguments |
| --- | --- |
| `chat_status`, `chat_stop` | None |
| `chat_start` | Optional `port`. The host protocol accepts 0 for automatic choice. Omit the CLI's `--port` for the same effect. |
| `chat_rooms` | Optional `cursor` |
| `chat_members` | `room_id`. A managed launch can have `launch_state` (`waiting`, `starting`, `active`, `listening`, `idle`, `exited`, `interrupted` or `failed`). Membership ends at `left_at`. An active observer's optional `last_observation` contains only `target_member_id` and `at` for the latest acknowledged batch. |
| `chat_ledger` | `room_id` and optional `cursor`, `since`, `text` |
| `chat_write` | `operation` and optional nested `args`. Host operations are open, close, reopen, delete, join, rejoin, leave, send, `set_role` and `retire`. The last two require `room_id`, the host's `member_handle` and the target's `member_id`. Only `set_role` takes `role`. |
| `chat_launch` | `harness`, `room`, `role`, `listen`, optional existing `cwd` and optional `wait_for_mention` (default false). Both modes join immediately. Set the flag to true to defer the first model turn. |

## Host and automation options

### Retrying safely

For a file-backed source, record its SHA-256 and choose a new destination ID once. Keep both values across retries. The following PowerShell example uses an existing Claude Code ID, a single local transcript and a separate Pi store.

```powershell
$store = Join-Path $HOME '.claude'
$id = Read-Host 'Full source session ID'
$sourceFile = (mukade overview claude_code $id --root $store | ConvertFrom-Json).location
$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $sourceFile).Hash
$reserved = [guid]::NewGuid().ToString()
mukade hop claude_code $id pi --root $store --dest-root "$HOME\.pi\agent" --dest-id $reserved --expect-sha256 $hash
```

`--expect-sha256` takes 64 hex digits. A changed capture is refused before a summary call or write. For a multi-file thread, database session or OpenCode export, use the earlier manifest's `source.content_sha256`. Hashing the entire database would identify other sessions too.

- `--dest-id` reserves an unused UUID for Claude Code, Codex, Pi or Antigravity CLI. DeepSeek accepts a UUID or `session-UUID`. OpenCode uses `ses_…`. Hermes allocates its own IDs. An occupied ID is refused. Inspect it before deciding whether the first write succeeded.
- `--dest-path` reserves an absolute path within a Claude Code, Codex or Pi root, without `..`. An existing file is protected. Retain the same path on a retry.
- OpenCode supports `--dest-agent` and `--metadata-file`, a regular file holding a JSON object up to 1 MiB. For explicit IDs or metadata select a persistent database. After an uncertain import inspect the reported ID before retrying.
- `--tool-map` takes a regular JSON file up to 1 MiB with at most 4,096 entries. Each tuple has the source and destination tool names (1–256 bytes each), exact original input and mapped input. For example, `[["Bash","exec_command",{"command":"ls"},{"cmd":"ls"}]]`. Check the [conversion rules](../tool-conversion-tables.md) and destination shell.

## Using Mukade as a library

Add `mukade` from [the Git repository](https://github.com/acaprino/mukade) and pin a reviewed revision for reproducible builds. The example uses configured `CLAUDE_CONFIG_DIR` and `PI_CODING_AGENT_DIR` and creates a new native Pi session.

```rust
use mukade::{HarnessId, HopRequest, hop};
use mukade::{hop::SessionRef, roots::StoreRoots};

fn main() -> Result<(), mukade::HopError> {
    let source = SessionRef::id(HarnessId::ClaudeCode, "YOUR_SESSION_ID");
    let request = HopRequest::new(source, HarnessId::Pi, StoreRoots::from_env());
    let receipt = hop(&request)?;
    println!("{}", receipt.dest_id);
    Ok(())
}
```

`HopError::ResumeFailed` carries the receipt for the successful write. Use `hop::reads_all_branches` before offering `HopRequest.all_branches`. A source-model summary cannot combine with every branch. For large inputs use [overview, clipped or streamed reads](../reading-large-sessions.md). `ask::ask` and `models::list_models` support local harnesses independently of chat. See [Cargo features and builds](../development.md).
