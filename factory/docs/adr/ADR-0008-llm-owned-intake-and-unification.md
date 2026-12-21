---
adr_id: ADR-0008
version: 1
title: "Have the model study the sources before building the catalog"
status: Proposed
author: Alfio Caprino
created_from_task: llm-owned-intake-and-unification
proposed_on: 2026-11-10
accepted_on: null
proposed_at_sha: 2e0fa680e6efd66d29d2d088294d39baf7fcc761
accepted_at_sha: null
scope:
  paths:
    - prompts/intake.md
    - prompts/harmonizer.md
    - prompts/review.md
    - mukade/factory.py
    - mukade/agent.py
  domains: [intake, harmonization]
depends_on: [ADR-0001]
---

# Factory ADR-0008 — Have the model study the sources before building the catalog

[Proposed](README.md)

## Context

Two sources that produce similar deliverables can still contribute to each other's work.
Treating them only as alternatives once left a packaged reference library unused.

## Decision

1. **Prepare evidence.** Gather the pinned snapshots, coverage, existing decisions and owner
   instructions. Preparation can be repeated. A prepared workbench alone establishes no intake result.
2. **Read for purpose.** The model identifies the outcomes, exceptions, tools and resources of
   every source. The inputs define the package scope. Record gaps and provenance. Before dropping
   a duplicate, read it and explain the comparison. A change of domain scope requires a source change.
3. **Study relationships.** End intake with a relations report. Revisit every pair of sources on
   each harmonization pass. Consider alternatives, complements, parts of a larger task and execution
   order in both directions. Report a source that still works alone.
4. **Record the choice.** Express the result as a merge, alternative, exclusion, prerequisite,
   data handoff or a reference to packaged material. Record reasons in the capability's `## Sources`
   and the router's harmonization record. Make conditional behavior explicit in a merged procedure.

## Consequences

Source order, names and equal role labels cannot decide precedence. Python validates the
[declared relationships](ADR-0012-data-flow-and-conditional-prerequisites.md). The host model
must resolve meaning and surface consequential uncertainty. A new link remains subject to
[source fidelity](ADR-0017-absorbed-content-is-not-altered.md) and single output ownership.

[Intake protocol](../../prompts/intake.md) · [Harmonizer](../../prompts/harmonizer.md) ·
[Review protocol](../../prompts/review.md)
