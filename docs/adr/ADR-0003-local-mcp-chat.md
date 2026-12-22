---
adr_id: ADR-0003
version: 1
title: "Keep room history and delivery in one local service"
status: Proposed
author: Alfio Caprino
created_from_task: local-mcp-chat
proposed_on: 2026-11-11
proposed_at_sha: ba02882
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - src/bus/**
    - src/chat/**
    - src/cli/chat.rs
    - src/reader/origin.rs
    - crates/mukade-chat/**
  domains: [local-mcp-chat]
depends_on: [ADR-0001]
---

# ADR-0003 — Keep room history and delivery in one local service

[Proposed](README.md)

## Context

Several agents can share a working directory or a harness while running different conversations.
They need a common history, a reliable way to recover after disconnecting and a clear boundary
between a room message and a private native transcript.

## Decision

One authenticated MCP service owns the SQLite room ledger per private data directory. It listens
on loopback using Streamable HTTP. A process lock and instance identity guard startup and shutdown.
The service identity survives restarts. Clients use the endpoint. The [bus](../../src/bus/) enforces
the same rules for desktop, CLI and agent requests.

Separate host administration from member operations. Leads assign work, workers signal against
an instruction, peers converse and observers inspect a reduced view. Deleting a room requires the
reviewed revision of a closed room. Track managed launches with [owner locks](../../src/chat/presence.rs).
An abandoned lock allows recovery after a missed leave. A slow answer alone leaves membership intact.

## Invariants

| Rule | Contract |
| --- | --- |
| INV-001 | One service owns each canonical chat data directory. Clients use its endpoint. |
| INV-002 | Treat native transcripts as read-only. Explicit integration changes preserve unrelated settings. |
| INV-003 | Require an observer and an explicit, exact session binding. Exclude raw tool payloads from the reduced view. |
| INV-004 | Stage reads until acknowledgment advances the cursor. Return pending delivery before applying new filters. |
| INV-005 | Check messages and signals before persistence. Mask sensitive fields before clipping. |
| INV-006 | Preserve rooms, membership, history and pending delivery across service restarts. |
| INV-007 | Protect service and member credentials and keep them out of conversation content. |
| INV-008 | Keep session transfer, export and native summaries independent of room state. |
| INV-009 | Rejoining rotates the member handle. Leaving or unbinding revokes observation access. |
| INV-010 | Deduplicate mutations by request ID. Repeating an old acknowledgment cannot consume a later batch. |

## Consequences

An acknowledged message can still await a reply. Track replies and worker signals separately.
The room stores conversation events while each harness owns its session and files. Native integration
can require explicit configuration or hook trust. A launch can wait for its first mention without
spending a model turn.

See [launch and roles](../usage/chat.md), [delivery tests](../../tests/chat_mcp.rs),
[observation tests](../../tests/chat_observe.rs) and [program boundaries](ADR-0013-desktop-and-command-boundaries.md).
