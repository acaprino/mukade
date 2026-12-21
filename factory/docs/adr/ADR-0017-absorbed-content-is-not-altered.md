---
adr_id: ADR-0017
version: 1
title: "Preserve source requirements through harmonization"
status: Proposed
author: Alfio Caprino
created_from_task: content-is-not-altered
proposed_on: 2026-11-12
proposed_at_sha: e5932ed
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - prompts/intake.md
    - prompts/harmonizer.md
    - prompts/delivery.md
    - prompts/review.md
    - mukade/release.py
  domains: [harmonization, provenance]
depends_on: [ADR-0008]
---

# Factory ADR-0017 — Preserve source requirements through harmonization

[Proposed](README.md)

## Context

A model needs a short description to select a skill. Once the skill runs, its method can depend
on a precise limit or exception that a summary easily drops. Permanent instructions have a
different risk because the host may never open the original later.

## Decision

Write selection descriptions, entry prompts and hook guidance for the package. Protect every
source rule, number, condition, exception and limit. Point the active step to the relevant files
and sections of the intact packaged originals. Let the original govern any discrepancy.
Keep always-on instructions in their source wording.

Change substance only as far as necessary to resolve an actual collision, such as contradictory
rules, two writers of the same output, competing activation or a step no supported host can run.
Name the collision and the smallest change in the delivery decision or under `## Sources`.
Mark package additions to permanent policy. Size, tone and preference cannot justify a change.
Preserve the source's disclosures and the host's permission boundaries.

## Consequences

A shorter entry can coexist with a complete method. The build can omit explicitly
[intake-only files](ADR-0026-source-coverage-evidence-at-intake.md) from the distribution.
It must retain every resource the method still needs. Review even apparently harmless added
conditions against source-backed [session cases](ADR-0047-context-evaluations.md).

This decision governs generated text in a combined package. Native Sync always preserves
[original files byte for byte](../../../docs/adr/ADR-0012-immutable-plugin-sources.md).
