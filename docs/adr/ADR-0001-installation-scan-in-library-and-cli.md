---
adr_id: ADR-0001
version: 1
title: "Recognize session stores in the library"
status: Accepted
author: Alfio Caprino
created_from_task: brainstorm-installation-scan
proposed_on: 2026-10-31
proposed_at_sha: e1146a4dca385f7e6a9fe1c3f8eea348c47b91f7
accepted_on: 2026-10-31
accepted_at_sha: 206932d8ac629f34b7c6e73822617d718903b23c
scope:
  paths:
    - src/detect.rs
    - src/detect/**
    - src/serve/locations.rs
    - src/serve/inventory.rs
    - src/cli.rs
  domains: [installation-discovery]
depends_on: []
---

# ADR-0001 — Recognize session stores in the library

[Accepted](README.md)

## Context

A portable OpenCode installation may keep its database several directories below the folder a user selects.
A single folder can also contain evidence of several harnesses. A client that looks for a particular folder
name will miss the first case and can pick the wrong harness in the second.

## Decision

Keep recognition in [`mukade::detect`](../../src/detect.rs). Each harness supplies a store layout.
Use `detect_store` for one location, `scan_installations` to walk a tree and `locate_installation` when
a command needs one installation. Return the evidence for every candidate. An explicit harness choice
takes precedence over inference.

The CLI and [desktop service](../../src/serve/locations.rs) use the same rules. A scanned location keeps
its store and the executable found alongside it. Empty directories alone establish no match.

## Consequences

Finding a store says where sessions may live. A missing executable can still prevent a launch.
[Vago](ADR-0013-desktop-and-command-boundaries.md) separately inventories programs, shared profiles
and maintenance receipts. Its inventory cannot establish whether a particular transcript is readable.

See [finding sessions](../usage/finding-sessions.md) and the [scan implementation](../../src/detect/scan.rs).
