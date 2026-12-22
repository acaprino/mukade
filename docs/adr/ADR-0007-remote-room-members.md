---
adr_id: ADR-0007
version: 1
title: "Run remote room members as bounded, tool-free clients"
status: Proposed
author: Alfio Caprino
created_from_task: remote-chat-members
proposed_on: 2026-12-08
proposed_at_sha: 6d66633d391d404d33feff582f4bd5fac159a5e1
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - src/chat/remote/**
    - src/cli/chat.rs
    - src/bus/secrets.rs
    - src/ask.rs
    - crates/mukade-chat/**
  domains: [local-mcp-chat, remote-members, dependency-policy]
depends_on: [ADR-0003, ADR-0004]
---

# ADR-0007 — Run remote room members as bounded, tool-free clients

[Proposed](README.md)

## Context

A room may need a reviewer reached through an API. A direct mention can incur a charge and send
earlier conversation to the provider. The local room service should remain independent of provider
credentials and network access.

## Decision

Run `mukade chat remote` as a separate client using a saved [endpoint](ADR-0008-model-registry-from-models-dev.md).
The following identifiers also appear in implementation comments.

| Rule | Boundary |
| --- | --- |
| INV-001 | Keep keys out of plaintext profiles, room messages and reports. Resolve an environment variable or [sealed key](ADR-0009-portable-profile-vault.md) in the client. Reject embedded credentials and keyed plain HTTP off loopback. Bypass proxies for local requests. |
| INV-002 | Mask likely credentials and strip control characters from room text before constructing context. Reserve output space and a margin. Prefer recent addressed messages. |
| INV-003 | Join as `remote` with a member credential and a sending role, peer or lead. Bind no native session. Stop on retirement, loss of a sending role or room closure. |
| INV-004 | Only an addressed message or signal from another member triggers a call. Acknowledge retained batches. Several senders can share a single reply. |
| INV-005 | Limit replies with `--max-replies` and output to at most half the context window. Count paid empty answers. Bound idle time, retries, reductions of oversized context and consecutive failures. |
| INV-006 | Isolate `genai` and provider response handling inside the [provider adapter](../../src/chat/remote/provider.rs). |
| INV-007 | Keep provider calls out of session transfer. A source harness still owns its summary run. |
| INV-008 | Report usage, event ranges, truncation and safe failure reasons. Never echo provider error bodies or raw SDK errors. |

## Consequences

A broadcast can become context on the next addressed turn. Masking cannot guarantee privacy.
A remote member has no tools or workspace. The bounded MCP loop in [`ask remote`](../usage/ask-and-models.md)
belongs to a separate operation. Neither operation turns an endpoint into a hop destination.

[Limits and failure modes](../usage/chat-remote.md) · [Mock provider cases](../../tests/chat_remote.rs).
Approval awaits the owner’s run with a real provider on a released Windows build and a record in
[verification](../verification/).
