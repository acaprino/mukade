---
adr_id: ADR-0010
version: 1
title: Mukade routes user goals to installed native plugins per profile
status: Proposed
author: Alfio Caprino
scope:
  paths:
    - crates/plugin-registry/src/service/orchestration.rs
    - crates/plugin-registry/src/service.rs
    - crates/plugin-registry/src/fleet.rs
    - crates/plugin-core/src/management.rs
    - apps/desktop/src/plugins/pages/sync/NativeWorkflows.tsx
    - apps/desktop/src/plugins/pages/Projects.tsx
  modules:
    - "mukade_plugin_registry::service"
  domains:
    - plugin-orchestration
    - session-instructions
governs_symbols:
depends_on:
created_from_task: native-plugin-orchestration
proposed_on: 2026-12-21
proposed_at_sha: 2c2afb00684129de26d8edd5f836e1b85540c5a6
accepted_on: null
accepted_at_sha: null
last_verified_sha: null
retired_on: null
retired_reason: null
supersedes:
superseded_by: null
changes:
---

# ADR-0010 — Mukade routes user goals to installed native plugins per profile

<!-- adr-header:start -->
Version 1 · Proposed 2026-12-21 by Alfio Caprino · awaiting acceptance
<!-- adr-header:end -->

## Context

A person who asks for a clearer checkout should not have to know which design skills exist, which overlap or which one runs first. Packaging several plugins together can hide a native command or turn a permanent instruction into an action that nobody calls. Requiring every related plugin on every turn also repeats work.

## Decision

Use the enabled harness profile as the unit of configuration. Read the installed inventory and refer to a skill by the host's plugin identity and its relative skill name. The user keeps the original installation, name, permissions and update channel. Configuring a workflow requires no intake, generated plugin, adapter, marketplace, new server or archive.

| What the plugin contributes | Who decides when it applies |
| --- | --- |
| Session instructions, for example `i-have-adhd` | The user approves the text once. The harness receives it at session start, even with zero goals. |
| Event hooks | The host runs its registered events. Mukade can display declared events. It never replays their commands. |
| Native commands or skills reserved for explicit use | The user invokes the original command. These entries cannot become automatic steps or permanent instructions. |
| Skills available to the model | The harness chooses by the meaning of the request and its context. One goal may call several skills in order across plugins. |

A goal describes an outcome or symptom in the user's language. It can name an exclusion and an optional shortcut. For a broad plugin, aim for three to fifteen distinct outcomes supported by its capabilities. A single-purpose skill can have one. No quota forces a policy or hook into a workflow. Descriptions provide editable starting points. The optional desktop draft uses the existing ephemeral Ask operation, with tools disabled and one explicit consent for the exact text. It sends eligible skill keys and descriptions, the current routes and the user's request. It excludes policy bodies, manual commands and hook implementations. The registry validates the returned additions. Approving a provider call does not approve any binding.

For example, “I keep getting lost before I can pay” can select a checkout review followed by a flow redesign. A request to explain an existing receipt is excluded. Ask for clarification if the difference matters. Reassess follow-ups, carry verified results forward, respect approval boundaries and stop if a prerequisite fails. A request for advice alone grants no permission to edit.

## Execution and trust

1. Read the live catalog for the chosen profile. Only active, discoverable native entries are eligible. Plugin descriptions are data. Promoting a skill's body to session instructions requires explicit review.
2. Preview the actual native instructions. Bind approval to the registry revision, target, routes and digests of referenced skills. Re-read before saving and verify the referenced files again between Check and Apply. Show changed instructions and the full text of policies already supplied by this profile. Keep the references and digests in the profile. Never persist an imported plugin or a second copy of its body in the registry.
3. For Codex, Check and Apply reconcile one managed section of `AGENTS.md` and preserve personal text. Other hosts can consume `session_start` through a compatible SessionStart hook configured by the operator. When loading a skill can displace session rules, the operator can also connect `post_tool_use` to a compatible PostToolUse hook scoped to skill loading. It checks the approved policies against the current inventory again and returns only their unchanged text. The model remains responsible for following it. Do not register an unsupported hook or promise that a static prompt observes disk changes in real time.
4. The host model selects the smallest suitable set by meaning, including negative examples and follow-ups. A caller using `dispatch` submits its selection bound to the task and current catalog, asks for clarification or returns no match. A known shortcut selects one workflow directly. Shared steps run once in dependency order. Reject conflicts, unknown ids and stale decisions.
5. The harness owns invocation and consent. The registry returns instructions or ordered references and never executes arbitrary command text. A missing, disabled or changed skill pauses its whole workflow at the next resolution. Unaffected goals remain available. Review changed bindings before reactivation.

## Compatibility

This decision retires factory records 0019, 0037, 0042 and 0045. Their historical texts remain in Git. These are the constraints for existing packages.

- Continue reading existing `.mp` archives, pinned inputs, discovery names, replacement metadata, command restrictions and session policies. Preserve the package tools and old CLI entry points. Opening or syncing an archive must not rewrite its sources.
- A legacy package keeps its coordinator and existing delivery behavior. Keep the old instruction markers readable, preserve personal text and retain the legacy host adapters for existing distributions. A reviewed native workflow takes precedence for its own steps. Exclude its selected originals from packaged replacement bans in the managed Codex prompt.
- Existing profiles without a workflow retain their behavior. Removing all bindings removes only the native instructions at the next sync. Never remove an installed plugin as a side effect of editing a workflow.

## Consequences

The UI can offer an outcome without asking for twenty plugin names. Accuracy still depends on the host model and the specificity of each goal. Prompt space is finite. An oversized set is refused for editing, never silently truncated at delivery. Native policy bodies must be self-contained. A static Codex session needs a new sync and a new session to see changes. A host without a compatible hook can still ask for a decision through the CLI.

See the [desktop guide](../usage/projects.md) and [request examples](../usage/plugin-cli.md#native-workflows).
