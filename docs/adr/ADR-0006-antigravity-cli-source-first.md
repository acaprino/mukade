---
adr_id: ADR-0006
version: 1
title: "Share the Antigravity reader and restrict writes to the CLI"
status: Accepted
author: Alfio Caprino
created_from_task: antigravity-cli-support
proposed_on: 2026-11-28
proposed_at_sha: b9cf447782fd149c94f959953b0a192e1caeda25
accepted_on: 2026-11-28
accepted_at_sha: 5d74fb660287d8e4fed76756f4873783bf00fd5f
scope:
  paths:
    - src/reader/antigravity.rs
    - src/writer/antigravity.rs
    - src/harnesses/antigravity.rs
    - src/detect/antigravity.rs
    - src/protobuf.rs
    - src/roots.rs
  domains: [harness-support, session-interchange]
depends_on: [ADR-0002]
---

# ADR-0006 — Share the Antigravity reader and restrict writes to the CLI

[Accepted](README.md)

## Context

Antigravity CLI and IDE use the same SQLite conversation layout. Folder names cannot prove which
program created a database. The CLI writer passed its live resume requirement on 2026-11-29.

## Decision

Read both stores through the [schema-1 reader](../../src/reader/antigravity.rs). Require the seven
expected tables and `step_format` 0. Open live databases read-only with their WAL visible. Never
checkpoint them. Read steps in index order and use the separate summaries database only for titles.
List a legacy encrypted `.pb` without a database as unreadable.

Use the small [protobuf decoder](../../src/protobuf.rs) for the observed wire fields. Distinguish
user input, model responses, tool calls and results. Retain other steps as internal entries.
A fork or subagent can establish lineage. A rewind into the same conversation cannot.

## Consequences

| Identity | Selection and write support |
| --- | --- |
| `antigravity` | Default detection for the shared layout. `MUKADE_AGY_HOME` locates the CLI store. The [writer](../../src/writer/antigravity.rs) creates a fresh database and carries tool exchanges as text. |
| `antigravity_ide` | Select explicitly for the IDE store, with `MUKADE_AGY_IDE_HOME` as its override. Read only. |

These variables direct Mukade's access. They do not redirect the installed applications.
The [format probe](../verification/2026-11-29-agy-writer-question.md) established feasibility.
The [live run with agy 1.5.20](../verification/2026-11-29-agy-writer-live.md) established that
the CLI could continue a conversation written by Mukade. That evidence covers the CLI alone.
