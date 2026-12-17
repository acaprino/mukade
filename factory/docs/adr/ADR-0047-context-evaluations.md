---
adr_id: ADR-0047
version: 1
title: Verify intent boundaries and session behavior separately
status: Proposed
author: Codex
scope:
  paths: [muro/context_eval.py, muro/factory.py, muro/store_lab.py, prompts/test-designer.md, prompts/adversarial-review.md]
  modules: [muro.context_eval, muro.factory, muro.store_lab]
  domains: [projects, ai, verification]
governs_symbols: [test_design_prompt, adversarial_prompt, inspect_suites]
depends_on: [ADR-0008, ADR-0017, ADR-0034, ADR-0037, ADR-0045]
created_from_task: context-and-intent-evaluations
proposed_on: 2026-12-17
accepted_on: null
---

# ADR-0047. Verify intent boundaries and session behavior separately

Implemented locally on 2026-12-17. The owner requested clear harmonization
instructions, generated intent and context tests and an adversarial review
prompt. The format and compatibility choices below are proposed implementation
details. The text awaits separate approval.

## Problem

A catalog can route every intent correctly while an added sentence limits a
default to requests that name it. All original lines can still be present.
A rebuilt adapter can also ship the correct policy file while registering a
different native rule. An offline replay from expected decisions cannot detect
a host ignoring its session instructions.

## Decision

The host AI derives a test matrix from the original installation conditions
before consulting current gold. It owns semantic judgments. The harmonizer
receives the test design protocol on every preparation. Both desktop authoring
prompts direct the host to the designer and the coverage check. Before the
first pack a verified intake matching the manifest supplies source evidence. A standalone author
can work one source at a time from the manifest and a separate inventory. An
independent reviewer gets source locations without the current answers.

A project may carry `context-eval-cases.json` beside its two routing suites.
Its contrasts name an intent and two distinct routing requests. The positive
requires that intent in every permitted answer. The negative excludes it in
every answer. The author explains why they are neighbors. Session cases
reference original text, the delivered rule and an ordered conversation. A
hash covers the complete reviewed policy, including all added conditions.
It guards against unreviewed drift. The reviewer must still check the initial
meaning and every deliberate update.

Strict checking requires explicit routes, intent boundaries, conditional
branches, refusal cases, activation coverage and at least one positive
observation target for each session source. Mixed packages link both an
invocation and an abstention to session turns. The store lab checks native
rule bytes and the long-policy registration without executing a package hook.
The offline report always leaves observed behavior open.

The host conducts two separate runs on fresh histories. A reviewer judges the
verbatim responses and records evidence, whether the rule applied and whether
the specific expectation held. The scorer checks completeness, turn order,
linked skill activations, the catalog, original references and the tested
surface, including folding. It relies on reported observations and cannot
authenticate transcripts or prove a host ran. A simulation stays a simulation.

## Compatibility

Older projects can still be opened and replayed. A store can maintain
`.github/context-cases.json` independently while its workflow uses an earlier
factory. Use the updated factory to evaluate that file explicitly. An old
workflow continues to run its own existing checks. Move the suite into the
project once every reader understands the new member. No test cases or
transcripts are injected into session text.

## Consequences

The [commands](../cli.md) let authors review unclassified gaps, prepare blind
sessions and challenge the tests with isolated mutations. Semantic fidelity,
native loading, unobserved skill calls and long-session effects still need
independent evidence. See [verification](../verification/2026-12-17-context-evaluations.md).
