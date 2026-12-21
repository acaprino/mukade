---
adr_id: ADR-0013
version: 1
title: "Route desktop and CLI operations to their owning programs"
status: Proposed
author: Codex
proposed_on: 2026-12-21
proposed_at_sha: da9a3364ee2f5169f04e7e2c20011b1fa0adb786
accepted_on: null
scope:
  paths:
    - src/cli.rs
    - apps/desktop/src-tauri/src/cli.rs
    - apps/desktop/src/**
    - crates/mukade-chat/**
    - crates/vago/**
    - crates/vago-core/**
    - crates/plugin-cli/**
    - crates/plugin-core/**
    - factory/scripts/desktop_resources.py
    - factory/scripts/desktop_tools.py
    - .github/release.json
  domains: [desktop, command-line, dependency-policy]
depends_on: []
---

# ADR-0013 — Route desktop and CLI operations to their owning programs

[Proposed](README.md)

## Context

The former standalone registry and installation manager now ship with Mukade. Embedding every
service in the session reader would also bring in its provider, packaging and maintenance
dependencies. Separate desktop implementations of those services would duplicate access rules.

## Decision

Compose the React desktop from Sigrid's shell and components. Tauri owns native dialogs and
[process routing](../../apps/desktop/src-tauri/src/cli.rs). Keep application rules in the same
Rust services used by the command line.

| Released program | Boundary |
| --- | --- |
| `mukade` | Session read, transfer, local Ask and models. `mukade serve` handles the core JSON Lines requests. |
| `mukade-chat` | Rooms, endpoints and remote Ask and models. The release CLI forwards these commands. Chat requests from the desktop use `mukade-chat --serve`. |
| `vago` | Program and profile inventory, maintenance plans and receipts. Keep the versioned JSON contracts and portable marker compatible with existing readers. |
| `mukade-plugin-cli` | Plugin management and synthesis. `mukade plugins` and `mukade factory` forward here in every build. The desktop sends `plugins` requests to `mukade-plugin-cli --serve`. |

The [plugin core](../../crates/plugin-core/src/lib.rs) connects the registry and factory. Keep it
out of the main binary. The default development build can include chat and remote features.
The [release build](../../.github/release.json) disables default features on `mukade`.
Vago and plugin writers coordinate through the shared maintenance lock.

Ship the [private Python runtime and factory](../../factory/scripts/desktop_resources.py) with
the [Git and curl tools](../../factory/scripts/desktop_tools.py) on Windows. Verify the pinned
archives before staging them. Keep user projects, [registry data](ADR-0014-plugin-sync-and-recovery.md)
and harness profiles separate from those release resources.

## Consequences

Distribute sibling executables together. Keep `muro` as a compatibility alias and preserve the
management and synthesis subsets of `mukade-plugins` and `mukade-synthesis`. Existing archives and
registries stay readable. A missing sibling is a deployment error. Never choose an unrelated
executable from the shell search path to handle the request.

[Architecture](../architecture.md) · [Forwarding tests](../../tests/forward.rs) ·
[Vago design](../vago/superpowers/specs/2026-12-08-harness-app-design.md)
