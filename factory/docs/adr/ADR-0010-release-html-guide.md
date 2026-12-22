---
adr_id: ADR-0010
version: 1
title: "Generate an offline guide from the released catalog"
status: Proposed
author: Alfio Caprino
created_from_task: release-html-guide
proposed_on: 2026-11-10
proposed_at_sha: 77b7a76584d996ca3a54b4ee12e4482f0c2842eb
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - mukade/guide.py
    - mukade/guide.html
    - mukade/vendor/cytoscape/**
    - mukade/release.py
  domains: [release, documentation]
depends_on: [ADR-0003, ADR-0012]
---

# Factory ADR-0010 — Generate an offline guide from the released catalog

[Proposed](README.md)

## Context

A package author needs to inspect possible prerequisites and alternatives before installation.
A screenshot of a previous build can misrepresent what this version will do.

## Decision

Generate a self-contained `GUIDE.html` from the validated release data. Include it with the
release and standalone skill distributions. Embed the pinned Cytoscape.js bundle and license.
Keep the reference catalog readable without JavaScript. Regenerate on every build and fail the
release if generation fails.

The graph depicts declared package relationships. Keep details available on demand, including
intents, exclusions, constraints, tools, checks, conflicts and source pins. Expose data flow for
a chosen path or intent. Render only authored examples from `guide-examples.json` after runtime
validation and prerequisite expansion. Show declared credential variable names and their purpose
in rank order without embedding secret values.

## Consequences

The guide can explain a combined release offline. It has no access to the profile's live inventory,
session rules or installed skill digests. The [desktop project view](ADR-0028-desktop-projects-and-sync.md)
uses the same catalog data with its own renderer. For effective native workflows use the
[profile editor](../../../docs/usage/projects.md#configure-a-profile-manually).

[Guide generator](../../mukade/guide.py) · [Release guide cases](../../tests/test_release_guide.py)
