---
adr_id: ADR-0043
version: 1
title: Structured coordinator calls and user-local workflow state
status: Proposed
author: Codex
scope:
  paths: [muro/adapters.py, muro/runtime.py, muro/mcp.py, muro/coordinator_server.py, muro/state_location.py, muro/native_policy.py, muro/hermes_adapter.py]
  modules: [muro.adapters, muro.runtime, muro.coordinator_server, muro.state_location]
  domains: [runtime, delivery]
governs_symbols: [state_directory, import_legacy_state, serve_tools, write_adapters]
depends_on: [ADR-0013, ADR-0033, ADR-0042]
created_from_task: project-clean-coordinator
proposed_on: 2026-12-03
accepted_on: null
---

# Project-local work, user-local coordinator state

A packaged capability exposes one MCP tool named `coordinate` on its plugin-specific coordinator server. It takes the project path, the action and its typed arguments. The CLI and MCP call the same runtime. Both accept the decision and step data directly. For a CLI that needs a file, use a unique temporary file outside the project and remove it after the call.

The default location for workflow state is the user's local application data on Windows or XDG state directory on other platforms. The lookup key includes the canonical project path, the filesystem identity of the directory and the plugin slug. In a Git checkout it also uses the nearest `.git` entry's filesystem identity and a digest of its Git-file contents or of the local config's URL declarations. Changing these declarations selects a separate state directory. Commits and branch switches keep the same key. Pi and OpenCode read the same key in-process.

The coordinator imports existing project-local workflow state on first use and retains the original directory. If a legacy writer exited while holding its lock, `unlock --token` can recover the lock before the next import. Profile state from the unpublished path-only prototype stays in place. Its path alone cannot establish which checkout created it.

A package containing only session policy needs no coordinator server. A skills-only install uses the CLI fallback.

For a package with capabilities, the build reads the selected runtime's integer `COORDINATOR_PROTOCOL` declaration and checks that its transport and state modules are present before registering the tool. A package with an older runtime override must update that override or use the factory runtime.

Claude Code, OpenCode, Codex, Antigravity, Pi, Hermes and VS Code Copilot share one acceptance criterion. Using a plugin creates zero coordination files in the consumer project, including hidden files. Each native client must demonstrate both a direct request and a workflow resumed in a fresh session. The resumed workflow keeps its map ID and previously submitted evidence. Compare the project tree before and after each run, including ignored paths. For cross-host resume, use the same project path, user state location, plugin slug and compatible catalog digest.

Discovery returns short descriptions, with routing details available on focus. The selected capability body travels in the tool result. To quantify token savings, compare MCP and CLI runs on the same host, model, task and plugin version, recording input and output tokens for each.

## Amendment of 2026-12-04: what whole jobs in live sessions found

Owner, 2026-12-04, after whole jobs were run in live Claude Code sessions on the packages built with Muro and their
defects were first corrected in the packages' own repositories: "è lì che devi assolutamente sistemare il motore.
Quello è il vero fix, non il fix a mano di queste repo". The defects below were in what the runtime answers and in
the skill it generates, so they are corrected here. The evidence is in
`docs/verification/2026-12-04-coordinator-live-jobs.md`.

1. **Every answer carries the call that follows it.** Claude Code loads the schema of a plugin's tool only when the
   tool is first used, so the host called `coordinate` from the skill's text, and the text gave launcher lines only.
   A catalog answer, a `direct` answer, a step and the final checks now carry the arguments of the next tool call
   (`submit_arguments`, `submit_check_arguments`, `submit_complete_arguments`) with the values the runtime knows
   filled in and the host's own marked `<…>`. The launcher line `submit` stays beside them. The generated skill gives
   the argument form of each action before the launcher examples, which remain the fallback. Each argument of the
   tool has a description.
2. **A wrong call says what to pass.** A call without `project` answered `KeyError: 'project'`. It now names the
   argument and what it holds; an unknown argument is named with the ones the tool takes.
3. **One meaning, two spellings.** A decision or step data sent as JSON text is read as the object it spells. An
   output handed over as an object or a list is recorded as its JSON text. Outputs stay text in the map, and an
   empty, numeric or missing value is refused by name. Python reads a spelling here; it judges nothing.
4. **An area lists tools by name.** A capability in focus through a discovery entry's name comes with every field
   and with each tool as `{name, required}`. What the capability uses the tool for comes with its step, and before
   that when `focus` names the capability by its own id. The choice among an area's capabilities did not use those
   texts, and they were the larger part of an answer the host refused to keep inline (73,747 characters for three
   areas of a package with 78 capabilities). The digest is computed on the whole catalog as before.
5. **The capabilities to judge are named.** Both models tried left out the `needs` judgment of a capability selected
   alone whose prerequisite did not apply. A catalog answer lists, in `needs_to_judge`, the capabilities it shows
   that declare conditional prerequisites, with those prerequisites, and the refusal shows the judgment to add. The
   judgment stays the AI's and stays required (ADR-0012).
