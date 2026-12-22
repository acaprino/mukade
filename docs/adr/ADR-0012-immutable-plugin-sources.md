---
adr_id: ADR-0012
version: 1
title: "Keep native plugin sources immutable and ship routing separately"
status: Proposed
author: Alfio Caprino
created_from_task: immutable-plugin-sources
proposed_on: 2026-12-21
proposed_at_sha: 93f1b2b20761dc2ded1fdbdf0bafc102af62c4ee
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - factory/mukade/native_projects.py
    - factory/mukade/native_policy.py
    - factory/mukade/deepseek_adapter.py
    - crates/plugin-registry/src/service/native_projects.rs
    - crates/plugin-registry/src/service/orchestration.rs
    - crates/plugin-registry/src/sources.rs
  domains: [native-project-sync, plugin-orchestration]
depends_on: [ADR-0010, ADR-0011]
---

# ADR-0012 — Keep native plugin sources immutable and ship routing separately

[Proposed](README.md)

## Context

Two profiles can use the same publisher's skill but disagree about when to invoke it. A routing
edit inside the first skill could leak between profiles or remove invocation restrictions,
comments, a byte order mark or the original line endings.

## Decision

Preserve the original plugin and skill payloads byte for byte during native adaptation, project
opening, installation and Sync. Apply this boundary to standalone skills and selected marketplace
entries too.

| Artifact | Ownership and allowed changes |
| --- | --- |
| Upstream tree, pinned inputs and original snapshots | Preserve paths, manifests, prompts, commands, hooks, licenses and media. Preserve encodings and line endings. A verified upstream revision supplies a new snapshot. |
| Host distribution | Reuse an existing native variant. Build missing manifests, registrations and manual entry points separately from the original files. Keep the selected entry isolated from other store entries. Leave an unsupported contribution inactive. |
| Project coordinator | Use the declared plugin slug and skill command. Deliver the index, exclusions, shortcuts, ordered steps and supported activation hooks here. Reference installed originals without copying their implementations or registering hooks for them. Exclude the coordinator itself from steps. |

A project's routing needs no global `AGENTS.md` entry. Personal profile instructions follow
[ADR-0010](ADR-0010-native-plugin-orchestration.md). Preserving an executable file grants no
permission to run it. Respect host trust prompts and explicit-only invocation on every target.

## Consequences

Separate adapters cost storage but allow a workflow-only change to update just the coordinator.
The original tree and source digest stay unchanged. Syncing identical inputs again should yield
no changes. The [factory's combined package](../../factory/docs/adr/ADR-0017-absorbed-content-is-not-altered.md)
has its own rules for generated entry text and packaged references. Those rules never authorize
editing a native original.

For regression coverage, compare complete source trees before and after export and Sync. Include
nested resources, invocation metadata, a byte order mark and mixed line endings. Change just the
workflow and compare the coordinator and original digests independently.

See [portable input cases](../../factory/tests/test_native_projects.py) and
[project integration cases](../../crates/plugin-factory/tests/projects.rs).
