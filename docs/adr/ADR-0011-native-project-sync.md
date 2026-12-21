---
adr_id: ADR-0011
version: 1
title: Opening a collection enrolls its portable inputs in Sync
status: Proposed
author: Alfio Caprino
scope:
  paths:
    - factory/mukade/native_projects.py
    - crates/plugin-factory/src/projects.rs
    - crates/plugin-registry/src/service/native_projects.rs
    - crates/plugin-registry/src/sources.rs
    - crates/plugin-registry/src/service/orchestration.rs
    - apps/desktop/src/plugins/pages/Projects.tsx
  modules:
    - "mukade_plugin_registry::service"
  domains:
    - plugin-orchestration
    - native-project-sync
governs_symbols:
depends_on:
  - ADR-0010
created_from_task: native-project-sync
proposed_on: 2026-12-21
proposed_at_sha: 8373ae3b52571661adc0965c176e62028b438f48
accepted_on: null
accepted_at_sha: null
last_verified_sha: null
retired_on: null
retired_reason: null
supersedes:
superseded_by: null
changes:
---

# ADR-0011 — Opening a collection enrolls its portable inputs in Sync

<!-- adr-header:start -->
Version 1 · Proposed 2026-12-21 by Alfio Caprino · awaiting acceptance
<!-- adr-header:end -->

## Context

A person opening a design collection expects to ask for a better checkout on any enabled profile. The collection can contain nested skills from different marketplaces, explicit commands and event handlers. Some upstream plugins publish a manifest for just one host. The same store can also contribute different skills to two collections.

## Decision

An explicit open of a multi-input project or a project with native metadata requests installation on enabled profiles. Reading the list, inspecting a project and background project editing do not request installation. A single-input archive without native metadata keeps the existing opening behavior.

1. The factory checks the archive digest, layout and embedded release. Use the pinned copies under `inputs/`. Prefer the packaged source map and workflow file. An older archive can use adjacent JSON files if the map matches the source IDs, repositories and commits. Without a map discover the skills in the selected input copies. Without workflows derive one goal per eligible description. There is no model call during installation.
2. Keep the project's public source IDs and skill names. Use one stable registry ID per project and source. Generate ordinary host manifests and skill folders with their relative resources. For a directly selected plugin or marketplace entry, preserve its native variants and fill missing variants from the selected folder. Never borrow another store entry. Where a host uses only a package name for identity, qualify a conflicting collection package with the project slug.
3. Save the original sources, available distributions, profile selections and managed routes in one registry revision. Check the full inventory for ownership conflicts. Apply only the project's eligible operations. A failed installation leaves the project available for repair. Removing a project from the list leaves installed files in place. Reopening respects a removed row, a deselected target and a changed or removed workflow.
4. Bind the workflow to the actual skill keys and digests for each profile. The host chooses by meaning. Deliver the index and ordered handoff through the project's own installable coordinator. Preserve every original plugin and skill as specified in [ADR-0012](ADR-0012-immutable-plugin-sources.md). Dispatch always returns full keys.
5. The ordinary sync cycle checks the archive, external configuration files and profile selection again. A changed input invalidates the previous plan. Rebuild the managed bindings for verified revisions. Keep personal workflow edits and reviewed session policies under the control of [ADR-0010](ADR-0010-native-plugin-orchestration.md).

## Boundaries

Opening a collection authorizes its portable skills and goal descriptions to enter the enabled profiles. Only open collections from trusted publishers. The conversion does not execute upstream hooks, install arbitrary servers, elevate a command into an implicit step or approve a permanent prompt. A host that cannot enforce manual invocation omits that item. Report unsupported contributions and keep the original archive intact.

The seven Sync targets are Claude Code, Codex, Pi, OpenCode, Hermes, Antigravity and DeepSeek. VS Code Copilot is an export target. An adapter makes a skill discoverable. Host capabilities, third-party tools, credentials and model behavior still determine whether the requested work can run.

## Compatibility

Keep the existing package installer, archive formats, compatibility aliases and profile markers. The new path never repacks the project, alters its source repository or uninstalls a previous coordinator. An active native workflow takes precedence for its own steps. The existing session-policy approval path remains available separately.
