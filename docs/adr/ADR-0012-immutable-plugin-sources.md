---
adr_id: ADR-0012
version: 1
title: Preserve original plugins and skills byte for byte in projects and Sync
status: Proposed
author: Alfio Caprino
scope:
  paths:
    - factory/mukade/native_projects.py
    - factory/mukade/native_policy.py
    - factory/mukade/deepseek_adapter.py
    - crates/plugin-factory/src/projects.rs
    - crates/plugin-registry/src/service/native_projects.rs
    - crates/plugin-registry/src/service/orchestration.rs
    - crates/plugin-registry/src/service.rs
  modules:
    - "mukade_plugin_registry::service"
  domains:
    - native-project-sync
    - plugin-orchestration
governs_symbols:
depends_on:
  - ADR-0010
  - ADR-0011
created_from_task: immutable-plugin-sources
proposed_on: 2026-12-21
proposed_at_sha: 93f1b2b20761dc2ded1fdbdf0bafc102af62c4ee
accepted_on: null
accepted_at_sha: null
last_verified_sha: null
retired_on: null
retired_reason: null
supersedes:
superseded_by: null
changes:
---

# ADR-0012 — Preserve original plugins and skills byte for byte in projects and Sync

<!-- adr-header:start -->
Version 1 · Proposed 2026-12-21 by Alfio Caprino · awaiting acceptance
<!-- adr-header:end -->

## Context

A collection can use the same upstream plugin in several projects and profiles. Writing a workflow into the first skill changes the publisher's instructions and can leak one profile's choices to another. Even rewriting only the front matter can discard invocation restrictions, metadata, comments or formatting.

## Decision

**Opening, adapting, installing and synchronizing a project must preserve every original plugin and skill byte for byte.** The same rule applies to standalone skills and selected marketplace entries.

1. Treat the upstream folder, pinned project inputs and original copies held by Sync as read-only. Keep file names, relative paths and contents, including manifests, commands, prompt text, hooks, licenses, binary assets, encoding and line endings. Never insert, remove or rewrite a file in an original tree. A verified upstream revision supplies a new snapshot. Never patch the previous snapshot.
2. Keep host adapters outside the original tree. Reuse an existing native distribution as supplied. A generated distribution can register an unchanged skill folder, provide a separate manual entry point or supply a host manifest and registration metadata. Keep the original command or skill intact beside any required entry point. Leave an unsupported contribution inactive and explain the limitation. Preserving an executable file grants no authority to run it.
3. A collection delivers a separate installable coordinator under its declared plugin slug and skill command. Only this generated plugin owns the project's semantic index, exclusions, shortcuts, ordered steps and activation hooks. It references installed originals. It never imports their implementations into the coordinator or installs their hooks on their behalf. The coordinator is ineligible as a workflow step.
4. Bind only the steps selected for the profile. Respect manual-only items, profile exclusions and local edits. Changing a workflow updates the coordinator independently of the original skills. Project routing never requires writing the user's global `AGENTS.md`. Individually approved profile instructions remain subject to [ADR-0010](ADR-0010-native-plugin-orchestration.md).

## Verification

Compare complete file trees and file bytes before and after export and Sync. Include a plugin manifest, nested resources, invocation metadata, a command, a UTF-8 byte order mark and mixed line endings. Change only a workflow and verify that the coordinator changes while the installed source digest stays the same. A repeated sync of identical inputs must make no changes.

## Consequences

The registry can keep one verified original snapshot alongside several host adapters. This costs storage. A harness can require permission to load the coordinator's context hook. Where the hook is unavailable the installed skill still exposes its description and workflow catalog. The host model decides whether a request matches.
