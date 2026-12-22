---
adr_id: ADR-0003
version: 1
title: "Let the host choose intents and the runtime validate the choice"
status: Proposed
author: Alfio Caprino
created_from_task: ai-owned-intent-classification
proposed_on: 2026-11-09
accepted_on: null
proposed_at_sha: 2e0fa680e6efd66d29d2d088294d39baf7fcc761
accepted_at_sha: null
scope:
  paths:
    - prompts/classify.md
    - mukade/core.py
    - mukade/routing.py
    - mukade/runtime.py
    - mukade/adapters.py
  domains: [routing, coordinator]
depends_on: [ADR-0008]
---

# Factory ADR-0003 — Let the host choose intents and the runtime validate the choice

[Proposed](README.md)

## Context

A request for a hero image does not by itself imply an animation. A keyword router or a
first-matching role would silently select a method and require code changes for every new domain.

## Decision

The model describes each capability's outcomes as `intents` with IDs, descriptions and exclusions.
Distinguish the nearest competing outcome. Keep `role` for responsibility and `when` for factual
stack constraints. Preserve the ordered intent IDs in the sixth router column.

For coordinated work, `plan` without a decision returns `classification-required` with the task,
constraints and catalog. The host judges the request and context. It selects capability and intent
pairs with reasons, asks for clarification or returns `no_match`. Only a selected decision can
proceed. Reassess follow-ups against the requested result. Ask for confirmation where needed.

The [resolver](../../mukade/routing.py) checks task, stack and catalog binding, validates references,
rejects incompatible choices and orders explicit selections and declared prerequisites. Repeated
instances need distinct step IDs. The runtime cannot invent an intent, add an alternative by
keyword or choose a fallback when the model abstains.

## Consequences

A generated skill can direct an independent operation to its packaged method and applicable checks.
Use the runtime for saved inputs and required handoffs. Compound tasks, conditions, active maps,
resumption and stack constraints need coordination. Honor a package's custom runtime contract.

A valid decision may still choose the wrong method. Exercise close counterexamples through
[separate evaluations](ADR-0047-context-evaluations.md). Native profile `dispatch` uses installed
skill keys and its [own protocol](../../../docs/adr/ADR-0010-native-plugin-orchestration.md).

[Classification instructions](../../prompts/classify.md) · [Routing cases](../../tests/test_ai_routing.py)
