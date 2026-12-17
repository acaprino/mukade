---
adr_id: ADR-0041
version: 1
title: Research-driven harmonization, contrastive routing, and Sync replacement overlap detection
status: Proposed
author: Antigravity
scope:
  paths: [muro/runtime.py, prompts/classify.md, prompts/harmonizer.md, prompts/intake.md, prompts/review.md, crates/muro-registry/src/service.rs, crates/muro-registry/tests/service.rs, tests/fixtures/package/entries.json, tests/fixtures/package/eval-cases.json, tests/fixtures/package/capabilities, tests/test_natural_use.py, tests/test_audit_host.py, tests/test_relations_study.py, tests/test_fixture_package.py, docs/papers/2026-12-01-skill-harmonization-and-routing.md]
  modules: [muro.runtime]
  domains: [harmonization, routing, coordinator, sync]
governs_symbols: [focused_catalog, read_replaces_file, artifact_replaces, record_target_overlaps, plan]
depends_on: [ADR-0003, ADR-0008, ADR-0012, ADR-0014, ADR-0015, ADR-0017, ADR-0018, ADR-0019, ADR-0028, ADR-0036, ADR-0037]
created_from_task: research-driven-harmonization-and-routing
proposed_on: 2026-12-01
accepted_on: null
---

# ADR-0041: Research-driven harmonization, contrastive routing, and Sync replacement overlap detection

Date: 2026-12-01. Status: Proposed — Implemented in commit `393f20c` on `develop`.
The owner asked for a literature review on harmonizing plugins/skills and
optimizing catalog and intent routing in agent harnesses, then authorized all
five resulting improvements to be implemented sequentially and verified with
blind intent trials after each slice. This text and its implementation details
are not separately approved.

## Context

A survey of 54 scholarly papers (2024–2026) on `SKILL.md`, Model Context
Protocol (MCP) tool routing, multi-skill compilation and instruction-conflict
resolution was compiled in
[`docs/papers/2026-12-01-skill-harmonization-and-routing.md`](../papers/2026-12-01-skill-harmonization-and-routing.md)
(local Open-Access PDFs under `docs/papers/pdfs/`, ignored by Git).

Three core mechanisms already built into Muro align with the strongest
empirical findings in that literature:

- **Explicit pre-selection (`plan` + static `Muro system` prefix, ADR-0037)**
  avoids the implicit-routing collapse measured in *Lost in Implicit Routing*
  (`2610.18522`: recall drops from 73.6% to 27.4% and zero-load rate rises from
  9.3% to 51.6% at 1,000 distractor skills; explicit pre-selection restores
  73.9% recall) while keeping the session prefix static so KV-cache hits stay
  high (*CacheRouter*, `2608.22708`: 90.99%–95.2% cache hit rate, -88% to -92%
  input cost when tool schemas are not mutated per turn).
- **Offline conflict reconciliation (`prompts/harmonizer.md`, ADR-0017/0036)**
  prevents runtime *silent adjudication* under unresolved epistemic parity
  (*Navigating Epistemic Parity*, `2610.33128`: 89% of all runs and 98.8% of
  tool-calling runs silently adjudicate without reporting conflict;
  *SkillFusion*, `2610.15481`: >2.5x task success over raw joint loading).
- **Typed structured intent catalogs with `excludes` and `reads`/`after`/`needs`
  (`prompts/classify.md`, ADR-0003/0012)** match the gains of typed routing
  fields (*SYNAPSE1*, `2609.06815`: +8.5 points clean, +7.4 points under 60%
  injected contradictions) and joint ordered subset selection (*Generative
  Skill Composition*, `2606.32025`: +18.2 to +23.1 pp on SkillsBench).

Comparing Muro's current factory prompts, runtime projection and Sync planner
against the same survey exposed five concrete gaps:

