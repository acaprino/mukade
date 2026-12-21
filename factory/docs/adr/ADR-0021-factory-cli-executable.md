---
adr_id: ADR-0021
version: 1
title: "Expose one factory command set to people, hosts and API agents"
status: Proposed
author: Alfio Caprino
created_from_task: factory-cli-executable
proposed_on: 2026-11-14
proposed_at_sha: 59013ea
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - mukade/cli.py
    - mukade/__main__.py
    - mukade/mcp.py
    - mukade/agent.py
    - mukade/baseline.py
    - pyproject.toml
    - mukade_build.py
  domains: [factory, cli, automation]
depends_on: [ADR-0008, ADR-0009]
---

# Factory ADR-0021 — Expose one factory command set to people, hosts and API agents

[Proposed](README.md)

## Context

A person with a coding agent, a host with MCP and an unattended API client need the same package
checks. Each gives the factory different authority over model calls and file writes.

## Decision

Use `mukade factory` in the distribution. The [dispatcher](../../../docs/adr/ADR-0013-desktop-and-command-boundaries.md)
forwards to `mukade-plugin-cli factory`. From `factory/` use `python -m mukade`. An editable
installation provides `mukade-factory` with adjacent prompts and runtime files. Add new operations
as subcommands. Retain the flag scripts, Python `muro` module and command for existing callers.
The Windows application alias takes `muro.exe factory` before a subcommand.

| Entry point | Who calls the model? | Write boundary |
| --- | --- | --- |
| `intake`, `harmonize`, `review` | A host or person uses the staged prompt and evidence. | Preparation owns its workbench. The author supplies the requested changes and runs validation. |
| `mcp` | The connected host. | Offer factory operations over stdio. Limit the exposed tools with `--tools`. Distinguish the `mukade-factory` registration from Mukade chat. |
| `agent`, `absorb` | The factory contacts the chosen OpenAI-compatible endpoint. | Limit generated files to the step's allowed relative paths. Restrict review to its report. Installation requires an explicit target. |

Read the API key from the named environment variable. Require HTTPS outside loopback. Validate
each response against an isolated copy of the original step inputs. Return errors for another
attempt within the round limit. Discard rejected files. Preserve decisions reserved for an
[attended server review](ADR-0033-package-mcp-server.md).

## Consequences

Reject concurrent edits before publishing. Replace files individually and attempt rollback on
failure. A process crash can still interrupt a multi-file change. Review the working tree before
retrying. A successful response proves the output passed the configured checks. The host still
owns [semantic review](ADR-0008-llm-owned-intake-and-unification.md). Use `baseline` to identify
changed inputs before deciding to refresh them.

[Command reference](../cli.md) · [API agent](../../mukade/agent.py) · [MCP tools](../../mukade/mcp.py)
