---
adr_id: ADR-0028
version: 1
title: "Inspect a portable project and export its built adapters"
status: Proposed
author: Claude Code
created_from_task: desktop-redesign
proposed_on: 2026-11-19
accepted_on: null
scope:
  paths:
    - mukade/project.py
    - mukade/native_projects.py
    - mukade/simulate.py
    - ../crates/plugin-factory/src/projects.rs
    - ../apps/desktop/src/plugins/pages/project/Workspace.tsx
    - ../apps/desktop/src/plugins/pages/project/CapabilityList.tsx
    - ../apps/desktop/src/plugins/pages/project/graphScene.ts
  domains: [projects, desktop, export]
depends_on: [ADR-0001, ADR-0012, ADR-0016]
---

# Factory ADR-0028 — Inspect a portable project and export its built adapters

[Proposed](README.md)

## Context

A project has two audiences. An author needs to trace a combined capability back to an input.
A user wants to know what a particular harness can run today. Two profiles can open the same
project and enable different skills. Only the author's question has an answer in the file alone.

## Decision

Keep a project in one `.mp` ZIP archive. Store `mimetype` first, uncompressed, with the value
`application/vnd.mukade.project+zip`. Read older `application/vnd.muro.project+zip` files and
their `muro_version` field. Write `mukade_version` for new builds.

| Part | What travels |
| --- | --- |
| Identity and decisions | `project.json`, `sources.json`, `records.json`, `history.json` and `CHANGELOG.md`. The plugin sets the version. |
| Package | `ROUTER.md`, capabilities, delivery and discovery data, examples, evaluations, custom instructions and prompt overrides where present. |
| Original inputs | Selected files and licensing evidence at their pins in `inputs/<id>/`. Optional `native-sources.json` and `native-workflows.json` describe portable bindings. |
| Built distribution | `release/<slug>/` when built. Verify its slug, version and capability IDs against the package. |

Pack in a stable order with fixed timestamps. Identify the whole file by its SHA-256. Bound the
member count and expanded size. Reject unexpected paths, traversal, links, device names and
encrypted members before extraction. Use the digest for cached reads. Recheck installation inputs
against the archive before trusting a cached copy.

## Inspect a project

Open the [capability list](../../../apps/desktop/src/plugins/pages/project/CapabilityList.tsx) first.
Preserve catalog order and include capabilities without a discovery entry. Search by capability,
entry or intent. Selecting an input filters the list by its recorded decision targets. A recorded
example or simulation supplies the step numbers. Keep that selection when switching views.

## What the graph answers

`mukade factory project info FILE.mp` reads the package without enrolling it. Its `graph` connects
discovery entries to capabilities and exposes required order (`after`), conditional prerequisites
(`needs`) and conflicts. The [project workspace](../../../apps/desktop/src/plugins/pages/project/Workspace.tsx)
mounts the canvas on request through **Decision graph**. It highlights an input's contributions
or the numbered path of an example or simulation.
A replay uses a recorded choice. A simulation validates a new model answer. Neither observes
execution on a host. A package without capabilities has no decision graph to draw.

For a profile, use [goals and ordered steps](../../../docs/adr/ADR-0010-native-plugin-orchestration.md).
For example, excluding the redesign skill can remove a checkout goal from that profile while
the [project graph](../../../apps/desktop/src/plugins/pages/project/graphScene.ts) stays identical.
Explicitly [opening a trusted collection](../../../docs/adr/ADR-0011-native-project-sync.md)
can enroll and install its native plugins. Removing a saved path from the list leaves the file
and installations in place. Deleting the project also deletes its file.

## Export one host

`mukade factory project extract FILE.mp --harness H --out DIR` verifies the archive and copies
the carried adapter into `DIR/<H>/`. Copy the sibling `hermes-mcp/` too when the Hermes adapter
uses it. Refuse an absent build, an unavailable adapter or an existing output folder. Sync supplies
`--expect-digest` so a changed file needs fresh review. Extraction performs no rebuild or install.

## Consequences

Offer the adapters the file actually contains. Sync targets Claude Code, Codex, Pi, OpenCode,
Hermes, Antigravity and DeepSeek. VS Code Copilot is available by export. An old build may need
a [rebuild](ADR-0040-runs-that-spend-nothing.md) to add a host. Packaging checks establish
structural consistency. Trust in the publisher remains a separate decision.

[Project format](../../mukade/project.py) · [Commands](../cli.md) · [Desktop guide](../../../docs/usage/projects.md)