| # | Gap in Muro | Primary literature evidence |
| --- | --- | --- |
| 1 | `focused_catalog` hid `outputs` and `reads` inside `brief` groups and lines, obscuring cross-entry producer→consumer chains outside `--focus`. | *State-Path Tool Menus* (`2609.09395`: 0.737 → 0.898 online success when producers precede consumers); *Tool-to-Agent Retrieval* (`2511.01854`: +19.4% Recall@5); *SkillWeaver / SAD* (`2606.18051`: 51.0% → 67.7%). |
| 2 | Intent descriptions and `entries.json` did not require explicit contrast against the closest confusable neighbor, uniform description styling, or near-miss eval pairs. | *Skill++* (`2611.00544`: 36.4% → 76.3% selection at 731 skills via nearest-neighbor contrast); *Cartograph* (`2609.30293`: mixed card styles degrade R@5); *Phase Transition* (`2601.04748`: semantic confusability drives selection collapse). |
| 3 | Progressive disclosure hides capability bodies during initial routing, yet intake had no rule requiring body operations to surface in compact 1–2 sentence intents or requiring output JSON shapes in `## Output handoff`. | *SkillRouter* (`2603.22455`: -29 to -44 pp when retrieval signals remain only in bodies); *MCP Tool Descriptions Are Smelly!* (`10.1145/3858625` / `2602.14878`: verbose expansion adds +67.46% steps and 16.67% regressions vs compact variants); *Beyond Plain MCP* (`2611.19123`: return-shape hints add up to +39.5 pp on smaller models). |
| 4 | Merged capabilities could flatten differing procedures into generic prose or leave implicit glue steps between referenced source sections. | *HBT / Boundary-Aware Composition* (`2611.36142`: explicit `condition → behavior` rules); *SkillFusion* (`2610.15481`: conditional routing + source-linked checks); *SkillCommit* (`2608.15165`); *SkillGLoW* (`2609.02217`); *Skill Transfer* (`2611.18624`: explicit steps for weaker host models). |
| 5 | Muro Sync checked native installation ID collisions (`blockers`) but did not detect when two co-installed packages on one harness absorbed the same skill (`plugin.replaces`), or when an enabled unmanaged original remained alongside a package that absorbed it. | *Epistemic Parity* (`2610.33128`: 89%–98.8% silent adjudication); *Silent Arbitration* (`2611.27444`: 72% incompatibility recognition vs 22% operational disclosure); *WhoWins* (`2610.33201`: <=2.92% conflict disclosure). |

## Decision

All five improvements are adopted while preserving Muro's core invariants
(AI-owned semantic classification under ADR-0003/0008, unaltered source
substance under ADR-0017, and zero package-specific knowledge in the factory).

### 1. Producer→consumer data flow in `brief` catalog entries

- `muro/runtime.py` (`focused_catalog`) projects non-empty `outputs` and
  `reads` onto both `brief` discovery-entry groups (as `{<cap_id>: [...]}` maps
  keyed by out-of-focus capability IDs) and ungrouped `brief` capability lines
  (as lists).
- Empty `outputs`/`reads` are omitted so catalog size stays compact and well
  below host inline limits (`tests/test_audit_host.py`, `INLINE_LIMIT = 20000`
  bytes). Input catalog dictionaries are never mutated.
- Consistent with ADR-0037, `brief` entry groups still omit the entry's skill
  `"name"` so out-of-focus capabilities remain part of the same catalog rather
  than delegating to another skill.
- `prompts/classify.md` instructs the classifying AI to inspect `outputs` and
  `reads` on `brief` entries to detect upstream producers and downstream
  consumers outside the current focus, and to include those capability IDs in a
  focused rerun before selecting them.

### 2. Nearest-neighbor contrast, uniform discovery entries and near-miss evals

- `prompts/harmonizer.md` requires every capability and intent (when a
  confusable neighbor exists in the catalog, within the same capability or
  across capabilities) to state plainly in its description and `excludes`:
  1. what the body supports,
  2. how its user-visible outcome or input differs from that closest confusable
     neighbor, and
  3. what related work it excludes.
- `prompts/harmonizer.md` enforces one uniform description pattern across every
  entry in `entries.json`: start with `"Use when …"`, state user-visible
  outcomes and artifacts plus contrast against plausible neighbor entries, and
  end with `"Not for …"` naming excluded neighbor outcomes.
- `prompts/harmonizer.md` requires `eval-cases.json` to cover contrastive
  near-miss pairs between confusable neighbor capabilities and intents.
- `prompts/review.md` adds **Contrastive boundaries and uniform discovery** as
  a review check; a missing contrast or mixed entry style is a finding.

### 3. Body-to-metadata fidelity, compact intents and output JSON shapes

- `prompts/intake.md` requires each `intents[].description` to stay compact
  (1–2 concise sentences, explaining meaning without trigger lists or filler)
  while surfacing every distinct user-visible operation, input kind or artifact
  handled in the capability's body and `check_conditions`.
- `prompts/intake.md` requires `## Output handoff` to state the minimal JSON
  shape or fields for each declared output key so downstream steps and weaker
  host models know the exact structure to emit and parse.
- `prompts/review.md` adds **Body-to-metadata fidelity and output shapes** as a
  review check; a hidden body operation, a bloated description or a shapeless
  output handoff is a finding.

