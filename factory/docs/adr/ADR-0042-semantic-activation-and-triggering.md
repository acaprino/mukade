---
adr_id: ADR-0042
version: 1
title: Jump-1 semantic activation, anti-black-hole discovery, turn-local reminders, and harness skill-surface budget
status: Proposed
author: Antigravity
scope:
  paths: [muro/adapters.py, muro/core.py, muro/delivery.py, muro/evals.py, muro/cli.py, muro/system_section.py, muro/runtime.py, muro/native_policy.py, muro/hermes_adapter.py, prompts/harmonizer.md, prompts/review.md, crates/muro-registry/src/service.rs, crates/muro-registry/tests/service.rs, tests/fixtures/package/trigger-eval-cases.json, tests/test_semantic_activation.py, docs/papers/2026-12-01-semantic-skill-activation-and-triggering.md, docs/papers/README.md]
  modules: [muro.adapters, muro.core, muro.delivery, muro.evals, muro.cli, muro.system_section, muro.runtime, muro.native_policy, muro.hermes_adapter]
  domains: [activation, discovery, evaluation, runtime, delivery, sync]
governs_symbols: [_skill_description, validate_plugin_identity, TriggerMaterial, trigger_material, validate_trigger_cases, prepare_trigger_eval, score_trigger_eval, turn_reminder, active_state_anchor, claude_code_hooks, antigravity_hooks, write_pi_adapter, write_opencode_adapter, write_hermes_adapter, artifact_skills, record_target_surface, SKILL_SURFACE_WARNING_THRESHOLD]
depends_on: [ADR-0003, ADR-0008, ADR-0014, ADR-0015, ADR-0016, ADR-0017, ADR-0019, ADR-0028, ADR-0037, ADR-0039, ADR-0041]
created_from_task: semantic-activation-and-triggering
proposed_on: 2026-12-01
accepted_on: null
---

# ADR-0042: Jump-1 semantic activation, anti-black-hole discovery, turn-local reminders, and harness skill-surface budget

