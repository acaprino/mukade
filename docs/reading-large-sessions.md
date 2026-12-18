# Read a large session

[Find a session](usage/finding-sessions.md) · [Reader design](adr/ADR-0004-size-agnostic-session-reads.md) · [Client integration](usage/automation.md)

Choose the smallest result that answers the question. A short JSON response and a small memory footprint are separate properties. The adapter determines how much data the reader loads.

| Task | CLI | Rust |
| --- | --- | --- |
| Identify a thread | `overview` | `Reader::overview` |
| Show a preview | `dump --clip 4096` | `Reader::read_clipped` |
| Search complete text | `dump --stream` | `Reader::read_streamed` |
| Save an importable copy | `dump --output session.json` | `hop::export` and `hop::document` |

## Inspect one file-backed session

In PowerShell, start with an ID from `mukade list`. Each command below is independent once the two variables are set.

```powershell
$store = Join-Path $HOME '.claude'
$session = Read-Host 'Full Claude Code ID'
mukade overview claude_code $session --root $store
mukade dump claude_code $session --root $store --clip 4096 --output .\preview.json
mukade dump claude_code $session --root $store --stream --output .\entries.jsonl
```

**Overview** gives one listing row. For Claude Code, Pi and Codex the reader can get metadata from the file ends. Other readers can list the store to locate the ID.

**Clip** truncates individual strings to a prefix. Values below 1,024 bytes become 1,024. The total output can still be large. Inspect `clipped.max_string_bytes`, `strings`, `bytes_dropped` and `streamed`. A negative search result only covers the retained prefixes. A clipped document cannot be imported, even when no string exceeded the limit.

**Stream** writes one object with `id`, `kind` and `raw` per entry, followed by a final object containing `meta`. Consume it one line at a time. Check the process status and the final record before treating the stream as complete. For example, search an existing stream without printing the matching content.

```python
import json

with open("entries.jsonl", encoding="utf-8") as entries:
    for line in entries:
        entry = json.loads(line)
        if "raw" in entry and "parse()" in json.dumps(entry["raw"]):
            print(entry["id"])
```

Use one preview mode per command. Both require a stored session ID. Leave off `--from-file`, `--children`, `--all-branches` and compaction options. For [export and import](usage/moving-sessions.md), make a full document separately.

## Memory behavior

| Source | Clipped read | Complete entry stream |
| --- | --- | --- |
| Claude Code, Pi | Above 16 MiB, decode record by record | Establish native order first, then reread records by offset |
| Codex | Above 16 MiB, decode record by record | Load the session before emitting entries |
| Other readers | Can load the full session before clipping | Can load the full session before emitting entries |

Even the two-pass readers keep ordering information and must handle the largest single entry. Avoid collecting the stream into an array. A full hop, summary or import may require substantially more memory. Use `--timing` to inspect the phases on stderr.

For Rust clients, `read_streamed_with_meta` calls the metadata callback before the first entry. The CLI places the final metadata at the end of the stream. See the [reader trait](../src/reader/mod.rs) and [size-focused test cases](../tests/size_agnostic_reads.rs).