### 4. Conditional branches and explicit steps in merged capabilities

- `prompts/harmonizer.md` (Rule 1, **Merge**) forbids averaging, blending or
  generalizing differing source procedures, formats or thresholds into vague
  prose. Merged capabilities must route differing sub-cases through explicit
  `when <condition> → <source/section method>` branches in `## Behavior`,
  preserve every merged constituent's checks in `intent_checks` or
  `check_conditions` (ADR-0018), and spell out intermediate transitions rather
  than leaving implicit glue steps between referenced source sections.
- `prompts/review.md` adds **Merged capabilities and explicit steps** as a
  review check; a flattened merge or unstated glue step is a finding.

### 5. Overlap warnings for `plugin.replaces` in Muro Sync

- `crates/muro-registry/src/service.rs` adds `read_replaces_file`,
  `artifact_replaces`, and `record_target_overlaps`, called during `plan` for
  each planned harness target.
- `artifact_replaces` reads `plugin.replaces` (normalized with
  `trim().to_ascii_lowercase()`) from `<artifact_dir>/sources.json` and from
  `<artifact_dir>/skills/*/sources.json` (where every Muro adapter copies
  `sources.json`), inspecting only real subdirectories (`file_type().is_dir()`,
  never following symlinks).
- `plan` returns two additive, non-blocking top-level fields alongside
  `operations`, `blockers` and `blocked`:
  - `warnings: Vec<String>` — human-readable diagnostics.
  - `overlaps: Vec<Value>` — structured records of two kinds:
    - `kind: "shared_replacement"`: two or more unblocked listed plugins
      targeting the same harness declare the same absorbed skill name
      (`{"target_id", "replaced", "plugin_ids", "kind"}`).
    - `kind: "installed_original"`: an unmanaged installed plugin on the target
      matches (by `name` or `plugin_name`) a skill absorbed by one or more
      unblocked listed plugins
      (`{"target_id", "replaced", "plugin_ids", "installed_id", "kind"}`).
- False-positive suppression rules:
  - Installed entries with `present == false`, `enabled == false` (switched off
    by the user, as instructed by `INSTALL.md` on non-exclusive harnesses),
    already in `desired_native`, or scheduled for removal on an exclusive
    harness (`removed_native`) never trigger `installed_original`.
  - When `plan` runs for a single plugin (`selected_plugin: Some(pid)`), only
    overlaps involving `pid` are emitted, matching the scoping rule of
    `blockers`.
- Overlaps are non-blocking warnings, never `blockers`: users who intentionally
  keep two overlapping packages on a harness can still apply sync plans while
  seeing the co-authoritative collision before runtime silent adjudication
  occurs.

## Rejected alternatives (invariants preserved)

- **No embedding, BM25 or ML retrieval layer in Python** (*SCOUT* `2608.23992`,
  *SkillRouter* `2603.22455`, *Cartograph/Rift* `2609.30293`). Adding vector or
  lexical scoring in Muro's runtime would violate ADR-0003 and ADR-0008 (AI
  owns semantic classification and conflict analysis). Contrastive boundaries,
  brief data-flow maps and near-miss evals capture the same routing gains
  inside the LLM-owned contract.
- **No per-turn dynamic tool schema mutation.** *CacheRouter* (`2608.22708`)
  confirms that mutating host tool definitions per turn destroys KV-cache hit
  rates. Muro keeps its `Muro system` prefix static (`muro/system_section.py`)
  and performs progressive disclosure through `muro.py plan --focus` tool
  outputs.
- **No Python build gate on prompt-level harmonization rules.** Consistent with
  ADR-0036 and ADR-0037, nearest-neighbor contrast, 1–2 sentence fidelity,
  output JSON shapes and conditional merge branches are enforced by
  `prompts/intake.md`, `prompts/harmonizer.md`, `prompts/review.md` and blind
  `eval-cases.json`, not by a Python regex/heuristic gate that would block
  existing packages before their next harmonization.
- **No hard blocker in Sync on `plugin.replaces` overlaps.** Blocking `apply`
  would prevent installing two packages whose domains only overlap on one
  absorbed utility. Non-blocking `warnings`/`overlaps` surface the conflict
  deterministically without taking control away from the owner.

## Consequences and cost

- **Focused catalog size:** projecting non-empty `outputs` and `reads` onto
  `brief` entries adds ~425 bytes on the 8-capability neutral fixture (well
  below `INLINE_LIMIT = 20000` bytes) and an estimated ~2.4–3.2 KB for ~40–45
  out-of-focus capabilities.
