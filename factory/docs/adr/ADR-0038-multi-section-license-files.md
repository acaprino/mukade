---
adr_id: ADR-0038
version: 1
title: "Check license scope and carry upstream notices"
status: Proposed
author: JanuraCode
created_from_task: multi-section-license-files
proposed_on: 2026-11-28
accepted_on: null
scope:
  paths:
    - mukade/sources.py
    - mukade/release.py
    - mukade/project.py
  domains: [licensing, sources, release]
depends_on: [ADR-0009]
---

# Factory ADR-0038 — Check license scope and carry upstream notices

[Proposed](README.md)

## Context

A repository can license individual folders, combine several licenses in one file or distribute
third-party code in a bundle. A root license label cannot establish which terms cover a selection.

## Decision

Read the pinned tree, package metadata and terms covering the selected files. Distinguish a
verified declaration from absence of a declaration.

- **Declared terms.** Verify the complete approved MIT or Apache-2.0 text. Use root `LICENSE`
  unless a plain `license_path` names a file covering its own folder. Refuse paths outside that
  scope, deeper licenses requiring review and conflicting SPDX headers. The Apache appendix can
  carry a filled copyright line without changing the terms.
- **Several sections.** `license_section` requires nonempty `start`, `end` and `reason`. Require a
  unique start and a unique following end. Check the inclusive section against the same template.
  Record why it covers the selected paths. Preserve the full original license in `LICENSES/`.
- **Undeclared terms.** Record `NOASSERTION` only after checking for license evidence. Absence grants
  no redistribution rights. A declared, unreadable or unsupported license requires review and
  cannot use this path.
- **Notices.** Carry the adjacent `NOTICE` and extract applicable copyright notices from the MIT
  header or Apache appendix. Each `notice_paths` entry names a distinct selected file that ships.
  Point to it in `NOTICE.md`. Do not infer third-party attribution from a filename.

## Consequences

A template match establishes the text. The author still has to verify applicability, redistribution
rights, media credits and the contents of bundled dependencies. A new pin can change any of these.

[License sections](../../tests/test_license_section_gate.py) · [Undeclared terms](../../tests/test_undeclared_license.py) ·
[Third-party notices](../../tests/test_notice_paths_gate.py)
