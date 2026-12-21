---
adr_id: ADR-0005
version: 1
title: "Hand off local work when a hosted chat has no transcript"
status: Proposed
author: Alfio Caprino
created_from_task: hosted-chats-phase1
proposed_on: 2026-11-21
proposed_at_sha: dea4c2ae61589b775728af179f8b4af1c80bc4a2
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - src/reader/codex_hosted.rs
    - src/reader/codex.rs
    - src/work.rs
    - src/handoff.rs
    - src/catalog.rs
    - catalog/harnesses.json
    - src/serve/actions.rs
  domains: [hosted-chats, work-on-disk, session-handoff]
depends_on: [ADR-0002, ADR-0004]
---

# ADR-0005 — Hand off local work when a hosted chat has no transcript

[Proposed](README.md)

## Context

The Codex app can list a conversation hosted by ChatGPT while only its title, project and working
folder exist on this computer. A user can still continue the work if the folder contains a checkout.

## Decision

The [Codex reader](../../src/reader/codex_hosted.rs) joins the local ChatGPT catalog in
`sqlite/codex.db` to project roots in the newest `state_<n>.sqlite`. Open both read-only, check the
required columns and include hosted rows with a local root. Local threads take precedence on an ID
collision. An unavailable or incompatible catalog leaves the ordinary listing usable.

Mark the conversation unreadable and explain why. Fetch no chat text and use no account credentials.
Treat any future owner-supplied export as a separate input.

- [`work`](../../src/work.rs) inspects local branches, worktrees, upstream tracking and pending
  changes with bounded Git commands. It disables optional locks and filesystem monitoring and never
  fetches. Remote comparisons reflect the last fetch.
- [`handoff`](../../src/handoff.rs) writes a continuation note in Mukade data and prepares the
  first prompt for a fresh session. Offer only destinations with `interactive_start` in the catalog.

## Consequences

A user can hand off a folder even when `dump` and `hop` cannot read the conversation. The receiving
agent sees local evidence and the reason history is unavailable. Git filters configured by a
repository can still run during status inspection. Use trusted folders.

See [work and handoff](../usage/work-and-handoff.md) and the
[hosted chat run](../verification/2026-11-21-hosted-chats-live.md).