- **Backward compatibility:** Sync `plan` adds `warnings` and `overlaps` arrays
  without changing existing fields; current desktop TypeScript consumers
  (`apps/desktop/src/types.ts`) continue to deserialize `Plan` unchanged.
- **Neutral fixture coverage:** `tests/fixtures/package/` was updated to serve
  as the reference example for all four catalog rules (uniform `"Use when … Not
  for …"` entries, explicit JSON output shapes across all 8 capability files,
  explicit `when` branches in `newsletter-edition.md`, and 6 additional eval
  cases bringing `eval-cases.json` from 8 to 14).

## Verification

Verified before commit `393f20c` across five sequential blind-subagent intent
trials and full repository test suites:

1. **Slice 1 (`brief` `outputs`/`reads`):** blind classifier scored `8/8` on
   `--score-eval` and isolated upstream `story-brief` from the `brief` group's
   `outputs` map starting from `--focus pressroom-scroll`.
2. **Slice 2 (nearest-neighbor contrast + uniform entries):** blind classifier
   scored `12/12` on `--score-eval` (including 4 new near-miss cases) and `4/4`
   on multi-entry `--focus` discovery.
3. **Slice 3 (body-to-metadata fidelity + output JSON shapes):** blind
   classifier scored `13/13` on `--score-eval` (`rename-manuscript-only`
   routed to `files.editing`, emitting schema-exact `file_reading`/`file_result`
   JSON and `structure_read_before_edit: not-applicable`).
4. **Slice 4 (conditional merge branches):** blind classifier scored `14/14` on
   `--score-eval` (`fact-check-then-edit` and the `published_digest` branch of
   `newsletter-edition.md`).
5. **Slice 5 (Sync `plugin.replaces` overlap warnings):** simulated host
   routing comparison dropped from `4/4` co-authoritative/competing collisions
   before overlap cleanup to `0` collisions (`4/4` clean routes) after resolving
   `plan["overlaps"]`.
6. **Automated suites:**
   - `python -m pytest -q`: `1941 passed, 9 skipped, 0 failed` (including
     `tests/test_natural_use.py`, `tests/test_audit_host.py`,
     `tests/test_relations_study.py`, `tests/test_fixture_package.py`).
   - `python muro_build.py --manifest tests/fixtures/package/sources.json --validate`:
     `OK: capabilities and ROUTER.md valid`.
   - `cargo test -p muro-registry`: `163 passed, 0 failed` (63 lib + 17
     projects + 83 service, including
     `plan_warns_when_listed_plugins_share_an_absorbed_skill_or_an_installed_original_remains`
     covering non-exclusive targets, `selected_plugin` scoping, `enabled: false`
     suppression, and exclusive-harness removal).

## Not done

- **Desktop UI rendering:** `apps/desktop/src/types.ts` (`Plan`) and the React
  Sync screen do not yet type or display `plan.warnings` and `plan.overlaps`.
- **Re-harmonization of existing packages:** no external `.mp` project was
  re-harmonized under the updated prompts; packages adopt Decisions 2–4 on
  their next harmonization or `muro review` run.
- **Cross-model positional reinforcement of `Muro system`:** *WhoWins*
  (`2610.33201`) and *ManyIH* (`2604.09443`) show that some model families let
  later turns override system-channel rules. Repeating rules near task
  boundaries is deferred until measured on live non-Claude hosts so per-turn
  tokens and prefix caching are not regressed prematurely.

## 2026-12-14 — Duplicate Codex plugins across marketplaces

Codex identifies each installation by `name@marketplace`. Two copies of a
plugin can register the same skills or MCP server even when neither lists
the other in `plugin.replaces`. Sync keeps the full ID for ownership and
operations. For warnings it groups active copies by the name before `@`
on each Codex target, accounting for planned installs, updates and removals.
Missing and disabled copies do not count.

Sync reports one `duplicate_plugin` overlap per name with at least two
distinct native IDs and a Muro owner. A single-plugin plan reports only
groups that include the selected owner. The warning identifies each copy
without changing the plan's operations or blocking application.

The comparison uses Codex's local inventory. Optional copies visible only
in the remote catalog remain outside that inventory. Contacting the catalog
on each check can stall the entire sync. The desktop opens Review when a
manual apply discovers a duplicate the displayed plan did not show, even
if the builds match. The same rule covers installing one plugin from the
table, which leaves external copies alone even on an exclusive target.
When the inventory invalidates the counts, the cached warnings expire too.