Date: 2026-12-01. Status: Proposed — Implemented in working tree on `develop`. Amended at Sync installation time and extended to multi-plugin suites on 2026-12-09 by [ADR-0045](ADR-0045-fleet-surface-sync-and-symptom-triggers.md) (Fleet Surface deduplication, managed `<CODEX_HOME>/AGENTS.md`, uniform Umbrella Folding above 15 skills, `--fleet` trigger evaluation, and symptom-trigger rules).
Following ADR-0041, the owner raised a direct concern about automatic semantic
activation via intent and prompt ("mi preoccupa di più l'attivazione automatica
semantica tramite intento/prompt"), requested a dedicated literature survey, and
approved all four resulting interventions with explicit choices on storage,
umbrella narrowing, host-hook rollout, and Sync warning threshold. This text is
not separately approved.

## Context

A follow-up survey of 20 additional scholarly papers (2025–2026, bringing the
collection under `docs/papers/` to 74 papers) focused specifically on **Jump 1**
— the host's autonomous decision to invoke or abstain from invoking a skill
from only the system prompt and skill descriptions before `muro.py plan` runs —
is recorded in
[`docs/papers/2026-12-01-semantic-skill-activation-and-triggering.md`](../papers/2026-12-01-semantic-skill-activation-and-triggering.md).

That literature establishes that Jump 1 fails independently from internal
routing (Jump 2, addressed in ADR-0041) along four empirical axes:

| # | Jump-1 failure mode | Primary literature evidence |
| --- | --- | --- |
| 1 | **Unmeasured outer-turn activation & single-draw noise:** Muro's `eval-cases.json` tested only Jump 2 (inside `plan`), never whether a host invokes the skill at all or refrains on topical-overlap out-of-scope requests. | *Skill-Use* (`2608.04828`: top SU 0.613 across 8 LLMs on Claude Code and Codex; Trigger and Compliance fail independently; negative rank correlation between in-scope use and out-of-scope avoidance); *Layered Skill Coverage* (`2611.layered-skill-coverage-agent-evaluation`: splits `instantiated → retrieved → complied`; single draw unreliable); *ACES* (`2608.20614`: static scans vs runtime $\rho = 0.14$); *SkillApt* (`2609.26863`: zero-shot controller loads in 98.8% of states vs 26.3% gated at equal 91.3% success); *Agent Skills Can Be Harmful* (`2608.11888`: 307 skill-induced failures from seemingly relevant skills); *When2Tool* (`2605.09252`) & *Spurious Tool Use* (`2609.16268`: up to +39% cue-driven invocations). |
| 2 | **Black-hole capture & Task–Skill Misalignment:** when a package exposes narrow `<slug>-*` discovery entries, an overly general umbrella `<slug>` or abstract entry description absorbs vague queries and increases hijack. | *The Scaling Laws of Skills* (`2605.16508`: >3M decisions across 15 LLMs and 1,141 skills; errors progress from local `[0.55, 0.75)` competition to cross-family drift to "black-hole skills"; boundary rewriting +12.8% and narrowing abstract skills +4.9% raise accuracy 71.3% → 91.7% and cut hijack 22.4% → 4.1%); *SkillDreamer* (`2609.01642`: Task–Skill Misalignment between user goals and internal procedures); *SkillReducer* (`2603.29919`: -48% description / -39% body noise raises quality +2.8%). |
| 3 | **Multi-turn behavioral drift & intent drift:** rules placed only at the top of the system prompt lose operational effect in long conversations even while the model can still recite them; superseded intents bleed into later steps. | *StateTrack-Bench* (`2610.31314`: 88.6% of multi-turn constraint failures are behavioral drift rather than forgetting; Structured State Anchoring recovers up to +24.4 points); *ToolPulse* (`2611.19275`: concise verbal reminders achieve highest substantive correction, 61.6–90.9%, beating verbose advice); *OPRD* (`2610.21496`: Global + Turn-local Reminders cut error events by 50.2%); *IntentFlux / StateForge* (`2609.32520`: explicit active-state tracking recovers 0.367 → 0.467); *Cortex* (`2610.14216`: auto-loaded contextual rules do most of the work while always-offered skills are rarely opened). |
| 4 | **Cross-skill dilution as exposed skills accumulate on a harness:** mounting several Muro plugins together increases the exposed skill surface and degrades activation and compliance even with sharp descriptions. | *The Scaling Laws of Skills* (`2605.16508`: logarithmic decay `Acc(N) = a - b ln N`, $R^2 > 0.97$, ~−3 pp per doubling); *Layered Skill Coverage* (`2611.layered-skill-coverage-agent-evaluation`: growing from 6 to 25 skills drops compliance by −11.7 points); *Lost in Implicit Routing* (`2610.18522`: 9.3% → 51.6% zero-load at 1,000 distractors); *Demystifying Agent Skills* (`2608.14036`: actual-use precision 29.6% → 3.3% from 5 to 100 skills). |

## Owner decisions (2026-12-01)

All four design choices were confirmed explicitly by the owner before implementation:

1. **Jump-1 trigger eval storage:** separate optional `trigger-eval-cases.json`
   with `muro eval prepare/score --trigger` (`--runs N`), keeping existing
   `eval-cases.json` files 100% backward-compatible.
2. **Anti-black-hole umbrella:** narrow the umbrella `<slug>` description in
   `muro/adapters.py` when `entries.json` exists, in addition to adding AI-owned
   anti-black-hole and goal-alignment rules in `prompts/harmonizer.md` and
   `prompts/review.md`.
3. **Turn-local reminder rollout:** always active on zero-subprocess in-process
   hosts (`Pi`, `OpenCode`, `Hermes`), opt-in via `plugin.turn_reminder: true`
   for subprocess hooks on `Claude Code` (`UserPromptSubmit`) and `Antigravity`
   (`PreInvocation`), plus active map state anchoring in `muro/runtime.py` and
   the in-process hooks.
4. **Harness skill-surface budget in Sync:** non-blocking warning when a harness
   exposes **more than 15 skills** (`SKILL_SURFACE_WARNING_THRESHOLD = 15`).

## Decision

### 1. Multi-run Jump-1 trigger eval (`trigger-eval-cases.json`)

- `muro/evals.py` adds `TRIGGER_CASES_FILE = "trigger-eval-cases.json"`,
  `TriggerMaterial`, `trigger_material`, `validate_trigger_cases`,
  `prepare_trigger_eval(project_root, output_dir, *, runs=1)` and
  `score_trigger_eval(project_root, decisions_path)`.
- `trigger_material` builds the exact outer-turn host surface — the composed
  `system_prompt` (`injected_text`) and exposed skill metadata (`name` +
  `description` of each discovery entry and the umbrella, using the same
  generators as `muro/adapters.py`) — bound by a SHA-256 `surface_digest`.
  Internal capability bodies, `ROUTER.md`, `expect` and `why` are never exposed
  in `PROMPT.md` or `contexts.json`.
- Each authored case declares `id`, `task`, `expect: {"action": "invoke|abstain", "skills": [...]}`
  and optional `why` and `alternatives`. `invoke` requires nonempty known skill
  names; `abstain` requires `skills: []`.
- `score_trigger_eval` accepts single-run (`{"decisions": {...}}`) or multi-run
  (`{"runs": [{...}, ...]}`) files under either blind opaque or legacy authored
  IDs, validates exact `task` and `surface_digest` binding, compares skill sets
  order-insensitively, and reports:
  - `runs`, `total`, `passed` (cases passing across every run), `surface_digest`;
  - `in_scope_total`, `in_scope_trigger_rate`, `zero_load_count`;
  - `out_of_scope_total`, `out_of_scope_avoidance_rate`, `over_trigger_count`;
  - `unstable_cases` (cases passing some runs and failing others) and per-run
    `failures`.
- `muro/cli.py` adds `--trigger` (and `--runs N` on `prepare`, rejected without
  `--trigger`) to `muro eval prepare` and `muro eval score`.
- `tests/fixtures/package/trigger-eval-cases.json` provides a neutral 5-case
  reference suite covering single-area triggers, a multi-area trigger with
  umbrella alternative, and two topical-overlap abstention cases.

### 2. Anti-"black-hole" umbrella narrowing and Task–Skill Alignment

- `muro/adapters.py` (`_skill_description`): when a package declares
  `entries.json` (`entries` non-empty), the umbrella `<command>` skill
  description is scoped explicitly as a multi-area fallback (`"<Name> multi-area
  coordinator: use only when work spans several <command>-* skills or fits no
  single area; for one area invoke that <command>-* skill instead."`), while
  preserving `absorbs` naming and the 1,024-character cap. Packages without
  `entries.json` keep their existing umbrella wording unchanged.
- `prompts/harmonizer.md` forbids vague catch-all phrasing ("black-hole skills")
  in `entries.json` and `plugin.description`, requires descriptions to anchor to
  concrete user goals and deliverables rather than internal procedure jargon
  (Task–Skill Misalignment), and documents optional `trigger-eval-cases.json`.
- `prompts/review.md` adds **Anti-black-hole and trigger alignment** as an
  auditable review criterion; overly abstract catch-all descriptions or a
  trigger suite lacking abstention cases are findings.

### 3. Concise turn-local reminder and active state anchoring

- `muro/system_section.py` adds two data-only helpers:
  - `turn_reminder(plugin, capabilities, entries)` — a concise one-line reminder
    naming the package's skills and the trivial-edit skip rule (empty when a
    package has no capabilities).
  - `active_state_anchor(state_dir, name)` — reads `<state_dir>/state.json`
    under EAFP and returns a one-line anchor (`map_id`, task excerpt, plan
    steps, recorded output count, `resume`/`amend` cue) only when
    `map_status == "active"`.
