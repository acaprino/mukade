---
adr_id: ADR-0026
version: 1
title: "Account for every file the method needs at runtime"
status: Proposed
author: Claude Code
created_from_task: taste-skill-truncated-intake
proposed_on: 2026-11-17
accepted_on: null
scope:
  paths:
    - mukade/coverage.py
    - mukade/sources.py
    - mukade/release.py
    - prompts/intake.md
  domains: [intake, sources, release]
depends_on: [ADR-0008, ADR-0009]
---

# Factory ADR-0026 — Account for every file the method needs at runtime

[Proposed](README.md)

## Context

Selecting the entry document alone can leave a skill without its scripts, checks, images or kit.
A model might then perform the work by hand and report a misleading success.

## Decision

Read the evidence in `coverage.json` during intake. It identifies files outside the selection
and references to them. Complete the selection and prepare the evidence again. The model decides
what the method uses. Python resolves paths, checks declarations and copies files.

| Declaration | Meaning |
| --- | --- |
| `selected_paths` | Pinned files used during intake, including every dependency the method needs in the release. |
| `excluded_paths` | Files outside the selection. A selected file cannot also be excluded. |
| `omissions` | Named but unselected paths with the reason they can stay out. |
| `intake_only_paths` | Selected files reviewed at intake that runtime can omit. Remove runtime references to them as well. |
| `media_paths` | Selected binary assets whose usage and rights were reviewed. Record required credits in [`notice_paths`](ADR-0038-multi-section-license-files.md). |

Allow incomplete selections during preparation so the author can see the gaps. The source check
and build refuse unresolved references found by the coverage check. Apply regular-file, path,
license and exclusion rules to media. Keep text checks for decodable content.

## Consequences

A declared omission cannot excuse a missing runtime dependency. Dynamic paths and indirect
dependencies still need review against the pinned source. Keep a required original available to
the active method. In combined packages the factory renames an absorbed `SKILL.md` to
`SKILL.source.md` to prevent duplicate discovery. This applies only to the derived distribution.

[Coverage cases](../../tests/test_coverage_gate.py) · [Media cases](../../tests/test_media_paths_gate.py)
