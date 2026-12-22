---
adr_id: ADR-0047
version: 1
title: "Evaluate discovery, intent boundaries and session behavior separately"
status: Proposed
author: Codex
created_from_task: context-and-intent-evaluations
proposed_on: 2026-12-17
accepted_on: null
scope:
  paths:
    - mukade/context_eval.py
    - mukade/evals.py
    - mukade/fleet.py
    - mukade/factory.py
    - mukade/store_lab.py
    - prompts/test-designer.md
    - prompts/adversarial-review.md
  domains: [projects, ai, verification]
depends_on: [ADR-0003, ADR-0008, ADR-0014, ADR-0017, ADR-0034]
---

# Factory ADR-0047 — Evaluate discovery, intent boundaries and session behavior separately

[Proposed](README.md)

## Context

A host can miss the right skill even if the package routes every request correctly once invoked.
A session rule can keep all the original sentences yet acquire a condition that turns a default
into an opt-in. Replaying a known route cannot reveal either failure.

## Decision

Start from original installation conditions, verified intake and pinned evidence. Have the host
predict expected behavior before reading any existing answers. Give an independent reviewer
source locations and the [adversarial review prompt](../../prompts/adversarial-review.md).
Use [the designer](../../prompts/test-designer.md) to write three complementary suites.

| Question | Suite | Evidence |
| --- | --- | --- |
| Did the host load the right skill? | `trigger-eval-cases.json` | Blind requests, repeated runs, correct activation and abstention. Use `--fleet` to catch selection of a sibling package and test the actual set of exposed skills. |
| Did the package choose the right work? | `eval-cases.json` | Blind routing decisions checked by the runtime against acceptable statuses, ordered capabilities, branches and refusals. |
| Did context change the result? | `context-eval-cases.json` | Paired requests at intent boundaries and multi-turn sessions citing an original source and the delivered policy. |

For a contrast, every accepted answer on the positive side must include the intent. Every
answer on the near miss must exclude it. Explain why the two requests are close. Hash the entire
reviewed policy, including added conditions. Use `eval check` to expose coverage gaps. For mixed
packages, connect both invocation and abstention to session turns.

Compare originals and package in two fresh histories with matching settings. Present one turn
at a time without the desired effects. Record exact replies, skills, evidence and the reviewer's
judgment of both rule application and outcome. Score in order against the tested catalog and
the same fleet settings. Repeat on either side of the threshold where entries fold into a
single skill. Label simulation and live observation separately.

## Consequences

A scorer can reject missing evidence or a stale digest. It cannot authenticate a transcript.
The [store lab](ADR-0034-project-stores.md) checks carried code, policy bytes and registration
offline. Live host loading and behavior still require observation.

Keep older archives readable. A store can maintain `.github/context-cases.json` externally until
its readers support the new member. Evaluate it explicitly with a compatible factory. Keep cases
and transcripts out of delivered instructions.

[Evaluation commands](../cli.md#design-verify-and-challenge-the-suites) ·
[Context cases](../../tests/test_context_eval.py) · [Store lab cases](../../tests/test_store_lab.py)
