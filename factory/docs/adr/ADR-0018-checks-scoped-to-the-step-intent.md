---
adr_id: ADR-0018
version: 1
title: "Bind checks and evidence to the selected intent and step"
status: Proposed
author: Alfio Caprino
created_from_task: checks-scoped-to-the-step-intent
proposed_on: 2026-11-13
proposed_at_sha: 271bd6f
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - mukade/core.py
    - mukade/runtime.py
    - mukade/routing.py
    - prompts/harmonizer.md
    - prompts/review.md
  domains: [coordinator, verification]
depends_on: [ADR-0003, ADR-0012]
---

# Factory ADR-0018 — Bind checks and evidence to the selected intent and step

[Proposed](README.md)

## Context

A capability supported two intents. A step for one of them asked the host to certify a panel
that existed only in the other. The resulting evidence could look complete while proving nothing.

## Decision

For a multi-intent capability, `intent_checks` covers every intent and assigns each check to at
least one intent. An unconditional `after` step has no independently chosen intent, so its possible
intents must share one check scope.

Ask whether the subject of each check can be absent, even for a single-intent capability.
Declare such a premise in `check_conditions`. Only a conditional check permits `not-applicable`,
and the host must explain why. The model judges the condition. The runtime enforces the scope
and requires evidence.

For a map, accept outputs and checks only against the returned map ID and step. A batch that
contains a wrong step, an out-of-scope check or missing required evidence must leave existing
evidence intact.

## Consequences

Declaring an unnecessary check can block a legitimate run. Fix the scope in harmonization.
A passing result for a neighboring intent cannot substitute for the missing evidence.
Keep completion and later reuse subject to the [state rules](ADR-0043-coordinator-transport-and-state.md).

[Check scope cases](../../tests/test_check_scope.py) · [Runtime cases](../../tests/test_runtime.py)
