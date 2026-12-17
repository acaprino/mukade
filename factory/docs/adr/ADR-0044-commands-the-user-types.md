---
adr_id: ADR-0044
version: 1
title: Commands the user types, a delivery form the harmonizing AI declares
status: Proposed
author: Claude Code
scope:
  paths: [muro/commands.py, muro/delivery.py, muro/adapters.py, muro/native_policy.py, muro/release.py, muro/cli.py, muro/guide.py, prompts/delivery.md, prompts/intake.md, prompts/harmonizer.md, prompts/review.md, crates/muro-registry/src/service.rs, apps/desktop/src/types.ts, apps/desktop/src/pages/project/data.ts, apps/desktop/src/pages/project/Details.tsx, tests/test_commands.py, tests/fixtures/package/delivery.json]
  modules: [muro.commands, muro.delivery, muro.adapters, muro.native_policy, muro.release, muro.cli, muro.guide]
  domains: [delivery, adapters, discovery, sync]
governs_symbols: [shape_errors, name_errors, body, install_note, command_file, COMMAND_SKILL_HOSTS, write_pi_adapter, write_opencode_adapter, user_only_skill, artifact_skills]
depends_on: [ADR-0001, ADR-0002, ADR-0014, ADR-0016, ADR-0017, ADR-0037, ADR-0042]
created_from_task: plugin-commands
proposed_on: 2026-12-05
accepted_on: null
---

# ADR-0044: Commands the user types, a delivery form the harmonizing AI declares

Date: 2026-12-05. Status: Proposed. Implemented on `develop` at the owner's request; the decisions are the
owner's, and this text is not separately approved.

## Context

The owner, 2026-12-05: "oggi muro non sa generare comandi, ma dovrebbe". A plugin Muro builds exposed one
command the user could type, `/<command>` (ADR-0001 INV-003); its discovery entries are hidden from the
slash menu (ADR-0014), and the slash commands an absorbed source shipped were never carried (ADR-0002
RA-004): their work became an intent of a capability (ADR-0016, decision 1). A user who typed `/review`
before installing a package could type nothing for that work after it. On 2026-11-27 the owner had already
named commands among what a harmonization generates ("ogni skill, ogni comando, plugin nuovo che viene
generato da questa armonizzazione", ADR-0037); no form produced one.

Asked what a command is, the owner chose "Decisi dall'AI": a new delivery form decided by the harmonizing
AI, starting from the commands the sources ship and adding one where it helps, each starting the same
coordinator. Asked which hosts carry one, the owner chose the hosts with a verified native form, the
others skipping it with the reason in `INSTALL.md`.

How each host lets a plugin ship a command the user types, and keep it from the model, was read in each
host's documentation, source or installed files:
`docs/verification/2026-12-05-host-command-forms.md`.

## Decision

1. **A seventh form, `command`.** A decision with form `command` records what a source's own command
   became. Its `command` names the shortcut and its `targets` are the capabilities that do its work.
   Older decisions without that name remain readable when exactly one declaration covers their targets.
   When several shortcuts cover an older decision, re-harmonize the project to record the intended
   shortcut before rebuilding it.
   The commands are declared in
   `delivery.json` as `commands`: `name`, `description`, `task`, `capabilities`, `reason`, and an optional
   `argument_hint`. A command no source shipped is declared without a decision; its `reason` says why. The
   form and every field are the AI's (`prompts/delivery.md`, "Commands the user types").
2. **Python checks shape and names, never a choice** (`muro/commands.py`). Exact keys; one line of at most
   1,024 characters for a description; nonempty task and reason; no host placeholders, inline or fenced
   dynamic shell blocks, or `@` file references in the description or task; a one-line hint of at most
   80 characters; known, unique kebab-case capability IDs. The named command starts all of a decision's targets.
   Names are kebab-case, at most 64 characters, start with `<plugin command>-`, and differ from discovery
   entries and known host built-ins. Validation, the build, the guide and the runtime check these names.
   A build with `--host-root` also checks names found in the supplied host inventory.
   The commands are part of the delivery document, which already enters the catalog digest.
3. **A command is a shortcut, never a second path.** Its body, written by the build from the data, hands the
   command's task and the words typed after it to the package's umbrella skill, with the command's
   capabilities in `--focus`; that skill classifies and runs the request like any other. The request is
   serialized as data after the fixed handoff. Frontmatter string fields are quoted.
4. **Each host's own form, and only where it is verified.**
   - Claude Code: a skill with `disable-model-invocation: true`, `argument-hint` and the umbrella skill's
     pre-approval of the launcher, typed `/<plugin>:<name>`; `$ARGUMENTS` is substituted.
   - Codex: a skill with `agents/openai.yaml` `policy: allow_implicit_invocation: false`, typed
     `$<plugin>:<name>` or picked in `/skills`. The model is not offered it; Codex does not lock it out.
     No placeholder: the user's words stay their own message.
   - VS Code Copilot: a skill with `disable-model-invocation: true`, typed `/<name>`; no placeholder.
   - Pi: a prompt template in `prompts/`, listed in `pi.prompts` only when the package has commands
     (with a `pi` manifest Pi loads only what it lists). Pi parses and rejoins `$ARGUMENTS`, removing grouping
     quotes and normalizing separators.
   - OpenCode: registered with `ctx.command.transform` when the host offers it; its `execute` sends the
     text with literal argument substitution and adjusts attachment offsets to the new text. A missing
     API or a setup failure produces a warning after skills, policy and servers register.
   - Hermes and Antigravity carry no commands. Hermes requires an additional grant to send the prompt.
     Google documents explicit-only plugin skills. The typed invocation and argument handoff on the
     supported Antigravity CLI still need verification. `INSTALL.md` names the commands and the reason.
5. **Every surface says it.** `INSTALL.md` lists each command with what the user types and the evidence
   level; the release guide lists them; the desktop app counts and labels the form; the registry does not
   count a skill the model is not offered among the exposed skills of a harness (ADR-0042's budget).
   The registry reads each host's visibility fields as YAML.

This amends ADR-0001 INV-003 and ADR-0002 RA-004: a package may expose the commands its delivery document
declares, each prefixed with the package's command. Pi, OpenCode and VS Code Copilot share a command
namespace with other installed plugins, so the complete names need to be distinct within that host. It
amends ADR-0016 decision 1: a source's command is an intent and may also be a `command`. Discovery entries
stay hidden (ADR-0014). The rest of those records stands.

## Consequences

- A package without `commands` builds as before: no skill folder, no `prompts` key on Pi, no command code
  on OpenCode.
- Per session: nothing on Claude Code, Codex, VS Code and Pi until the user types a command; on OpenCode,
  the registration at start. A typed command costs one skill invocation more than the same request in
  words, because it hands over to the umbrella skill.
- `prompts/intake.md`, `harmonizer.md` and `review.md` treat a source's typed commands as evidence, review
  them with the whole catalog and re-examine them. The word stays apart from a source's command-line
  program (a shell step or a `package-tool`) and from the server review's fate `command`.

## Not done

- One session was run live, on Claude Code 2.1.337: the typed command reached the umbrella skill with the
  words after it (`docs/verification/2026-12-05-host-command-forms.md`). That the model is not offered it
  rests on the documentation. Codex, VS Code Copilot, Pi and OpenCode were not run.
- No real package declares commands: each gets them at its next harmonization.
- VS Code's copy-in adapter is not turned into an agent plugin, which has a native commands folder.
- The research found that VS Code's Copilot harness may not read the always-on instructions where Muro
  copies them; that is a separate question.
