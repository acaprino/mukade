---
adr_id: ADR-0045
version: 1
title: Fleet Surface compilation in Muro Sync, managed Codex instructions, uniform Umbrella Folding, and symptom-trigger harmonization
status: Proposed
author: Antigravity
scope:
  paths: [GLOSSARY.md, prompts/intake.md, prompts/harmonizer.md, prompts/delivery.md, prompts/review.md, muro/fleet.py, muro/evals.py, muro/cli.py, muro/runtime.py, crates/muro-registry/src/fleet.rs, crates/muro-registry/src/service.rs, crates/muro-registry/src/sync_status.rs, crates/muro-registry/tests/service.rs, apps/desktop/src/types.ts, apps/desktop/src/pages/sync/useSync.tsx, apps/desktop/src/pages/sync/ReviewSheet.tsx, tests/test_fleet_surface.py, tests/test_semantic_activation.py]
  modules: [muro.fleet, muro.evals, muro.cli, muro.runtime, muro_registry::fleet, muro_registry::service]
  domains: [activation, discovery, evaluation, delivery, sync]
governs_symbols: [compile_fleet_surface, fleet_system_block, folded_skill_description, folded_umbrella_skill_md, prepare_fleet_trigger_eval, score_fleet_trigger_eval, SKILL_SURFACE_WARNING_THRESHOLD]
depends_on: [ADR-0003, ADR-0014, ADR-0015, ADR-0016, ADR-0017, ADR-0028, ADR-0037, ADR-0040, ADR-0041, ADR-0042, ADR-0044]
created_from_task: fleet-surface-sync
proposed_on: 2026-12-09
accepted_on: null
---

# ADR-0045: Fleet Surface compilation in Muro Sync, managed Codex instructions, uniform Umbrella Folding, and symptom-trigger harmonization

Date: 2026-12-09. Status: Proposed — Owner decisions confirmed on 2026-12-09;
this explanatory text is not separately approved.

## Context

A live Codex session on a mobile dictation defect exposed three structural limits
of single-package Jump-1 harmonization (ADR-0037, ADR-0041, ADR-0042):

1. **Skill-surface dilution across co-installed Muro plugins:** while ADR-0042 set
   `SKILL_SURFACE_WARNING_THRESHOLD = 15`, installing a typical suite of 10 Muro
   and sibling plugins exposed ~53 skills simultaneously on one harness (>3.5x
   the budget) and injected 10 separate `# Muro system: <Name>` blocks repeating
   the same five rules.
2. **Codex `/hooks` gating and multi-turn drift:** on Codex, per-plugin
   `SessionStart` hooks are skipped after every install or release update until
   the user manually re-trusts `/hooks`, and Codex carries no per-turn reminder
   hook (ADR-0042), causing session rules and co-invocation guidance to drop out.