- `muro/runtime.py`:
  - `Coordinator._step` attaches a compact `state_anchor` object (`map_id`,
    `task`, `current_step`, `completed_steps`, `remaining_steps`) to every
    mapped step and `resume` payload.
  - Adds the `turn-reminder` CLI action with `--hook-event UserPromptSubmit`
    (Claude Code `hookSpecificOutput` JSON) and `--hook-event PreInvocation`
    (Antigravity `injectSteps` JSON; resolves project directory from hook stdin
    `cwd` when `--project` is omitted).
- **Zero-subprocess in-process hosts (always active when capabilities exist):**
  `muro/adapters.py` passes `reminder=turn_reminder(...)` to:
  - `muro/native_policy.py` (`write_pi_adapter`): writes `reminder.md` and
    populates a separate `muro_reminder_<slug>` section inside
    `before_agent_start` (reading `.<slug>/state.json` in-process), leaving the
    static `muro_policy_<slug>` prefix untouched.
  - `muro/native_policy.py` (`write_opencode_adapter`): writes `reminder.md` and
    appends a deduplicated turn reminder (+ in-process state anchor) on
    `context` and `generate` hooks after the static `policy` part.
  - `muro/hermes_adapter.py` (`write_hermes_adapter`): writes `reminder.md` and
    registers an in-process `pre_llm_call` hook firing on follow-up turns
    (`conversation_history` non-empty) or immediately when an active map exists,
    serializing `plugin["slug"]` and `plugin["name"]` safely via `repr`.
  Direct calls to all three adapter functions with the default `reminder=""`
  remain byte-for-byte identical for backward compatibility.
