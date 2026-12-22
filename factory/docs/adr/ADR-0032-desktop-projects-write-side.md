---
adr_id: ADR-0032
version: 1
title: "Protect project edits and disclose authoring costs"
status: Proposed
author: Claude Code
created_from_task: projects-write-side
proposed_on: 2026-11-21
accepted_on: null
scope:
  paths:
    - mukade/project_work.py
    - mukade/project.py
    - ../crates/plugin-factory/src/project_jobs.rs
    - ../crates/plugin-factory/src/jobs.rs
    - ../apps/desktop/src/plugins/pages/project/write/**
  domains: [projects, desktop, authoring]
depends_on: [ADR-0008, ADR-0017, ADR-0024, ADR-0028]
---

# Factory ADR-0032 — Protect project edits and disclose authoring costs

[Proposed](README.md)

## Context

Changing an author's name requires no model. Combining another input can change routing, licensing
and the built plugin. A project may come from someone else, and a long run can outlive the version
of the file that the user reviewed.

## Decision

1. **Separate edits from runs.** Use `project edit` offline for the display name, author, repository,
   changelog and records. Repack from the archive's own inputs and release. Use `create_project`
   or `project_job` for harmonization, adding or removing inputs, moving a pin or changing
   instructions. A [rebuild or mechanical pin change](ADR-0040-runs-that-spend-nothing.md) can reuse
   existing decisions without starting an agent.
2. **Preserve authority.** The user controls binding decisions, their reasons and the original
   [instruction files](ADR-0024-custom-instructions-markdown.md). Require the agent to follow
   binding records or stop. Reserve project identity, version, history and final changelog for the
   application. Record the agent's shaping decisions and proposed summary separately.
3. **Check before spending.** Check the target folder, plugin identity, inputs, repository, engine
   and applicable budget before launching. Serialize assisted runs with plugin adaptations. Work in
   a private job folder. Keep project-provided agent settings out of the launch.
4. **Use a supported writer.** Claude Code uses user settings and enforces a dollar limit. Hermes
   Agent uses `--ignore-rules`. OpenCode disables project configuration and Claude Code integration.
   The latter two have time limits and no dollar cap. Say so before starting. Report costs only
   where available. Simulation has its own set of agents and cannot authorize a project write.
5. **Commit one valid archive.** Check protected inputs, build, record the run and pins, advance
   the chosen version and combine the summary with measured changes. Require the digest of the
   file that was opened. Refuse a changed file or a new destination that already exists.
6. **Limit cancellation to the reversible phase.** A cancelled preparation or failed run leaves the previous archive
   in place. Once building and saving has begun, let the commit finish. A request to cancel at
   that point reports the current phase.
7. **Show progress.** Surface phase, time, available activity, logs and cancellation on the job
   card and in Activity. Refresh the list and project after completion.

## Consequences

Saving a project leaves installation to an explicit action or the
[collection's Sync policy](../../../docs/adr/ADR-0011-native-project-sync.md).
Authoring agents can execute commands and use the person's account. Only use trusted inputs.
A time limit cannot bound provider charges.

[Job implementation](../../../crates/plugin-factory/src/project_jobs.rs) ·
[Job and agent cases](../../../crates/plugin-factory/tests/project_jobs.rs) ·
[Archive writes](../../mukade/project_work.py)
