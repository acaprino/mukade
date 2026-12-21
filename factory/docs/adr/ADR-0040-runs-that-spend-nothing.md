---
adr_id: ADR-0040
version: 1
title: "Separate offline rebuilds from changes that require fresh intake"
status: Proposed
author: Claude Code
created_from_task: antigravity-install-of-an-old-project
proposed_on: 2026-11-29
accepted_on: null
scope:
  paths:
    - mukade/repin.py
    - mukade/project_work.py
    - mukade/sources.py
    - mukade/release.py
  domains: [projects, sources, rebuild]
depends_on: [ADR-0009, ADR-0026, ADR-0038]
---

# Factory ADR-0040 — Separate offline rebuilds from changes that require fresh intake

[Proposed](README.md)

## Context

An older build can lack an adapter that today's exporter supports. Meanwhile an upstream repository
may have advanced. Forcing a new model run for either event would charge for work whose meaning
may already have been reviewed.

## Decision

| Request | Evidence needed | Result |
| --- | --- | --- |
| Rebuild the same package | Verified project with its pinned `inputs/` and existing decisions | Rebuild offline using `project commit --packaged-inputs`. Preserve custom runtime sources and refresh generated artifacts. |
| Move a pin mechanically | Identical selected files and licensing evidence, no new unreviewed files outside exclusions and no server review tied to that source commit | Update the pin and its provenance references. Preserve unrelated text and line endings. |
| Change what the model read | A changed, added or missing selected file, new material outside exclusions, or a commit-bound server review | Report the differences. Return to intake and review before accepting the new version. |

A `static` pin always requires an explicit destination commit. Check inputs before an authoring
run can incur charges. A multi-source update may require review even when some moves are mechanical.

## Consequences

A rebuild can change the exported distribution and version while keeping the package decisions.
Compare generated artifacts before distribution. Offline verification establishes consistency
with the archive alone. It says nothing about newer upstream content. Extraction simply copies an
[existing build](ADR-0028-desktop-projects-and-sync.md#export-one-host).

[Repin comparison](../../mukade/repin.py) · [Repin cases](../../tests/test_repin.py)
