---
adr_id: ADR-0014
version: 1
title: "Expose focused discovery entries for one package catalog"
status: Proposed
author: Alfio Caprino
created_from_task: discovery-entries
proposed_on: 2026-11-11
proposed_at_sha: 4c77a6c
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - mukade/entries.py
    - mukade/adapters.py
    - mukade/system_section.py
    - mukade/fleet.py
    - mukade/runtime.py
  domains: [discovery, routing]
depends_on: [ADR-0003]
---

# Factory ADR-0014 — Expose focused discovery entries for one package catalog

[Proposed](README.md)

## Context

A single broad skill description can hide specific capabilities. Exposing every operation as
a distinct skill can overwhelm a host when several packages are installed together.

## Decision

The harmonizing model may group capabilities in `entries.json`. Describe each entry by the
result or symptom it handles and distinguish nearby alternatives. Validate unique names under
the command prefix, known capability IDs, full coverage and one-line descriptions within the
host limit. Optional `absorbs` names must come from `plugin.replaces`. Include the replacement
sentence in the description budget.

Every entry points to the same coordinator. A focused view supplies the relevant capabilities
in full, with a compact index of the rest. Include declared inputs and outputs so a producer or
consumer outside the current focus is still visible. The umbrella covers broader requests.
Generate the Mukade system section from package data before any declared permanent policy.
A package with no skills needs no discovery index.

## Consequences

For compatible combined packages, [Sync](../../../crates/plugin-registry/src/fleet.rs) can
group entries under each package command when a profile exceeds its skill budget. Keep explicit
commands available and generate any derived copies separately. Preserve legacy registrations,
launchers and instruction markers. Treat replacement overlaps as review findings.
[Native workflows](../../../docs/adr/ADR-0010-native-plugin-orchestration.md#compatibility)
can explicitly select installed originals.

[Entry validation](../../mukade/entries.py) · [Combined installation cases](../../tests/test_fleet_surface.py)