6. **A refinement after the last step.** `--amend` on a completed map now says to repeat the plan call without it,
   which starts a new map, and how to keep the outputs that still hold.
7. **The skill says where the method is.** The smaller model loaded a skill and then did a short task by hand,
   reasoning that the file was too small for the coordinator. The generated skill now states that it holds no method,
   that the method comes with the step, that size is no reason to skip the calls, and what a task for one capability
   costs: two calls to reach its instructions and one to hand its result over.

Cost per task: `submit_arguments` adds about 300 characters to a step and about 500 to a catalog answer, where it
repeats the task text twice. The skill text grows by about 2,100 characters (17,966 to 20,060 for one package),
read once in each session that invokes it. The tool's schema grows from 1,063 to 2,413 characters on hosts that
load it at the start of a session. In return an area answer of the largest package measured is 7 to 43 percent
smaller, and three of its areas together went from 73,330 to 40,306 characters; an answer of a small package, whose
tools carry little text, grows by the characters of the next call.

Not changed: a check with no declared condition still refuses `not-applicable` (ADR-0018); whether such a check
needs a condition is a judgment of the package's harmonization. The coordinator protocol number stays 1, since
nothing was removed or renamed.

## Amendment of 2026-12-05: work in the current checkout

The host works in the current checkout and reuses its installed dependencies and valid build outputs. When the user
explicitly requests an isolated checkout, the host uses a Git worktree. A task creates one directory in system temp only
if a tool needs scratch files. When the task ends or fails, the host removes only the scratch files it created in that directory.

For an isolation request, the host reuses the Git worktree already assigned to the task. If it needs a new worktree, it
creates one with its native Git worktree tool when available, falling back to `git worktree add` when it lacks that tool.

By default, the coordinator stores its metadata under `workflow-state/` in the current worktree's Git metadata directory.
For a directory without Git, it uses a per-user workflow state directory under system temp. The project identity, plugin slug and existing
explicit state directory override still identify independent workflows. An ordinary checkout gains no new tracked or
untracked project files for coordination. In-process reminders read the same location.

Confirming a new or revised map replaces the saved map. Explicitly preserved evidence is carried into the replacement.
Catalog and input lookups read previous state in place. On resume or the first state write, the coordinator can import
`state.json`, `map.md` and `context-outputs.json` from the exact previous profile entry or the project's legacy plugin
directory. The old directory and any historical copies remain available in their original location.

## Implementation update of 2026-12-12

On the first completion of a map, both completion paths reconcile direct handoffs under the
existing writer lock. Only keys previously saved directly are eligible for replacement. A single
producer must have at least one passing check, with any remaining checks passed or inapplicable,
and a consumer must declare the key in `reads`. Otherwise the superseded direct value is removed.
Instance-qualified results remain in the map. Unrelated direct values survive. Repeating completion
leaves subsequent direct writes intact. The host still judges whether an input applies to a new brief.

## 2026-12-12 · Scope of recorded outputs

A new request receives saved outputs through its declared `reads`, including
when the request opens a map. A direct receipt contains only the outputs just
written. Ordinary steps within one map retain the earlier shared context.
A producer can declare `restricted_handoff: true` to limit each output to its
declared readers there too. Repeated producers keep their qualified keys.
The restriction is bound to the catalog digest and applies on resume.
The coordinator controls context supplied to a step. Files and previous chat
turns remain subject to the host's permissions. Empty JSON arrays and objects
are refused consistently across both text and structured transport.

Amendment of 2026-12-12, after the adversarial verification of the scoped handoff: a capability's own
outputs count as read by it. The saved values a capability receives are those whose key is in its
`reads` or in its `outputs`, on a direct step, a map step, a resume and a native `inputs` call alike, so
"revise last week's document" hands the producer its own saved result again, as 0.0.11 did. Listing an
own output in `reads` stays refused, because it is implicit. Within a map the same rule decides which
outputs of a restricted producer a step gets: a repeated restricted producer receives its earlier
instance's results. Because every producer reads its own outputs, map completion now refreshes an
existing saved key with a reusable result (one producer, not instance-qualified, at least one passing
check and the others passed or inapplicable) whether or not another capability reads it; a superseded
value that is not reusable is still removed. A text output carries content only if it is not empty
after trimming and, when it parses as JSON, holds at least one non-empty string, number or boolean
at any depth: `[{}]`, `[[]]`, `""` and `null` are refused like `{}` and `[]`, on both transports,
while Markdown such as `- [ ] write tests`, `0` and `false` are content. Saved direct values that
carry none are no longer handed to readers; their keys stay saved, so a map's checked result still
replaces them at completion. On the native path the generated skill has the host call `inputs` for a
link marked to load saved inputs and also to revise a result the same procedure saved before. The
store lab accepts a later instance of a restricted producer with or without its earlier instance's
results, because the carried runtime answers and one from 0.0.12 withholds them. `map.md` stays the
progress record that every step can open: a restricted producer's outputs appear there as a
placeholder, and `state.json` keeps their values. Capability bodies read earlier outputs only from
`recorded_outputs`.
