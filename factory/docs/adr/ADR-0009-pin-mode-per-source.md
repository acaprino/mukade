---
adr_id: ADR-0009
version: 1
title: "Pin each source to a reviewed Git revision"
status: Proposed
author: Alfio Caprino
created_from_task: pin-mode-per-source
proposed_on: 2026-11-10
proposed_at_sha: 2e0fa680e6efd66d29d2d088294d39baf7fcc761
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - mukade/sources.py
    - mukade/baseline.py
    - mukade/repin.py
    - mukade/scaffold.py
  domains: [sources, provenance]
depends_on: [ADR-0001]
---

# Factory ADR-0009 — Pin each source to a reviewed Git revision

[Proposed](README.md)

## Context

A branch can move, a tag can be reassigned and a repository may have no release. Reproducing a
package requires knowing exactly what the model read and which upstream change warrants review.

## Decision

Each source in `sources.json` names one local Git repository or remote URL, a full commit and
a pin mode. Read Git objects at that commit. The current working tree can differ.

| Mode | Selection | What `baseline` reports |
| --- | --- | --- |
| `release` | Prefer a published stable release. Require its tag to resolve to the pinned commit. | A newer comparable stable tag, a missing tag or a tag that moved. |
| `static` | Hold the reviewed commit when no suitable release exists. Name the full new commit to move it. | Frozen, with upstream information when available. |
| `head` | Follow every upstream commit only when requested. A moved HEAD invalidates the online check. | Whether the pinned commit is still current. |

## Consequences

`baseline` observes drift without rewriting the manifest. An unreachable upstream cannot establish
that a moving pin is current. Changing a pin can invalidate source evidence, delivery and tool
reviews. [Mechanical updates](ADR-0040-runs-that-spend-nothing.md) require unchanged evidence.
A verified archive can support offline work without claiming its commits are still current upstream.

[Source validation](../../mukade/sources.py) · [Pin tests](../../tests/test_pin_modes.py)