3. **Closed-world deliverable-only harmonization:** factory prompts asked for
   imperative deliverables ("Use when animating a modal…") and evaluated one
   `.mp` at a time, missing conversational user-symptom complaints ("mobile
   dictation is frustrating: no immediate listening feedback, nothing appears
   right away") and cross-plugin capture where debugging crowds out UI/motion.

## Owner decisions (2026-12-09)

1. **Destination (`Fleet Surface` in Sync):** `Muro Sync` compiles the Jump-1
   **Fleet Surface** across all active plugins on each of the 6 supported Sync
   harnesses (`claude-code`, `codex`, `opencode`, `pi`, `hermes`, `antigravity`),
   paired with multi-plugin trigger evaluation and symptom-trigger harmonization
   rules. `vscode-copilot` in Sync, paid LLM calls during Sync, and mutating
   non-Muro plugins remain out of scope (non-Muro plugins still count toward the
   15-skill budget).
2. **Deterministic $0 Fleet System Block:** Sync performs zero LLM calls (safe
   for offline background tray auto-sync under ADR-0028 and zero-spend runs under
   ADR-0040) and encodes zero package-specific heuristics (ADR-0003). It compiles
   one shared **Fleet System Block** from the `.mp` metadata of all active Muro
   plugins on the target: one catalog index of active Muro skills, one copy of
   the shared Muro rules including a general cross-domain co-invocation rule
   (when a request or reported symptom touches multiple domains in the catalog,
   invoke every matching skill across plugins together before starting), followed
   by each active plugin's declared `always_on` policy without repeated
   `# Muro system: <Name>` headers.
3. **Per-harness delivery and managed `<CODEX_HOME>/AGENTS.md`:**
   - On **`codex`**, Sync manages a delimited `<!-- muro:system:begin --> ... <!-- muro:system:end -->`
     block inside `<CODEX_HOME>/AGENTS.md` containing both the **Fleet System Block**
     and the active Muro plugins' `always_on` policies (preserving user content
     outside the markers and removing the block when no Muro plugins remain on
     the target), and omits redundant `SessionStart`/`SubagentStart` policy hooks
     from the staged Codex plugin artifacts.
   - On the **other 5 Sync harnesses** (`claude-code`, `antigravity`, `pi`,
     `opencode`, `hermes`), Sync introduces no synthetic extra plugin and touches
     no global user Markdown file: the alphabetically first active Muro plugin by
     `slug` carries the **Fleet System Block** plus its own `always_on` in its
     derived native policy channel, while the remaining `N - 1` active Muro
     plugins carry only their own `always_on`.
4. **Uniform `Umbrella Folding` via derived Sync artifacts:** `<project-cache>`
   and `.mp` archives remain byte-for-byte immutable. When a target's unfolded
   model-visible skill count (`active_total + unmanaged_skills`) exceeds 15, Sync
   derives deterministic staged artifacts under `<data_dir>/artifacts/<derived_digest>/plugin`
   that uniformly fold **every** multi-entry Muro plugin on that target to its
   single `<command>` coordinator skill (with standalone discovery description
   `<= 1024` chars and `--brief` -> `--focus` workflow, retaining user-only
   command skills excluded from the model budget under ADR-0044). `tree_hash(installed) == derived_digest`
   continues to hold for post-install drift checks. If the folded total still
   exceeds 15 (for example due to many unmanaged skills), all multi-entry Muro
   plugins remain folded and the non-blocking `surface_warning` is retained.
5. **Multi-plugin trigger evaluation (`--fleet`):** `muro eval prepare/score --trigger --fleet`
   compiles the exact **Fleet Surface** (applying uniform **Umbrella Folding**
   above `--budget`, default 15). Per-package `trigger-eval-cases.json` cases are
   scored on their projection onto that package's exposed skills (`decision.skills ∩ skills(P)`),
   so `abstain` verifies package `P` does not over-trigger even when a sibling
   plugin rightly triggers, and `invoke` verifies `P`'s expected skills (projected
   to `<P.command>` when folded) while permitting cross-plugin co-invocation. An
   optional `--cases` file evaluates exact fleet-wide skill sets and global
   abstentions.
6. **Symptom-trigger harmonization rules:** `prompts/harmonizer.md` and
   `prompts/review.md` require discovery entries, intents, and
   `trigger-eval-cases.json` to cover user-perceived symptoms and conversational
   complaints (how users describe missing quality without technical deliverable
   verbs), alongside concrete deliverables.

## Consequences

- Installing 10 Muro plugins on one harness drops exposed Muro skills from ~48+
  to ~10 (well inside ADR-0042's 15-skill budget) with uniform domain granularity
  and eliminates ~9x duplicated `# Muro system` boilerplate.
- Codex sessions receive both the **Fleet System Block** and `always_on` policies
  on every turn without `/hooks` trust prompts after plugin updates.
- Standalone single-package extraction (`muro project extract`) remains unchanged
  and self-contained.