- **Subprocess hosts (explicit opt-in via `plugin.turn_reminder: true`):**
  - `muro/core.py` (`validate_plugin_identity`) validates optional
    `plugin.turn_reminder` strictly as a boolean.
  - `muro/delivery.py` (`claude_code_hooks`, `antigravity_hooks`) registers
    `UserPromptSubmit` / `PreInvocation` calling `muro.py turn-reminder` only
    when `turn_reminder=True`, avoiding N-subprocess/turn latency when many Muro
    plugins are installed together unless explicitly enabled. Codex is left
    without an extra hook to avoid unnecessary `/hooks` re-trust prompts.

### 4. Harness skill-surface budget warning in Muro Sync (`> 15` skills)

- `crates/muro-registry/src/service.rs` defines
  `SKILL_SURFACE_WARNING_THRESHOLD = 15`, `artifact_skills(artifact_dir)`
  (counting real subdirectories under `skills/` that contain a `SKILL.md` file),
  and `record_target_surface(...)`.
- During `plan`, for every unblocked target whose active listed plugins expose
  more than 15 skills in total (including single-plugin plans involving a
  contributing plugin), Sync emits:
  - a human-readable warning in `plan["warnings"]` stating total count,
    threshold and per-plugin breakdown;
  - a structured record in `plan["surface_warnings"]`:
    `{"target_id", "exposed_skills", "threshold", "by_plugin": [{"plugin_id", "name", "skills"}]}`.
- The warning is strictly non-blocking (`blockers` stays empty) so owners keep
  full control while seeing cross-plugin surface dilution before syncing.

Amendment of 2026-12-04. The owner read the note of the Sync page with eight
plugins on three harnesses, all in sync: three lines that differed only in the
harness name, under "Sync is not blocked. Review overlaps or exposed skill
counts to keep automatic activation reliable." ("che senso hanno? quale valore
aggiunto o utilità?", "dirmi che il sync non è bloccato, che senso ha se che il
sync sia attivo è proprio lo scopo per cui muro è stato sviluppato?", then "gli
avvisi devono essere veri warning", "non del tipo 'hey ciao sto
funzionando!'"). So a warning is said only when there is something to decide.
The threshold stays 15 and the warning stays non-blocking.

- A count the person already synced is their choice, not a warning. `plan`
  compares what the harness exposes now (the installed copies of the listed
  plugins, and what is installed outside the list) with what it will expose
  after the plan, and records a surface warning only when the plan raises the
  count and the result is above 15: a new plugin, a plugin switched on again,
  an update with more skills. Once the plan is applied the next plan says
  nothing. The record in `surface_warnings` gains `installed_skills`.
- Where a harness keeps its copy of a plugin in a form that is not a folder of
  skills, the installed copy is taken to hold what the build holds: an update
  that only adds skills is then not seen there.
- `plan["warnings"]` holds one sentence for the harnesses that change alike
  (`surface_messages` in `crates/muro-registry/src/service.rs`), not one per
  harness. It says the change, who brings it, what it costs and what lowers
  it: "Claude Code, Codex CLI and Antigravity CLI each go from 41 to 49 skills:
  … Above 15 a host picks the right skill less often. Sync fewer plugins to a
  harness, or harmonize a package into fewer, wider entries."
- The note of the Sync page adds no sentence of its own: it no longer says that
  Sync is not blocked.
- The overlap warnings are unchanged: two plugins that answer for one skill is
  a state that stays wrong until the list changes.
- The same holds for the page's own note (the owner, same day: "anche il green
  everything in sync occupa spazio inutile", "perché non dovrebbe essere in
  sync?", "al massimo aggiungi un semaforo segnalatore", "nella toolbar, o status
  bar"). In sync the Sync page draws no note: the chip *In sync* of the status
  row says it, there as on the other pages (`noteShown` in
  `apps/desktop/src/pages/sync/words.ts`). The note stays for every other
  state, a check and an apply under way included.
