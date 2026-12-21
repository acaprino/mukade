---
adr_id: ADR-0020
version: 1
title: "Document each package from its upstream documentation"
status: Proposed
author: Alfio Caprino
created_from_task: official-package-documentation
proposed_on: 2026-11-14
proposed_at_sha: 271bd6f
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - mukade/guide.py
    - mukade/release.py
  domains: [documentation, release]
depends_on: [ADR-0010, ADR-0017]
---

# Factory ADR-0020 — Document each package from its upstream documentation

[Proposed](README.md)

## Context

An interactive catalog explains relationships and an installation guide explains setup.
Someone evaluating a plugin also needs a concise account of what it does and what happens
automatically after installation.

## Decision deferred

The owner approved the design on 2026-11-14 and explicitly deferred implementation.
This proposal remains outside the current release requirements.

The design calls for an English README in a consistent format and one page per discovery entry.
Start with each source's official documentation at a reviewed revision. Have the host model
explain the package's purpose, structure, use cases, instructions and examples. Fill in factual
details such as versions, available commands, registered hooks and installation instructions
from the actual package. Explain any missing source documentation or changed scope.

## Consequences

The proposal would add maintenance work whenever sources or delivery change. Until implemented,
use the generated [offline guide](ADR-0010-release-html-guide.md) and host `INSTALL.md` files.
No new command, manifest field or release prerequisite follows from this proposal.

[Original deferred design](https://github.com/acaprino/mukade/blob/da9a3364ee2f5169f04e7e2c20011b1fa0adb786/factory/docs/adr/ADR-0020-official-package-documentation.md)
