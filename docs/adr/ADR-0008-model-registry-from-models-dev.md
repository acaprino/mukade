---
adr_id: ADR-0008
version: 1
title: "Keep model catalog variants separate from endpoint profiles"
status: Proposed
author: Alfio Caprino
created_from_task: model-registry
proposed_on: 2026-12-17
proposed_at_sha: 1efb30916c6a998b3e01d5fc642c888d8debe440
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - crates/model-registry/**
    - src/chat/remote/registry.rs
    - src/chat/remote/profile.rs
    - src/chat/remote/plan.rs
    - src/cli/ask/**
    - src/ask.rs
  domains: [model-registry, remote-members]
depends_on: [ADR-0007]
---

# ADR-0008 — Keep model catalog variants separate from endpoint profiles

[Proposed](README.md)

## Context

A model family may be available through several providers with different IDs, protocols, limits
and features. A catalog update must never silently redirect a paid call or its credential.

## Decision

Use the provider and model ID from [models.dev](https://models.dev/api.json) as the variant key.
Families and canonical IDs help search. The [registry crate](../../crates/model-registry/) validates
bounded imports and stores snapshots in SQLite. The [remote CLI](../../src/chat/remote/registry.rs)
owns downloads, locking and private storage. Catalog operations and explicit profile imports may
refresh stale data. Validate before replacing a snapshot and keep the last good data available
after failure. An explicit rollback swaps the accepted snapshots.

`endpoints add --from` links a saved profile to a variant. Require explicit permission to adopt a
catalog destination. Save protocol, destination, model, key reference and budgets in the profile.
A room member uses those settings. `ask remote` can consult an existing local variant for schema
support. Explicit options take precedence over profile settings and then advertised capabilities.
Missing data stays unknown.

## Consequences

A refresh can change automatic schema selection. Pin a mode for repeatable behavior. Model calls
do not initiate a catalog download, edit profiles in response to provider behavior or retry a paid
request to probe a feature. A deployment may still disagree with its catalog entry.

See [catalog commands and rollback](../usage/model-registry.md) and
[endpoint storage](ADR-0009-portable-profile-vault.md).
