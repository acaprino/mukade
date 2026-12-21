---
adr_id: ADR-0001
version: 1
title: "Build a combined package from a separate factory"
status: Accepted
author: Alfio Caprino
created_from_task: brainstorm-muro
proposed_on: 2026-11-03
proposed_at_sha: null
accepted_on: 2026-11-09
accepted_at_sha: fcfefea846fca0286cb278a5ca003f14a6a053e5
scope:
  paths:
    - mukade/factory.py
    - mukade/core.py
    - mukade/release.py
    - mukade/adapters.py
    - prompts/**
  domains: [factory, release, multi-host]
depends_on: []
---

# Factory ADR-0001 — Build a combined package from a separate factory

[Accepted](README.md)

## Context

A team may want a single distribution whose capabilities share terminology, output ownership
and a runtime across hosts. A portable set of original plugins has a different installation
contract. Both can travel in a [project archive](ADR-0028-desktop-projects-and-sync.md).

## Decision

Keep the factory generic. A combined package supplies its own `sources.json`, capability files,
`ROUTER.md`, decisions and examples. Curated inputs go through [intake](ADR-0008-llm-owned-intake-and-unification.md)
and harmonization. The build validates the catalog and generates the runtime, notices, guide
and host adapters. Host-specific registration belongs in adapters. Package-specific knowledge
belongs with the package.

Use `plugin.name` for display, `plugin.slug` for stable project and distribution identity and
`plugin.command` for the skill the user invokes. Validate names and collisions before building.
Discovery entries can lead to one coordinator. A policy-only package can omit skills entirely.
See [delivery forms](ADR-0016-delivery-form-and-self-registering-releases.md).

## Consequences

Regenerate releases from inputs and decisions. Keep package overrides with the package, including
a compatible custom runtime or classification prompt. The factory repository carries test fixtures.
A project's store owns the actual package and its release history.

The decision accepted on 2026-11-09 established the factory and coordinated product. Subsequent records
cover current [selection](ADR-0003-ai-owned-intent-classification.md) and
[license handling](ADR-0038-multi-section-license-files.md). For installed originals, use
[Mukade ADR-0010](../../../docs/adr/ADR-0010-native-plugin-orchestration.md).
