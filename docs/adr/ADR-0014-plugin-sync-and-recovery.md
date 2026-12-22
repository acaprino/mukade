---
adr_id: ADR-0014
version: 1
title: "Review plugin changes against the current profile and recover interrupted writes"
status: Proposed
author: Codex
proposed_on: 2026-12-21
proposed_at_sha: da9a3364ee2f5169f04e7e2c20011b1fa0adb786
accepted_on: null
scope:
  paths:
    - crates/plugin-registry/src/service.rs
    - crates/plugin-registry/src/storage.rs
    - crates/plugin-registry/src/native.rs
    - crates/plugin-registry/src/watch.rs
    - crates/plugin-registry/src/fleet.rs
    - crates/plugin-registry/src/service/migration.rs
  domains: [plugin-management, sync, recovery]
depends_on: [ADR-0013]
---

# ADR-0014 — Review plugin changes against the current profile and recover interrupted writes

[Proposed](README.md)

## Context

A registry row expresses what a profile should receive. The harness can already contain an
independent copy, a protected default or a partially replaced installation. Inferring ownership
from a matching name would put unrelated files at risk.

## Decision

[Plugin Management](../../crates/plugin-registry/src/service.rs) owns the registry, observed inventory,
plans and verified receipts. Serialize writers, replace the registry as a whole and require the current
revision for edits. Keep adoption of an existing copy explicit.

A profile identifies a harness, executable and configuration folder. Changing the harness or
folder requires a fresh inventory. A source may follow stable releases, the latest commit or a
pin. Keep a selected marketplace entry distinct from its neighbors. An AI adaptation requires
a separate request and becomes stale if the reviewed source or owner instructions change.

1. **Check** resolves selected sources and builds, reads the target inventory and reports blockers,
   overlap warnings and proposed operations. A saved status is an observation at a point in time.
2. **Apply** takes a saved plan ID. Recheck the revision, relevant files, instructions and inventory.
   On drift, plan again. Confirm the exact counts of removals and protected replacements or skip
   them. Ready operations may proceed independently when allowed. Defer cleanup on blocked targets.
3. **Recover** interrupted writes from the journal and previous verified receipt. Verify installed
   content before replacing a receipt. Report applied changes, deferrals and failures per target.
   A partial failure must remain visible on the next check.

Automatic sync starts off. Keep an open review isolated from background changes. Separate
uninstalling an existing plugin from clearing a stale registration whose files are gone.
Protect host defaults such as Codex `INSTALLED_BY_DEFAULT` entries.

| Removal policy | Scope |
| --- | --- |
| `keep` | Default. Leave unlisted copies installed. |
| `remove` | Require review of the proposed removals. |
| `immediate` | Permit automatic cleanup on a successful full sync for the profiles included in the opt-in. |

New profiles need their own consent. Local file checks and
[opening a collection](ADR-0011-native-project-sync.md) do not authorize cleanup. The one copy an
explicit open replaces is the collection's own single package. A full
`sync_now` can run even when scheduled checks are off.

## Consequences

Deselecting a profile or forgetting a project can leave installed files behind. Editing a workflow
never authorizes an uninstall. Registry import previews changes, starts imported profiles disabled
and leaves ownership receipts and removal permissions behind. A later plan may require adoption.

Combined packages may share generated session instructions and fold discovery entries in staged
copies. Preserve original archives, cached builds and personal text outside managed markers.
Keep [native bindings](ADR-0010-native-plugin-orchestration.md#compatibility) independent.

[Sync settings](../usage/plugins.md) · [Reconciliation cases](../../crates/plugin-registry/tests/reconciliation.rs) ·
[Migration cases](../../crates/plugin-registry/tests/migration.rs)
