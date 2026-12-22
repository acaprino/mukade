---
adr_id: ADR-0033
version: 1
title: "Review source servers and package tools at their pinned commits"
status: Proposed
author: Claude Code
created_from_task: package-mcp-server
proposed_on: 2026-11-23
accepted_on: null
scope:
  paths:
    - mukade/delivery.py
    - mukade/server_review.py
    - mukade/package_server.py
    - mukade/mcp_client.py
    - mukade/argv_template.py
    - mukade/adapters.py
  domains: [delivery, mcp, harmonization]
depends_on: [ADR-0016, ADR-0009]
---

# Factory ADR-0033 — Review source servers and package tools at their pinned commits

[Proposed](README.md)

## Context

Two sources can expose similar tools with different effects. Registering both indiscriminately
can duplicate an action. Combining their servers can hide what a tool writes or sends.

## Decision

Declare a shipped server once in `mcp_servers` with name, source, argument vector and optional
non-secret environment data. Include its required files. A server the source only contacts stays
a runtime dependency. Keep the package's own tools distinct from its coordination interface.

| Registration | Responsibility |
| --- | --- |
| Primary server, normally `<slug>` | Expose [`coordinate`](ADR-0043-coordinator-transport-and-state.md) for the combined runtime. |
| Absorbed server | Retain the original name unless it collides with a generated ID. Update child and forwarding references together when deriving a safe name. |
| Optional `<slug>-tools` server | On Claude Code and Antigravity, register the package server in place of its children. Each declared tool forwards to a child or runs a packaged command without a shell. Other adapters keep supported original registrations. |

The model records tool provenance, effects, overlaps, decisions and reasons in `server_review`.
Bind the review to pinned commits. Require the owner's recorded `server_choice` for the combined
server and account for every gated tool served or omitted, including unknown effects. Revisit
the review and owner decision on a changed serving commit. The build checks consistency without
starting the servers.

## Consequences

The [validator](../../mukade/server_review.py) can detect stale reviews, missing references and
inconsistent decisions. It cannot prove the inventory complete or classify side effects. Keep
timeouts and cancellation explicit. A cancelled command may already have changed external state.
Inspect that state before retrying. Existing packages can retain earlier registration names.

[Package server](../../mukade/package_server.py) · [Delivery cases](../../tests/test_package_server_delivery.py)