- The owner then asked for the page's state and warnings to be reviewed with
  the design package of the suite ("Usa muiux"). What changed, each for a reason
  of that review:
  - The sentence names the plugins that add skills and by how many ("…each go
    from 41 to 49 skills: A adds 1 and B adds 7"), not every plugin of the
    harness with its count: the cause is read, not worked out. Each entry of
    `by_plugin` gains `installed_skills`, so the whole list is still on record.
  - The overlap warnings keep their cases and say them in plain words with what
    to do: "X and Y both replace Z, so a host has more than one answer for the
    same request. Keep one of them on this harness." and "Z is still installed
    beside X, which replaces it, … Uninstall Z there, or switch it off." The
    words "co-authoritative skill overlap" are gone.
  - The note's title says what is at stake, *A host may pick the wrong skill*,
    on the page and in the review sheet (`WARNINGS_TITLE`), never a count. One
    warning is the note's sentence, several are its list.
  - The sync note, the harness note and the warnings are one group, closer to
    each other than to the heading and the table.
  - What a check finds is told to a screen reader: the head of the page and
    that group are one polite live region that stays for the page's life. The
    notes are still not alerts, which would be read again at each return to
    the page. No screen reader was run: what is told was read from the changes
    inside the live regions in a browser.

## Rejected alternatives (invariants preserved)

- **Extending `eval-cases.json` instead of a separate `trigger-eval-cases.json`:**
  rejected to preserve 100% compatibility with existing packages and keep Jump-1
  (outer surface, skill list only) cleanly separated from Jump-2 (internal
  capability catalog).
- **Default-on subprocess `UserPromptSubmit`/`PreInvocation` hooks on Claude Code
  and Antigravity:** rejected because mounting 5+ Muro plugins on one harness
  would spawn 5+ Python subprocesses on every turn. Opt-in `plugin.turn_reminder`
  gives owners the lever per package while zero-subprocess hosts get it for free.
- **Hard Sync blocker above 15 skills:** rejected; a soft warning informs the
  owner without preventing deliberate multi-plugin setups.
- **Python semantic heuristics or similarity thresholds for black-hole detection:**
  rejected under ADR-0003/0008; AI harmonization, review, and blind multi-run
  trigger evals own semantic judgment.

## Consequences and cost

- **In-process reminder overhead:** one short line (~140–240 chars) plus an
  optional one-line active map anchor (~140 chars), with zero extra subprocesses
  on Pi/OpenCode/Hermes and without mutating static `policy.md` prefixes.
- **Subprocess reminder overhead:** zero by default; 1 lightweight Python
  invocation per turn per opted-in plugin when `plugin.turn_reminder: true`.
- **Sync `plan` payload:** adds `surface_warnings: []` alongside `warnings` and
  `overlaps` (fully backward-compatible with existing desktop deserialization).

## Verification

1. **New Python suite (`tests/test_semantic_activation.py`):** 18/18 passed
   (umbrella narrowing, prompt checks, trigger case validation, blind Jump-1
   preparation, multi-run zero-load/over-trigger/instability scoring, CLI
   end-to-end, `plugin.turn_reminder` bool gate, `state_anchor`, Claude Code
   `UserPromptSubmit` & Antigravity `PreInvocation` stdin `cwd` envelopes,
   opt-in vs default builds, and real Node/Python boundary execution of Pi,
   OpenCode and Hermes in-process reminders).
2. **Eval & coverage check:** `pytest tests/test_semantic_activation.py tests/test_eval_blind_ids.py tests/test_eval_intents.py --cov=muro.evals --cov=muro.system_section`
   → `60 passed` (`muro/evals.py` 91%, `muro/system_section.py` 96%);
   `tests/test_hermes_policy.py` + `tests/test_delivery.py` → `54 passed, 2 skipped`;
   `ruff check` → `0` errors on all modified core modules and new tests (`muro/cli.py`
   retains 2 pre-existing untouched E731 lambdas).
3. **Rust suite (`cargo test -p muro-registry`):** all passed (`0 failed`: 63
   unit + 4 instructions + 17 projects + 84 service, including
   `plan_warns_without_blocking_when_harness_exceeds_skill_surface_budget`
   verifying exact boundary 15 vs 16, non-`SKILL.md` exclusion, breakdown, and
   single-plugin scoping); `cargo check -p muro-registry --tests` clean and 0
   clippy warnings on new lines.
4. **Skipped at owner's request:** the full ~1,959-test `python -m pytest -q`
   suite was cancelled by the owner (`"skippa suite"`) at ~35% progress, where
   1 failure had appeared at ~31% and has not yet been isolated; an independent
   review subagent was also interrupted by a server restart before finishing.

## Not done

- **Triage the 1 failure observed before skipping the full `pytest` run:**
  identify and fix any existing test affected by the narrowed umbrella
  description or in-process `reminder.md` output in full release builds.
- **Independent review & live-host Jump-1 trial:** run a fresh review pass and a
  live multi-run Jump-1 trigger trial (`muro eval prepare --trigger --runs 3`)
  on real hosts (Claude Code, Antigravity, Codex).
- **Desktop UI display:** surface `plan.surface_warnings` alongside
  `plan.warnings` and `plan.overlaps` in `apps/desktop/src/types.ts` and the
  Sync screen.
- **Re-harmonization of external `.mp` packages:** existing packages adopt the
  anti-black-hole prompt rules and optional `trigger-eval-cases.json` on their
  next harmonization or review.
