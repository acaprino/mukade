---
adr_id: ADR-0012
version: 1
title: "Keep prerequisites, conflicts and data flow distinct"
status: Proposed
author: Alfio Caprino
created_from_task: data-flow-and-conditional-prerequisites
proposed_on: 2026-11-10
proposed_at_sha: 77b7a76
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - mukade/core.py
    - mukade/routing.py
    - mukade/runtime.py
    - mukade/guide.py
    - prompts/harmonizer.md
  domains: [routing, coordinator, data-flow]
depends_on: [ADR-0003]
---

# Factory ADR-0012 — Keep prerequisites, conflicts and data flow distinct

[Proposed](README.md)

## Context

A design step might always follow a brief, require research only for a new product, or reuse a
previous result when available. Treating every dependency as mandatory would add unnecessary
work and could overwrite a verified result.

## Decision

The model declares each relation in the catalog. The resolver enforces the declared meaning.

| Field | Effect |
| --- | --- |
| `after` | Require the named prerequisite before this capability. The resolver can expand it. |
| `needs` | The model judges each condition for the task and records a reason either way. When it applies, explicitly select the prerequisite first. Keep its graph label to five words or fewer. |
| `conflicts` | Refuse incompatible capabilities even across different roles. Reject competing variants and conflicting ownership before execution. |
| `outputs` | Give each key one producer. Qualify results of repeated instances by step ID. |
| `reads` | Allow reuse of a different producer's saved key. It neither schedules nor orders work. The producer's own keys are implicit. |

Check references, cycles and ambiguous repeated prerequisites. A conditional prerequisite binds
to a specific instance when several are available. Keep the conditions and data flow in capability
metadata. The router table remains a compact index.

## Consequences

A catalog graph can show possible relationships. Only a validated selection gives a particular
path. An edge cannot establish permission to invoke a tool. A missing declaration can still cause
a semantic conflict, so review shared artifacts and side effects during harmonization.

[Conditional cases](../../tests/test_conditional_needs.py) ·
[Saved values and writer lock](ADR-0043-coordinator-transport-and-state.md) ·
[Package views](ADR-0028-desktop-projects-and-sync.md)
