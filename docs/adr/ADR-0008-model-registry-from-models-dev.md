---
adr_id: ADR-0008
version: 1
title: Local model variants from models.dev with explicit endpoint profiles
status: Proposed
author: Alfio Caprino
scope:
  paths:
    - crates/model-registry/**
    - src/chat/remote/**
    - src/cli/ask/**
    - src/cli/chat.rs
    - src/ask.rs
  modules:
    - "mukade_model_registry"
    - "mukade::chat::remote"
  domains:
    - remote-members
    - model-registry
governs_symbols:
depends_on:
  - ADR-0007
created_from_task: model-registry
proposed_on: 2026-12-17
proposed_at_sha: 1efb30916c6a998b3e01d5fc642c888d8debe440
accepted_on: null
accepted_at_sha: null
last_verified_sha: null
retired_on: null
retired_reason: null
supersedes:
superseded_by: null
changes:
---

# ADR-0008 — Local model variants from models.dev with explicit endpoint profiles

<!-- adr-header:start -->
Version 1 · Proposed 2026-12-17 by Alfio Caprino · awaiting acceptance
<!-- adr-header:end -->

## Context

A model family can be served through several protocols, with different limits, model IDs and
feature support. Maintaining a list of model names in Mukade would tie catalog updates to
binary releases. Endpoint listings have varying coverage and often require a key.

## Decision

Use the provider and model ID from [models.dev](https://models.dev/api.json) as the identity
of a chat variant. Keep canonical IDs and families as search metadata. The
`mukade-model-registry` crate validates a bounded import and stores selected fields in SQLite.
It has no network client, provider SDK or access to conversation history.

The remote CLI owns downloading, locking and private storage. Catalog lookups can refresh a
stale snapshot. An explicit sync can force a check or swap the two accepted snapshots.
An import transaction replaces the current snapshot only after validation. A failed refresh
leaves the last accepted data available.

A profile links to a variant only through `endpoints add --from`. Pin the destination,
protocol, key variable name and token budgets when saving it. Require explicit permission
to take a destination from the catalog. Keep room members tool-free as in
[ADR-0007](ADR-0007-remote-room-members.md).

`ask remote` may read the linked variant locally. Choose a schema mode from explicit call
options, saved settings and the exact variant's advertised capabilities. Missing data stays
unknown. Keep protocol-specific serialization in genai and existing adapter checks in Mukade.
A provider success or failure never updates settings. The registry introduces no retries of a
paid request and no service running in the background.

## Consequences

The catalog can be stale or disagree with a deployment. Operators can inspect the source,
compare a linked profile with the latest limits, override defaults and roll back. Refreshing
capabilities can change an automatic schema choice. Pin a mode to keep that choice stable.
Older binaries reject the new optional profile fields. See the [usage guide](../usage/model-registry.md)
for compatibility, refresh policy, import rules and the command contract.
