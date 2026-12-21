# Mukade architecture decisions

[Architecture](../architecture.md) · [Factory decisions](../../factory/docs/adr/README.md) · [Verification records](../verification/)

Start with the behavior you are changing.
**Accepted** refers to the original decision and its agreed amendments. **Proposed** means the
wording still awaits approval, even where the feature ships. This revision preserves approval
history without granting new approvals.

## Plugins and workflows

| Question | Decision | Status |
| --- | --- | --- |
| Which installed skills should a profile use for this goal? | [0010 · Goals, rules, ordered steps and dispatch](ADR-0010-native-plugin-orchestration.md) | Proposed |
| What does opening a trusted collection install? | [0011 · Enrollment, profile choices and reopening](ADR-0011-native-project-sync.md) | Proposed |
| Which files can routing change? | [0012 · Immutable originals and a separate coordinator](ADR-0012-immutable-plugin-sources.md) | Proposed |
| What can Sync replace or remove? | [0014 · Plans, ownership, cleanup and recovery](ADR-0014-plugin-sync-and-recovery.md) | Proposed |

**Which view answers the question?** Use **Plugins → Workflows** for a profile's goals, ordered
skills and reasons for suspension. Use **Plugins → Library** for installations and pending changes.
Each package project opens with a [capability list](../../factory/docs/adr/ADR-0028-desktop-projects-and-sync.md).
Switch to **Decision graph** for dependencies. The same archive can yield different active
workflows on two profiles.

## Programs, installations and sessions

| Question | Decision | Status |
| --- | --- | --- |
| Which process owns a command or desktop request? | [0013 · Sigrid, session CLI, chat, Vago and plugin CLI](ADR-0013-desktop-and-command-boundaries.md) | Proposed |
| How do clients recognize stores? | [0001 · Shared library detection](ADR-0001-installation-scan-in-library-and-cli.md) | Accepted |
| When can a harness receive a session? | [0002 · Destination contract, Hermes and DeepSeek](ADR-0002-hermes-and-deepseek-harness-read-first.md) | Accepted |
| How do large reads preserve history? | [0004 · Overview, clipping and streaming](ADR-0004-size-agnostic-session-reads.md) | Accepted |
| What can continue without a local transcript? | [0005 · Hosted chats and workspace handoff](ADR-0005-hosted-chats-read-locally.md) | Proposed |
| Which Antigravity stores can receive writes? | [0006 · CLI and IDE boundaries](ADR-0006-antigravity-cli-source-first.md) | Accepted |

For installation maintenance, use the [Vago design](../vago/superpowers/specs/2026-12-08-harness-app-design.md)
and [recorded runs](../vago/verification/). For current adapter coverage see
[harness support](../verification/harness-support.md).

## Chat, models and credentials

| Question | Decision | Status |
| --- | --- | --- |
| Who owns room state, consent and receipts? | [0003 · Local MCP service](ADR-0003-local-mcp-chat.md) | Proposed |
| What may an API member see and do? | [0007 · Remote participation and limits](ADR-0007-remote-room-members.md) | Proposed |
| Can a catalog refresh change an endpoint? | [0008 · Model variants and explicit profiles](ADR-0008-model-registry-from-models-dev.md) | Proposed |
| How do credentials travel with a portable copy? | [0009 · Profile vault](ADR-0009-portable-profile-vault.md) | Proposed |

## Reading and maintaining these records

Mukade and the [factory](../../factory/docs/adr/README.md) have separate numbering. Qualify factory
references, especially 0010–0014. Paths in each record's metadata start at its respective project
root. Follow the links to the implementation and evidence before changing that behavior.

Keep an ID and its link stable when clarifying the same decision. Use `ADR-NNNN-<slug>.md` for
a new decision and `ADR-NNNN-vN-<slug>.md` for a separate version. Link earlier decisions and
update the relevant table. Record a replacement as **Superseded** once its successor is accepted,
or an unapproved proposal as **Abandoned** when withdrawn. Reserve retired IDs.
Keep dated measurements in verification records and instructions in the [user guides](../usage/README.md).
The [previous texts](https://github.com/acaprino/mukade/tree/da9a3364ee2f5169f04e7e2c20011b1fa0adb786/docs/adr)
preserve the original proposals, approvals and amendment history.
