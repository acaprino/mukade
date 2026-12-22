---
adr_id: ADR-0016
version: 2
title: "Declare how a combined package reaches each host"
status: Proposed
author: Alfio Caprino
created_from_task: delivery-form-and-self-registration
proposed_on: 2026-11-12
proposed_at_sha: e5932ed
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - mukade/delivery.py
    - mukade/commands.py
    - mukade/adapters.py
    - mukade/native_policy.py
    - mukade/antigravity_adapter.py
    - prompts/delivery.md
  domains: [delivery, adapters, multi-host]
depends_on: [ADR-0008, ADR-0017]
---

# Factory ADR-0016 — Declare how a combined package reaches each host

[Proposed](README.md)

## Context

A source can supply a procedure, a permanent rule, a user command and an event hook at once.
Making every part a model-selected skill loses permanent rules. Making everything permanent
would apply specialist instructions on unrelated turns.

## Decision

The model records the source, content, form, targets and reason for each delivery decision
in `delivery.json`. Validate coverage and references before generating host files.

| Form | Delivery |
| --- | --- |
| `capability` | Reach the method through [package discovery](ADR-0014-discovery-entries.md). |
| `always-on` | Use the host's session channel. Allow 6,000 characters for each contributing source, counting owner instructions together. A policy-only package may have an empty capability catalog. |
| `hook` | Wire only a declared active hook for a supported host. Use literal argument vectors and reject unsafe launchers. Capability metadata alone registers nothing. |
| `command` | Declare the name, task, description, capabilities and reason. Keep the command for explicit user invocation. |
| `mcp-server` or `package-tool` | Follow the [server review](ADR-0033-package-mcp-server.md) and host-specific registration. |
| `dropped` | Retain the reason and source evidence. Review the original before concluding that another capability already covers it. |

## Host boundaries

Generated commands have native forms on Claude Code, Codex, VS Code Copilot, Pi, OpenCode and
DeepSeek. Hermes and Antigravity omit them. State the actual invocation or limitation in
`INSTALL.md`. A [profile shortcut](../../../docs/adr/ADR-0010-native-plugin-orchestration.md)
has a different scope.

Declared source command hooks are supported on Claude Code, Codex and Antigravity. Use a channel
that preserves the entire policy. For example, Antigravity uses a session hook above its
24,000-byte rule limit. A host may require additional trust or a new session. Copying skills alone
can omit native registrations.

## Consequences

Preparation and packaging install nothing. At execution the host checks authorization, tools
and actual dependencies for the task. When an allowed dependency is missing, identify its official
source, prefer project or user scope, install and verify it. A failure or refusal blocks the affected
work. Preserve the source's requirements and leave host permission checks in force.

[Delivery protocol](../../prompts/delivery.md) · [Command forms](../../mukade/commands.py) ·
[Adapter declarations](../../mukade/delivery.py)
