---
adr_id: ADR-0011
version: 1
title: "Enroll a trusted collection in Sync on explicit open"
status: Proposed
author: Alfio Caprino
created_from_task: native-project-sync
proposed_on: 2026-12-21
proposed_at_sha: 8373ae3b52571661adc0965c176e62028b438f48
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - crates/plugin-factory/src/projects.rs
    - crates/plugin-registry/src/service/native_projects.rs
    - crates/plugin-registry/src/service/orchestration.rs
    - factory/mukade/native_projects.py
    - apps/desktop/src/plugins/pages/Projects.tsx
  domains: [native-project-sync, plugin-orchestration]
depends_on: [ADR-0010]
---

# ADR-0011 — Enroll a trusted collection in Sync on explicit open

[Proposed](README.md)

## Context

A collection can carry portable skills from different marketplaces. Opening it should make the
eligible skills available on enabled profiles while preserving the original package build and
the choices each user made locally.

## Decision

| Action | Effect |
| --- | --- |
| List projects, inspect an archive or edit a package | No installation request. |
| Explicitly open a multi-input `.mp`, one containing native metadata or one beside `native-sources.json` | List the project, enroll eligible sources and its coordinator, then attempt scoped installation on enabled profiles. Only open trusted collections. |
| Open a single-input archive without native metadata | Keep the package editor path without automatic enrollment. |
| Remove a project from the list | Forget its saved path. Installed copies remain under Sync management. |

1. Verify the archive and read pinned copies under `inputs/`. Prefer embedded native configuration.
   An external `native-workflows.json` needs an adjacent `native-sources.json` matching source IDs,
   repositories and commits.
   Discover skills from the selected input copies when there is no map. Without workflows, derive
   a goal from each eligible skill description. Installation requires no model call.
2. Keep stable registry identities per project and source. Qualify names where a host needs to
   distinguish two collections. Bind portable keys to the actual skill keys and digests for each
   profile. Exclude unavailable, deselected and manual-only steps along with their affected goals.
3. Save sources, distributions, selections and managed routes in one registry revision. Check the
   full inventory for ownership conflicts. [Scoped apply](../../crates/plugin-registry/src/service/native_projects.rs)
   skips removals and replacements requiring confirmation. A host failure leaves the enrollment
   available for recovery.
   A registry row built from the same archive is the collection's single package and has the
   coordinator's name. On an explicit open, hand its selected profiles and receipts to the coordinator,
   so scoped apply replaces that copy. A background refresh leaves the package selected. When both
   copies are already installed on a profile, keep both and report the duplicate.
4. On subsequent checks, reconsider the archive, external configuration and profile selection.
   Update only routes still owned by the collection. Respect removed rows, deselected targets
   and goals that the user edited or deleted. Keep [session rules](ADR-0010-native-plugin-orchestration.md)
   subject to separate review.

## Trust boundary

Enrollment can make portable skills and goal descriptions available to enabled profiles.
Conversion cannot approve permanent instructions, run upstream hooks or register arbitrary
servers. Omit manual-only items where the host cannot enforce explicit invocation. Explain
unsupported contributions. Leave the existing package build intact. Leave prior installations intact
too, except the collection's own single package.
See the [export and Sync targets](../../factory/docs/adr/ADR-0028-desktop-projects-and-sync.md#export-one-host).

## Consequences

The [project coordinator](ADR-0012-immutable-plugin-sources.md) can differ across profiles.
A profile without the redesign skill cannot receive a checkout goal that requires it.
Changing that selection leaves the combined build's capability graph intact. A published adapter
alone gives no guarantee that a host has the tools or permission needed to complete the task.

[Open a collection](../usage/projects.md#open-a-collection) · [Project actions](../../crates/plugin-factory/src/projects.rs) ·
[Sync policy](ADR-0014-plugin-sync-and-recovery.md)
