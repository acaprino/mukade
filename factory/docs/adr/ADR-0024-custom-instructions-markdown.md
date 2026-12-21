---
adr_id: ADR-0024
version: 1
title: "Bind owner instructions to their exact Markdown inputs"
status: Proposed
author: Codex
created_from_task: custom-instructions
proposed_on: 2026-11-15
accepted_on: null
scope:
  paths:
    - mukade/custom_instructions.py
    - mukade/delivery.py
    - mukade/project_work.py
    - prompts/delivery.md
  domains: [intake, owner-instructions]
depends_on: [ADR-0008, ADR-0017]
---

# Factory ADR-0024 — Bind owner instructions to their exact Markdown inputs

[Proposed](README.md)

## Context

Owner instructions can concern every turn or a single operation. Inferring priority from filenames
would change behavior when the owner reorganizes a folder. An external edit can also leave the
registry revision unchanged.

## Decision

Collect UTF-8 Markdown recursively under `custom-instructions/` beside `sources.json`. Require
regular files and preserve bytes. No front matter is required. Snapshot each file for review.
The model decides scope, coexistence and [delivery](ADR-0016-delivery-form-and-self-registering-releases.md)
and records a decision for each exact relative path.

Keep `digest`, file hashes and `intake_only_paths` in `delivery.custom_instructions`. Bind the digest
to sorted relative paths and file hashes. Count the collection once for the permanent policy
allowance. Source validation requires the full inventory. The release includes the runtime subset
and `custom-instructions.lock.json` to account for deliberate omissions.

## Consequences

Adding, renaming, editing or removing a file requires renewed harmonization. Check the snapshot
again before accepting an adaptation or applying a plan. The digest shows that the inputs match.
Only review and session evidence can establish how well the resulting rule works.

[Input handling](../../mukade/custom_instructions.py) · [Behavior cases](../../tests/test_custom_instructions.py)
