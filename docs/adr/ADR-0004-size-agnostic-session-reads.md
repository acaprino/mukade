---
adr_id: ADR-0004
version: 1
title: "Let readers choose how to handle large sessions"
status: Accepted
author: Alfio Caprino
created_from_task: size-agnostic-session-reads
proposed_on: 2026-11-13
proposed_at_sha: b574bc7
accepted_on: 2026-11-13
accepted_at_sha: null
scope:
  paths:
    - src/reader/**
    - src/harnesses/mod.rs
    - src/wire.rs
    - Cargo.toml
  domains: [session-reading, dependency-policy]
depends_on: [ADR-0002]
---

# ADR-0004 — Let readers choose how to handle large sessions

[Accepted](README.md)

## Context

A full decode can hold several times the size of the file in memory. Tool results account for much of
that cost. A size limit in the caller would prevent even a metadata lookup or a search. Reading only
the tail can also lose a branch, a summary or the beginning of a turn.

## Decision

The [Reader interface](../../src/reader/mod.rs) owns the choice of strategy. A caller requests the
information it needs without applying a file-size cutoff.

| Operation | Contract |
| --- | --- |
| `overview` | Return the listing row for an exact ID. Distinguish missing and ambiguous IDs. |
| `read_clipped` | Return a distinct `Clipped` value with loss counts. Preserve entry identity, order, branch selection and the digest of the original bytes. Cut long source strings at UTF-8 boundaries and keep fields used for parsing intact. |
| `read_streamed` | Deliver full entries in the same order and with the same metadata as `read`. |
| `read_streamed_with_meta` | Supply metadata before the first entry for incremental export. `DocumentWriter` must refuse a mismatched final header. |

Keep clipping outside the interchange format. Use a full read for transfers. The library remains
usable with default features disabled, independently of the [chat service](ADR-0003-local-mcp-chat.md).

## Consequences

For large JSONL files the specialized decoders can clip one record at a time. Claude Code and Pi can
reconstruct order first and reread full rows by offset. Codex full streaming, Pi histories with
`context_edit` and default implementations can still buffer the session. A single very large record
can dominate memory. The API guarantees the result, with memory use depending on the adapter.

See [strategies and thresholds](../architecture.md#reading-a-session-of-any-size),
[reader cases](../../tests/size_agnostic_reads.rs) and [export cases](../../tests/document_writer.rs).
