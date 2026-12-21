---
adr_id: ADR-0043
version: 1
title: "Keep coordinator state scoped to a checkout and package"
status: Proposed
author: Codex
created_from_task: project-clean-coordinator
proposed_on: 2026-12-03
accepted_on: null
scope:
  paths:
    - mukade/coordinator_server.py
    - mukade/runtime.py
    - mukade/state_location.py
    - mukade/native_policy.py
  domains: [runtime, coordinator, state]
depends_on: [ADR-0003, ADR-0012, ADR-0018]
---

# Factory ADR-0043 — Keep coordinator state scoped to a checkout and package

[Proposed](README.md)

## Context

Several hosts can resume the same package in a checkout. Storing a map in ordinary project files
pollutes the working tree. A path alone can also identify the wrong project after a fresh clone.

## Decision

Route the MCP `coordinate` tool and CLI through the same runtime. Pass the absolute project
directory, action and structured arguments. Return the next call's arguments with the step and
keep a CLI fallback. Validate the runtime's coordinator protocol before registering the tool.

**State location.** The [resolver](../../mukade/state_location.py) uses the canonical project and
checkout identity plus plugin slug. Prefer an explicit absolute `MUKADE_STATE_HOME` outside the
project, with `MURO_STATE_HOME` retained for compatibility. Otherwise use `workflow-state/` in the
worktree's Git metadata, or a user-specific temporary location without Git. Import eligible prior
state on resume or write and retain original copies. Keep coordination data out of ordinary files.

**Lifecycle.** An independent non-resumable step may run directly. A resumable or compound plan
uses a confirmed map. Bind evidence to its map ID, step and catalog digest. Reuse the validated
classification on resume. Amend active maps explicitly. A stale decision requires a fresh
classification. Preserve only eligible completed steps requested for the replacement. Completion
releases the active map so later direct tasks remain possible.

**Writes.** Hold one writer lock across read, validation and publication. Validate a batch before
updating state. Recover an abandoned lock using its token after verifying the writer is gone.
Distinguish verified paths from self-reported outputs.

## Consequences

Across requests a capability receives its own outputs and keys in `reads`. Within a map, earlier
steps share context unless a producer declares `restricted_handoff`. Then the same reader rule
applies and the progress view hides the value. The host still controls filesystem and chat access.

On first completion, reconcile only previously saved direct keys. Replace one with a reusable
single-producer result with at least one passing check and remaining checks passed or inapplicable.
Remove superseded values that cannot be reused. Keep instance-qualified results in the map.
Repeating completion must leave later direct writes intact.

[Transport cases](../../tests/test_coordinator_transport.py) · [Runtime cases](../../tests/test_runtime.py)
