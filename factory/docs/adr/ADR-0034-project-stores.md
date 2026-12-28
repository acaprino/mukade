---
adr_id: ADR-0034
version: 1
title: "Publish the release carried by one project archive"
status: Proposed
author: Claude Code
created_from_task: project-store
proposed_on: 2026-11-25
accepted_on: null
scope:
  paths:
    - mukade/project_release.py
    - mukade/project_store.py
    - mukade/store_lab.py
    - ../.github/workflows/project-store.yml
    - ../.github/scripts/project_store.py
  domains: [projects, distribution, verification]
depends_on: [ADR-0028]
---

# Factory ADR-0034 — Publish the release carried by one project archive

[Proposed](README.md)

## Context

A plugin store must serve installable files, while its author edits one portable project.
A second editable package tree would make it unclear which inputs and decisions produced the
uploaded plugin. A later build can also differ from the build that the author reviewed.

## Decision

Use `<slug>.mp` at the root of the store as the project's only editable source. Generate
`<slug>/`, the Claude Code and Codex marketplaces and `releases/<tag>.md` from it. Keep the
store's own tests, README and license independent. `mukade factory project release` uses the
user's Git credentials. A dry run pushes nothing. `--init` can add the caller.

Pin the store's caller to [Mukade's reusable workflow](../../../.github/workflows/project-store.yml).
Use the same revision for `uses` and any explicit `mukade_ref`. Continue reading `muro_ref` in
older callers. Serialize releases per branch.

| Stage | Responsibility |
| --- | --- |
| Read-only gate | Verify the archive, identity, repository, branch, version, tag and carried release. For a new release, build separately from upstream pins or explicitly selected packaged inputs. Compare the builds and run any store tests. |
| Store lab | Exercise the carried release on every attempt, including retries. Run trusted project launchers with read-only repository permissions. Keep the report with the run. |
| Publish | Recheck the branch. Copy the carried release, generate the marketplaces and notes, push the generated commit and tag together, or only the tag when a pull request already brought the same files, then attach the archive, plugin ZIP and SHA-256 files. Keep build and test execution outside this write job. |

## Consequences

A version identifies one archive. If its release already contains the same digest, run the lab
and leave the release alone. If the matching tag exists but the release lacks its archive,
finish only when the tagged file proves the same identity. Refuse different bytes for the same
version, a moved branch or an unrelated destination tree. Never move a published tag.

The separate build tests reproducibility. Users receive the reviewed bytes inside the archive.
[Offline checks](ADR-0047-context-evaluations.md) cannot establish live model behavior.

[Store setup and retry rules](../project-store.md) · [Release command](../../mukade/project_release.py)
