---
adr_id: ADR-0040
version: 1
title: Runs of a project that spend nothing, and AI runs that say what they do
status: Proposed
author: Claude Code
scope:
  paths: [muro/repin.py, muro/sources.py, muro/factory.py, muro/release.py, muro/project_work.py, muro/cli.py, crates/muro-desktop-runtime/src/project_jobs.rs, crates/muro-desktop-runtime/src/jobs.rs, crates/muro-desktop-runtime/src/lib.rs, crates/muro-registry/src/sources.rs, apps/desktop/src/pages/project, apps/desktop/src/pages/sync/SyncTable.tsx, docs/cli.md, AGENTS.md]
  modules: [muro.repin, muro.sources, muro.factory, muro.release, muro.project_work]
  domains: [projects, desktop, pins]
governs_symbols: [repin, rewrite_references, inspect_packaged_source, builds, prepare_inputs, change_args, rebuild, run_agent, activity, spent]
depends_on: [ADR-0009, ADR-0032, ADR-0034, ADR-0039]
created_from_task: antigravity-install-of-an-old-project
proposed_on: 2026-11-29
accepted_on: null
---

# ADR-0040: Runs of a project that spend nothing, and AI runs that say what they do

- **Status:** Implemented (2026-11-29), owner request.
- **Context:** The owner could not install a package on Antigravity CLI with Muro 0.12.0. Its project file had been
  built on 2026-11-28 at 10:23, before the Antigravity adapter (Muro 0.11.10, 21:22 the same day), so it carried no
  `adapters/antigravity`; Sync showed a dash ("not selected") and said nothing of why. The only way to a new build was
  an AI run, and the AI run could not succeed: two inputs pinned to their upstream's latest commit had moved, the
  build refuses a `head` pin that is not the upstream HEAD (ADR-0009), and Move pin moved one input per run. The run
  the owner started, Harmonize again, showed only "In progress" for minutes, because Claude Code was run with
  `--output-format json`, which prints nothing until the end. The owner: "la ux è una tortura", "Harmonize Again mi
  consuma anche crediti quando forse non mi servirebbe", "fixa tutto". Asked whether Muro may move a pin by itself
  when the selected files, LICENSE and NOTICE are identical, the owner answered "fixa tutto".

## Decision

1. **A pin moves without an AI when the move is bookkeeping** (`muro/repin.py`, `muro repin`): the new commit holds
   byte for byte every selected file, the license file and the NOTICE beside it, and adds no file outside the
   selection except under `excluded_paths` (judged with its folder at intake). Then nothing the AI judged changed and
   nothing new waits to be judged. Anything else is the AI's re-pin procedure, with the reasons. A source that ships an
   MCP server is never moved here (its tools were judged on its commit, ADR-0033), nor a `static` pin. Python compares
   object ids and rewrites the commit where the package names it; it decides nothing about what a difference means.
2. **Before any change run of a project spends anything, the runtime checks the inputs** (`prepare_inputs`, phase "Checking
   the inputs against their upstreams"): every input the build would refuse (a `head` pin behind its upstream, a
   release whose tag moved), apart from those the run itself moves or removes, is moved mechanically when it can be;
   one that cannot stops the run before the AI starts, naming the inputs, the first reason of each and the fix
   ("Move pin… on X, with the others ticked"), and saying nothing was spent. An upstream that cannot be read stops
   nothing: the build says.
3. **Move pin takes several inputs** (`moves: [{input, to}]`). The dialog reads the upstreams as it opens and ticks,
   unremovably, every other input the build refuses at its old pin; a release that is only behind is the person's
   choice. Each pin that moves mechanically does; the AI is given only the rest, and told which pins Muro moved. A
   Move pin whose inputs all moved mechanically runs no AI.
4. **Rebuild** (`rebuild_project`, More → Rebuild…): the installed Muro builds the same package again, with no AI,
   no budget and no network, from the `.mp` file's own pinned `inputs/<id>/` copies (`muro project commit
   --packaged-inputs`, `inspect_packaged_source`). Every local check (license template, `license_section`, SPDX,
   `media_paths`, `excluded_paths`, `intake_only_paths`, `notice_paths`, helper imports, catalog, delivery, entries)
   still runs on those copies, while upstream `head` movement (including new unread files outside the selection)
   never blocks a Rebuild; `--packaged-inputs` refuses any source whose pin, selection, license or omissions changed.
   The version moves by a patch (a harness takes a new build only under a new version), and the changelog says
   "Rebuilt by Muro <version> without an AI run" and, counted by the factory, the harness builds the new release
   adds ("Adds the build for antigravity."). It needs no coding agent.
5. **A missing build is said where it is seen.** In Sync, a plugin from a project file without the build of a harness
   is "Not built" (never the dash of "not selected": Muro builds every harness, so an earlier Muro made the file), with
   Rebuild named in its tooltip; the plan's reason says the same. The project page shows a notice "No build for …"
   with Rebuild beside it.
6. **An AI run says what it does and what it cost.** Claude Code runs with `--output-format stream-json --verbose`
   (adaptation and projects): the log grows as the run goes, the list of jobs carries `activity` (the last tool the
   agent used, or the last thing it said, and when the log last grew), and the run card shows it as "Now". The result
   event's `total_cost_usd` is the run's `cost_usd`, also when it failed; a saved run records it in `history.json`
   (`--cost`), and the Runs panel shows "Spent". The foot of a project says which actions are AI runs and which cost
   nothing.

## Consequences

- An old project gains a new host with one click, offline and at no cost, even when an upstream `head` pin has moved
  with new unread files.
- A run that would fail at its save fails before it spends; the cost of the check is one `ls-remote` per input and,
  for an input that is behind, two shallow tree-only fetches (no blob).
- A `head` pin behind its upstream now moves by itself in any run when nothing the intake read changed: that is what
  following the latest commit means (ADR-0009). Its move is recorded in the changelog by the factory ("Moves X from
  commit a to commit b."), and new upstream files are never absorbed without an AI reading them.
- Not decided here: estimating a budget before a run. The run card shows the real cost after the first run, which is
  the evidence for the next budget.

## Verification

docs/verification/2026-11-29-runs-that-spend-nothing.md.

## Amendment of 2026-12-04: a held source moves to a commit that is named

The Decision says a `static` pin is never moved here. Since the amendment of ADR-0009 of the same day a source
without releases is held (`pin: static`), so that sentence would leave most sources with no mechanical move at all.
It now holds only for a move nobody asked for: with no commit named a held source stays, and `muro repin <id> --to
<full commit>` moves it by the same comparison as any other pin, keeping it `static` at the new commit. The desktop's
Move pin does the same with the commit in its field. Record and results: ADR-0009, amendment of 2026-12-04, points 5
and 6, and `docs/verification/2026-12-04-sources-held-not-followed.md`.
