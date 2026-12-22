---
adr_id: ADR-0002
version: 1
title: "Require a verified writer for each session destination"
status: Accepted
author: Alfio Caprino
created_from_task: brainstorm-hermes-deepseek-harness
proposed_on: 2026-10-31
proposed_at_sha: d2fb033fd90bdc654efe2b64081be64161fdeb19
accepted_on: 2026-11-12
accepted_at_sha: 879368a78a440c417fb047dbe17913bd1605a4ad
scope:
  paths:
    - src/harnesses/**
    - src/reader/hermes.rs
    - src/reader/deepseek_harness.rs
    - src/writer/hermes.rs
    - src/writer/deepseek_harness.rs
    - src/hop.rs
  domains: [harness-support, session-interchange]
depends_on: []
---

# ADR-0002 — Require a verified writer for each session destination

[Accepted](README.md)

## Context

A reader can recover history even when the harness owns every write to its store. A valid-looking file
alone gives no assurance that the destination will resume the conversation. The accepted amendment of
2026-11-12 established write support for both Hermes Agent and DeepSeek Harness.

## Decision

Each [harness adapter](../../src/harnesses/mod.rs) exposes a reader and may expose a `Destination`.
Refuse an unsupported destination before planning a write. Qualify a new writer by opening and
continuing a Mukade-written session in the real harness. Keep conversion losses in the transfer report.

| Adapter | Evidence the reader requires | How a transfer lands |
| --- | --- | --- |
| Hermes Agent | Read-only `state.db` at schema 32 or later with the required columns | Run `hermes sessions import --from claude` on a private temporary file. Hermes owns the database write and assigns the ID. Calls and results travel as text. |
| DeepSeek Harness | Version 4 event log, plain or in checksummed Zstandard frames | Write a new v4 log that `dsh` can resume. Reconstruct the active history from append and replacement events. Refuse unknown mandatory events. |

## Consequences

A new schema number alone cannot establish compatibility. Hermes can add columns without a version
change. DeepSeek can retain older logs beside v4. Neither justifies weakening the reader's checks.
Antigravity IDE and VS Code Copilot Chat illustrate the reader-only case. A separate export format for
a plugin says nothing about a harness's ability to accept a session.

See the recorded [Hermes import](../verification/2026-11-12-hermes-writer-live.md),
[DeepSeek resume](../verification/2026-11-12-dsh-writer-live.md) and
[Antigravity decision](ADR-0006-antigravity-cli-source-first.md).
