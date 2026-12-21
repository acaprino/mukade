---
adr_id: ADR-0010
version: 1
title: "Configure native workflows by profile, goal and ordered skills"
status: Proposed
author: Alfio Caprino
created_from_task: native-plugin-orchestration
proposed_on: 2026-12-21
proposed_at_sha: 2c2afb00684129de26d8edd5f836e1b85540c5a6
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - crates/plugin-registry/src/service/orchestration.rs
    - crates/plugin-core/src/management.rs
    - apps/desktop/src/plugins/pages/sync/NativeWorkflows.tsx
    - apps/desktop/src/plugins/pages/sync/WorkflowList.tsx
    - apps/desktop/src/plugins/pages/sync/workflows.ts
    - apps/desktop/src/plugins/pages/Projects.tsx
  domains: [plugin-orchestration, session-instructions]
depends_on: []
---

# ADR-0010 — Configure native workflows by profile, goal and ordered skills

[Proposed](README.md)

## Context

“Customers get lost before they can pay” may require a review followed by a redesign. “Explain this
receipt” should skip both. The useful questions are which goal fits, which skills are available on
this profile, and in what order the harness should invoke them.

## Decision

Use an enabled harness profile as the unit of configuration. The [list](../../apps/desktop/src/plugins/pages/sync/WorkflowList.tsx)
keeps saved goals in order and identifies active goals by the IDs the registry resolves.
Keep paused goals visible with a reason. Filter by status and search across goals, exclusions,
shortcuts and skills. List session rules separately. Reading the list requires no AI call or write.

Selecting a row opens the [editor](../../apps/desktop/src/plugins/pages/sync/NativeWorkflows.tsx)
on that goal. Each goal has an exclusion, an optional shortcut and 1–25 distinct ordered
steps. Reference each skill by the host's plugin identity and relative skill name. A profile can
use installed skills without a project, intake, generated plugin or new server. Prefer a single
goal for a single-purpose skill. For a broad plugin, 3–15 distinct outcomes are a starting point.
The user keeps the original installation, permissions and update channel.

| Contribution | Authority |
| --- | --- |
| Goal and steps | The host model judges meaning, context, exclusions and follow-ups. A shortcut selects a goal without registering a slash command. |
| Session rule | The user reviews the complete, self-contained body. It can apply with zero goals. A rule cannot double as a step. |
| Explicit-only skill or command | The user invokes it through the original host. Exclude it from both steps and rules. |
| Event hook | The host owns execution. The inventory may describe events without replaying commands. |

**Review.** Only active, discoverable entries qualify. Treat descriptions as data for editable
suggestions. Optional AI drafting sends the reviewed request, existing routes and eligible keys
and descriptions in one temporary Ask with tools disabled. Exclude policy bodies, manual commands
and hook implementations. Consent to send covers only that call. Validate the draft and show
changed steps and already supplied policies. Bind approval to the revision, target, routes,
skill digests and effective preview. Recompute before saving. Store references and digests.
A missing, disabled or changed skill pauses the affected goal at resolution. Explain the affected
step and require review before reactivation. Leave other goals usable.

**Delivery.** For personal bindings, Sync reconciles one managed Codex `AGENTS.md` section while
preserving personal text. Recheck inputs before Apply and start a fresh session after syncing.
Other hosts may call `session_start` from a compatible hook. An optional `post_tool_use` after skill
loading returns only revalidated policies. Compact unambiguous skill names if necessary and reject
instructions that still exceed the 24 KiB limit. [Collection-owned goals](ADR-0011-native-project-sync.md)
travel in the project's plugin.

## Why the profile editor uses a sequence

The [registry](../../crates/plugin-registry/src/service/orchestration.rs) builds ordering constraints
only for the goals selected together. Given `Review → Redesign` and `Review → Test`, `dispatch`
returns Review once, before both dependent steps. Selecting `A → B` together with `B → A` fails.
A permanent graph of all goals could suggest that even unrelated or excluded goals run together.
Use the goal, its exclusion, ordered skills and any reason for suspension as the primary view.

A request without a shortcut first returns `selection_required`. Bind the model's decision to the
task and current context digest. Accept available IDs, `no_match` or `needs_clarification`. Return
full skill keys in a stable topological order. The harness checks permissions, invokes skills and
stops on failure. A request for advice alone grants no permission to edit. A [package graph](../../factory/docs/adr/ADR-0028-desktop-projects-and-sync.md)
describes the combined build. It cannot establish the active steps of a profile.

## Compatibility

This decision replaces factory records 0019, 0037, 0042 and 0045 for native workflows. Keep existing
package coordinators, discovery names, command restrictions, replacement metadata, old markers and
session policies readable. Reviewed native routes take precedence for overlapping work. Exclude their
originals from packaged replacement bans in the managed prompt. Clearing bindings removes the
corresponding instructions on sync and leaves installations in place.

[Desktop guide](../usage/projects.md) · [API examples](../usage/plugin-cli.md#native-workflows) ·
[Registry cases](../../crates/plugin-registry/tests/orchestration.rs)
