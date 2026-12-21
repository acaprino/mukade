## Scope

These rules cover package projects and their existing `.mp` format. Native plugin workflows live in the registry and use installed identities. Keep them independent of intake and harmonization. See [Mukade ADR-0010](../docs/adr/ADR-0010-native-plugin-orchestration.md).

## Product contract

The Mukade factory absorbs curated pinned skills/plugins into one multi-host
coordinator. **AI owns semantic classification** at intake, harmonization and
runtime. Never replace it with keyword lists, regex/substring task matching,
hardcoded domain taxonomies or an automatic coordinator fallback.
Intake and unification are performed by the host LLM, including comprehension,
knowledge synthesis, conflict resolution and placement in the decision graph.
Source order and matching role/name labels do not decide precedence or merges.
Preparation only supplies evidence; it is not completed AI intake/harmonization.
Record concise source-grounded reasons and unresolved gaps (ADR-0008).

Owner correction of 2026-11-11: a package's scope is set by intake and by nothing
else. Whatever the absorbed skills and plugins do, the generated plugin does, in
any domain (code, design, documents, anything a harness can run). Never ask
whether a package "should" cover a domain its sources cover, never hide an
absorbed capability from discovery, and never treat a domain as a pending
decision: to change the scope, add or remove a source (ADR-0015).

Owner rule of 2026-11-12: Mukade never alters absorbed content, meaning what a
source prescribes: its rules, numbers, conditions, exceptions and limits. The AI
chooses the form and the place of each part (capability, permanent policy,
hook, command). It may change what a source prescribes only to guarantee
harmonization and coexistence under the package's principles: two owners of one
output, contradictory rules of two sources, routing or activation that competes
with the coordinator, a step no host can run. Size, style and taste are never
reasons. Every such change is recorded with the collision that required it
(ADR-0017). Text that acts in every session (always-on) keeps the source's own
words, because nothing opens the original later.

Owner correction of the same day, after that rule was applied word for word
("hai preso troppo alla lettera"): "il contenuto si altera o addirittura si
rigenera tramite llm per creare l'hook, il prompt di ingresso o la descrizione
di selezione [...] ma poi se attivata va a fare riferimento alla sua versione
integrale, ed è integrale solo in relazione a ciò che serve". So there are two
layers. What selects and starts a capability (intent and entry descriptions,
the capability body as its entry prompt, hook text) is written by the host LLM
in its own words, compact, for this package. What the rule protects is the
substance: a generated text never drops, weakens, strengthens or invents a
rule, number, condition or exception of the source. Once activated, the body
sends the host to the packaged original, which stays whole and untouched, for
the parts the task at hand needs, named by file and section; it does not
require reading everything first and does not need to quote. Same message: a
selected file (a skill, a reference, knowledge, a script) the generated plugin
does not need is removed as a file and as a reference (`intake_only_paths`). The original wins
where the two differ, except for the differences listed with their collision
in `## Sources` under "Changes for coexistence (ADR-0017)". Name packaged paths
as the release lays them out (the factory drops `skills/<source-id>/`) and
never write the heading literal of the Sources section inside a step.

Owner decision of 2026-11-12: Mukade adds no limit of
its own on what an absorbed tool or command may send off the machine (a file,
a query, content to a provider), in any package. An earlier harmonization had
written "not unless the user asks" on three GenOffice commands with no source
behind it. The source's own statement of what leaves the machine is carried as
content, a tool's purpose may say that data leaves, and the host's permissions
and the user's instructions stay authoritative; intake, harmonization and
capability bodies never add a restriction the source does not state.

Owner correction of 2026-11-17 ("[il pacchetto] ha tutto!", "fai in modo che non
accada mai più questa perdita di tempo"): a source is absorbed with every file
its method uses at run time: its kit, its scripts, its checks, its gate, its
images. A capability that tells the host a part of its source is "not packaged"
and has it work by hand is a failed intake, not a disclosed limit, and a check
never passes because an omission was disclosed. The intake completes the file
selection from the evidence the factory prepares; the source check and the
build refuse a named file that is neither selected nor explained (ADR-0026).
Binary media is not refused for being binary (ADR-0027).

Owner question of 2026-11-18 ("controlla come viene usata la skill explain
anything html"): it was not used. The intake of 2026-11-11 had left it out of
its source, unread, as "served by explain-this", which starts on other requests
and makes another page. A skill is read before it is left out as a duplicate,
and the comparison goes in its `dropped` decision; only the owner narrows a
source without that reading (`prompts/intake.md`, ADR-0026 amendment). Absorbing
it was not enough either: a rule of the always-on policy ("Explain fully")
answered the same request in the chat. A text that acts in every session can
own a request that a capability also answers: harmonization names the one owner
there, in a marked line, and a live session checks it.

Owner correction of 2026-11-27, on a source that had been absorbed as one
capability nothing else used ("l'obiettivo era che venisse usato", "allora non
hai armonizzato bene", "altrimenti che razza di armonizzazione è"): "prima deve
capire a che serve, poi capire se è affiancabile o lavorare in sinergia con
altro", "o se è complementare", "o se è simmetrica", "o subordinate o in
dipendenza, sub o super", "e in che ordine", "deve fare uno studio accurato",
"producendo un report finale di intake per capire quali altri
nodi/plugin/skill sono complementari o simmetriche". So harmonization is a
study before it is a graph. Intake ends with a relations report (purpose first,
then how each capability stands to the others, and in which order), the
Harmonizer reads every pair of sources on every pass and gives each relation a
decision in a form the catalog already has, and a source that still works alone
is a finding shown to the owner, never a silent result. Finding two capabilities
alternatives for a whole piece of work does not end the study: one can still
supply a part of the other's. A link adds a handoff and never changes what a
source prescribes (`prompts/intake.md`, `prompts/harmonizer.md`,
`prompts/review.md`, ADR-0036). The AI judges; no Python rule finds a relation,
and nothing gates a package on the study yet.

Owner correction of the same day, watching a production session in which the host
had designed screens by hand until it was told to use the package, then ran one
capability for "È tutto troppo statico rigido quadrato", "Ma magari icone?": "Non
stai usando marionette al massimo", then "Ancora l'uso di marionette non è naturale
e soddisfacente". So a package is used for the whole result, on every turn, and
without talk of its mechanics. Classification is sized to the result the user
wants, not to the words of the request: a precise operation is one capability, a
result to make or make better takes every capability whose craft it needs. The
first call names every discovery entry the result needs (an entry's name in
`--focus` stands for its capabilities). A later request, or a part of a larger
task, that the catalog covers goes through the skill again, invoked anew, before it
is done by hand. Work the user asked for is confirmed in the classification call.
The host speaks of the work, not of plans, steps and records. A section of the
session text that governs a kind of work (code, replies) draws, in a marked line,
its boundary with the capabilities that do part of that work and names their
entries: its size rules (the smallest change) are not rules for how much of a
capability's work a result gets (`prompts/classify.md`, `prompts/delivery.md`,
`prompts/review.md`, the generated `SKILL.md`, ADR-0037).

Owner accepted the native path for an independent operation on 2026-12-05.
The host can select it from the generated skill, read its packaged capability,
apply the intent's checks and deliver its outputs. Saved inputs and required
handoffs still use the runtime. Prerequisites, stack constraints, active maps,
resumption and compound work go through the coordinated workflow above. A
custom runtime or classification prompt keeps its own workflow (ADR-0037 amendment).

Owner, the same evening: "ogni skill, ogni comando, plugin nuovo che viene generato
da questa armonizzazione deve avere una parte nel contesto in modo che sia
chiamabile", and "ogni plugin […] dovrebbero iniettare automaticamente
anche una parte di system prompt per guidare bene l'uso.". So
every release with a skill adds, before any session text its package declares and
through the same channel on every host, a "Mukade system" section written from the
package's data alone (`mukade/system_section.py`): each of its skills with the titles
of the capabilities it covers, and the rules to invoke them also inside a larger
task and on every later change, to name every area the result needs, to speak of the
work, and not to invoke an absorbed original. It is the one text a release
registers without `delivery.json` (ADR-0037, amending ADR-0016).

Owner correction of 2026-11-10: This directory contains the factory. The unified skills form
a separate package. Each package is a directory
(`sources.json`, `capabilities/`, `ROUTER.md`, `guide-examples.json`, its own
plugin identity). Owner, 2026-11-25 ("l'mp contiene tutto", "un push dell'mp scatena una nuova release", "non
repository aperte o scompattate"; ADR-0034): a package lives as a Mukade project,
one file `<slug>.mp` that carries that directory, its inputs at their pins, its
records and history and its built release. Its repository is a plugin store: it
holds the file and what `.github/workflows/project-store.yml`, called from the
repository's own ten lines, generates from it (the plugin folder, the root
marketplaces, the notes), and a push of the file is a release. No package lives
unpacked in a repository. `mukade factory project release` and **Release…** in the app
put the file there (`docs/project-store.md`). This repository holds no
package: the factory's tests use the invented one in `tests/fixtures/package/`.
Paths below that name those files are relative to a
package directory (a project's work folder, or its file unpacked). Keep package-specific knowledge (named dependencies, domain
rules) out of `mukade/` and `prompts/`. Prompts and the shipped runtime come from
the factory unless the package directory has its own (ADR-0011).

Read README.md, the package's ROUTER.md, the relevant capability files and
docs/adr/ADR-0003-ai-owned-intent-classification.md before changing routing.
ADR-0001/0002 document the original architecture; ADR-0003 records the requested
correction and its implemented contract (its text is not yet separately approved).
Preserve local user changes and check Git status before editing. No commit, push,
installation, publication or replacement of existing dist output without request.

## Architecture and ownership

- `custom-instructions/**/*.md` beside a package's `sources.json`: owner-authored
  UTF-8 input, including subdirectories, with no required frontmatter. The host
  LLM decides its meaning, scope, coexistence and delivery form. Filename and
  order never classify it. Preparations include exact snapshots and inventory;
  `delivery.custom_instructions` records `digest`, `files` and AI-authored
  `intake_only_paths`. Every file has a delivery decision with its exact relative
  path as `source`. One collection contributes one 6000-character always-on
  allowance. Changes, renames and removals require re-harmonization. Originals
  stay in the source package; only runtime-needed files ship, with `SKILL.md`
  renamed `SKILL.source.md`. The build receipt `custom-instructions.lock.json`
  permits that declared pruning at runtime, never at source validation. Preserve
  raw bytes across Git checkouts. See ADR-0024 and docs/custom-instructions.md.

- `sources.json`: source identity, pinned revision, license gate, selected paths,
  exclusions, runtime dependencies and source-specific intake goal. Optional
  `intake_only_paths`: selected files the intake AI read and that the generated
  plugin does not need at run time (their content is carried in the policy or in
  a body, or was dropped). They stay in the intake snapshot and are not packaged; a capability that
  points at one is rejected. The AI decides per file; Python only removes and
  checks (owner, 2026-11-12: a system prompt turned into capabilities does not
  also travel as a raw file; ADR-0016 amendment). Every source
  declares `pin`: `release` (with `release`, the published tag its commit must
  be), `head` or `static`. Owner rule of 2026-11-10: pin published releases, not
  an arbitrary commit. Owner rule of 2026-12-04: an upstream without releases is
  held at the commit that was read (`static`), which moves only by a reviewed
  re-pin; `head` is for a source the owner asks to follow commit by commit
  (ADR-0009).
  Accept sources with no declared license. Inspect the pinned files, package
  metadata and terms covering the selection. If none declare a license, omit
  `--license` and record `"license": "NOASSERTION"` in `sources.json`. Keep
  upstream notices. This records absence and grants no redistribution rights.
  Never use absence to override a declared, unreadable or unsupported license.
  For a declared MIT or Apache-2.0 license, verify the full text in the root
  `LICENSE` unless `license_path` names the file that licenses the
  source's own folder; that file covers only paths under its folder, and a
  license deeper than the verified one always needs review (ADR-0005, ADR-0006).
  Optional `license_section` (`{start, end, reason}`) declares the exact MIT or
  Apache-2.0 slice inside a multi-section `LICENSE` file; the slice is verified
  by the same template hash and only its notices enter `NOTICE.md`, while the
  verbatim `LICENSE` ships in `LICENSES/` (ADR-0038).
  Optional `notice_paths`: selected files that list the third-party notices of
  code a source bundles in a prebuilt file, which the gate cannot see inside.
  They must ship; the aggregated `NOTICE.md` points at each one. Declared at
  intake, never guessed from a file name (ADR-0025).
- `mukade/coverage.py` and `coverage.json` in the intake workbench: what the pinned
  commit holds outside `selected_paths` (`left_out`) and which of those files
  and folders the selected files name (`referenced`). Owner correction of
  2026-11-17, after a package built a flat page by hand because taste-skill
  travelled as 11 files of 1,631 ("[il pacchetto] ha tutto!"): a source is absorbed with every file its method uses at run
  time. The intake AI completes `selected_paths` from that evidence and has the
  intake prepared again. A capability never tells the host that part of its
  source is "not packaged", and no check passes because an omission was
  disclosed. Python resolves paths and counts; it never decides what is needed
  (ADR-0026). The gate: `check-sources` and `build` refuse an unselected file
  that a selected file names unless the source's `omissions` (`{paths, reason}`,
  AI-authored) explains it; `intake` and `init` do not gate, because the
  workbench is where the AI learns what is missing. Owner, same day, on being
  told the gate refused taste-skill's images by extension ("ma come può averle
  taste skill allora se non si potrebbero usare?", "fai in modo che non accada
  mai più questa perdita di tempo"): binary media travels when the intake
  declares it in `media_paths` after reading how the source licenses it, with
  third-party credits in `notice_paths`. The refusal by extension alone and the
  exclusion of a source's own downloader tools (ADR-0002) no longer hold
  (ADR-0027).
- `prompts/intake.md`: AI reads selected source skills, classifies all their
  supported outcomes and extracts capabilities with source-to-intent provenance.
  `prompts/harmonizer.md`: AI normalizes intent meanings, merges overlapping roles
  and defines alternatives/dependencies. `prompts/delivery.md`: AI decides the
  form each part takes (below). Preparation commands do not call an LLM.
- `capabilities/*.md`: ten frontmatter fields: id, role, when, after, outputs,
  checks, intents, tools, hooks, conflicts. `intents` is nonempty `{id, description, excludes}`
  data. Optional eleventh field `reads`: output keys of other capabilities used
  when recorded; AI-authored data flow for the guide, validated against producers,
  never a prerequisite. It also scopes handoffs: saved outputs reach a capability
  across requests only through its `reads` and its own outputs (implicit, never
  listed), and optional `restricted_handoff: true` on a producer gives its outputs
  inside a map only to those readers (ADR-0043). Optional twelfth field `needs`: conditional prerequisites
  `{capability, label, when, reason}`; `when` is plain language judged per task by
  the classifying AI, never by Python, which only requires a reasoned judgment
  for each and holds the plan to it. AI-written graph labels are 5 words at most
  (ADR-0012). `when` is only `—` or comma-separated stack constraints. Router rows must
  match the capability exactly, including ordered intent IDs in column six.
  Check scope (ADR-0018): with more than one intent, `intent_checks` maps every
  intent to the checks a step serving it answers, and every check belongs to at
  least one intent; the runtime asks a step only those and rejects any other.
  `check_conditions` gives a check that applies only in some tasks its case in plain
  language; the host may record it `not-applicable` with the reason, and no other
  check may be. Both are AI judgments at harmonization, never derived by Python. An
  `after` prerequisite has no AI-chosen intent, so its intents share one check scope.
- `ROUTER.md`: one table row per capability plus a short harmonization record;
  the 80-line cap counts text only, never table rows (ADR-0015 amendment).
- `prompts/classify.md`: the host AI interprets the runtime task and actual project
  context. `plan --compact --focus <ids>` gives those capabilities in full and
  the rest as a brief index, one group per discovery entry when the package has
  entries (a group names no skill; live run, 2026-11-14); `--brief` gives the
  index alone. Entry skills focus
  on their own capabilities, the umbrella starts from the index. `mukade/routing.py` validates its structured decision and expands only
  explicit prerequisites. `mukade/runtime.py` handles confirmation, state and evidence.
- `mukade/adapters.py` and `mukade/release.py`: every host's standalone skill folder
  includes runtime, router, capabilities, prompts and license notices. Test the
  packaged launcher outside the source checkout, not only Python imports.
  An adapter is installable with its host's own command: the Claude Code and
  Codex adapter folders are their own single-plugin marketplace
  (`.claude-plugin/marketplace.json`, `.agents/plugins/marketplace.json`), and
  each `INSTALL.md` ends with `## Install`: the command and what is active after
  it. Write a command there only after running it on the real host (owner,
  2026-11-12: what a package declares always-on is active by default once
  installed). Codex reviews a plugin's hooks in `/hooks` before running them;
  say so, never claim it away.
- `mukade/guide.py` and `mukade/guide.html`: every release generates an offline,
  self-contained `GUIDE.html` at its root and in every standalone host skill.
  Initially show only the responsive navigable graph and a few controls for
  paths, intents and reset. Open brief intent descriptions and details on node
  click; keep full catalog and commands available on demand. The one exception
  is the "API keys" panel of a package that declares `credentials` in
  `delivery.json` (variable names and what each unlocks, never a value): visible
  at once, ordered by `rank` alone, with the same names in each `INSTALL.md`
  (owner, 2026-11-24; ADR-0010, amendment).
  Render actual packaged metadata and source pins without losing exclusions,
  constraints, dependencies, alternatives, conflicts, outputs, tools or checks.
  Meaning and collaboration rationale remain AI-authored; rendering/filtering
  never classifies tasks or invents graph edges. Do not hand-edit or reuse a
  previous release's HTML (ADR-0010).
  Use the pinned Cytoscape.js bundle in `mukade/vendor/cytoscape/` for graph layout
  and navigation; verify its recorded hashes and preserve its MIT license. Embed
  it in the HTML rather than fetching a browser CDN. Keep semantic decisions in
  the AI-authored catalog and examples.
- `guide-examples.json`: required nonempty documented examples authored/reviewed
  by a person or host LLM, maintained with the catalog and packaged beside the
  guide. Validate explicit decisions with runtime rules and expand declared
  prerequisites only; never derive example meanings or selections by script.
- `entries.json` (optional): discovery entries the harmonizing AI authors, each a
  named group of capabilities with a sharp "Use when" description. The build
  emits one extra skill per entry that runs the same coordinator against the
  whole catalog, hidden from the slash menu on Claude Code. Python checks names,
  references, length and that every capability has an entry; it never groups
  capabilities or writes descriptions (ADR-0014). An entry's `absorbs` lists the
  names from `plugin.replaces` whose work it does, judged by the harmonizing AI
  from the sources; the build appends after the AI text a sentence naming them,
  and the umbrella says its entries name what it absorbs. A name delivered only
  as session policy has no entry (ADR-0019).
- `delivery.json` (optional) and `prompts/delivery.md`: what each part of each
  source becomes in this package, decided by the host AI at intake and reviewed
  at harmonization. Every decision has `{source, content, form, targets, reason}`.
  The `command` form also names its shortcut in `command`. A decision has form `capability`,
  `always-on`, `hook`, `mcp-server`, `package-tool`, `command` or `dropped`. The `always_on`
  session text (the contributing sources' own words plus marked coexistence
  lines; at most 6000 characters for each source with an `always-on` decision,
  owner rule of 2026-11-12: the limit is proportional to the intakes that go
  into it) and `hooks`
  wirings `{host, capability, event, matcher, run}`, with an optional `timeout`
  in whole seconds when the source declares one for its hook. Both preparations append the
  prompt. `mukade/delivery.py` checks shape, references, a decision for every
  source and that each form has something behind it, then emits only what the
  document declares; it never chooses a form (ADR-0016). A validated always-on
  package can have no capabilities: header-only router, authored no_match guide
  examples, no entries and no discoverable SKILL.md. The policy and delivery
  declarations participate in catalog_digest and are supplied to routing evals.
  Owner, 2026-11-21, on a source whose skills call the tools of a server it
  ships: the server is
  absorbed with its source. The intake selects the files it runs from, and
  `mcp_servers` declares it once, host-neutral, as `{name, source, run}` with
  an optional `env` for its own packaged files (never a secret). Each adapter
  writes the form its host reads: `.mcp.json` (Claude Code), root `mcp.json`
  (Codex), `pi.registerMcpServer` in a second extension (Pi), `ctx.mcp.transform`
  (OpenCode) and, because Hermes ignores `mcp.json` beside a native
  `plugin.yaml`, a portable package `adapters/hermes-mcp` with its own copy of
  the serving source's files, licenses and notice. A server's program is a
  command on the host and its packaged files are arguments; it names only
  files under `scripts/<its source>/`, and the build refuses a path outside
  that folder or one the release does not carry. A server the source only calls and does not
  ship stays a runtime dependency. Python never chooses a name or a host
  (ADR-0030).
  Owner, 2026-11-23 (ask how to handle any MCP servers):
  a package may have one MCP server of its own. `package_server` declares it as
  data, `{name, children, tools}`: `children` are `mcp_servers` entries it starts
  itself, and a tool either forwards to a child's tool, keeping its name,
  description and schema, or runs a packaged command from an argv template, with
  no shell. `server_choice` records the owner's answer, `{asked_on, answer,
  given_on}`, and the form `package-tool` marks a command served as a tool.
  Owner, 2026-11-24: servers are harmonized like plugins. The Harmonizer AI
  records `server_review` in `delivery.json` (every tool and command it
  compares, each with its `effect` and its fate, and a judgment with a reason
  for every pair that overlaps), and the owner is asked only about the tools
  that write or send which a package server serves or leaves out; the AI decides
  the rest, with a reason on record and the list shown to the owner, and
  never proceeds on its own choice for a tool that writes or sends; with no
  owner to ask it writes `server_review` and no `package_server`. A doubt is
  `undetermined`, which counts as writing or sending. Every caller checks the
  shape and the closure; only `build` refuses a package that declares a server
  or a package server without `server_review`, one judged on another commit,
  and a package server whose answer is missing, does not cover a source its
  gated tools use, was given on another commit of a serving source, or does not
  show every tool that writes or sends which it serves or leaves out (ADR-0033,
  amendment of 2026-11-24). One generic program
  serves any declaration (`python mukade.py tools-server`, reading
  `package-server.json`), and Python never chooses a tool, a child or the
  number of servers. Only Claude Code registers it for now: every other host
  registers the absorbed servers as before until it is run live (ADR-0033).
  Owner, 2026-12-05: a
  package may ship commands the user types. The harmonizing AI declares them
  in `commands` (`{name, description, task, capabilities, reason}`, optional
  `argument_hint`), starting from the commands a source ships, and a decision
  with form `command` names the shortcut in `command` and records what the source
  command became. A name starts with the plugin's command and a hyphen, has at most
  64 characters, and cannot be an entry name or a known host built-in. A command is
  a shortcut: the build writes its body, which hands its task and the words
  typed after it to the umbrella skill with its capabilities in `--focus`. It
  is written where a host has a form the model is not offered (Claude Code,
  Codex, VS Code Copilot, Pi, OpenCode); Hermes and Antigravity carry none, and
  each `INSTALL.md` says what is typed or why there is nothing. Only Claude
  Code ran one live (2026-12-05); the other four forms were read, not run.
  Python checks shape and names (`mukade/commands.py`), never which commands a
  package has (ADR-0044).
- For new harmonizations read `prompts/test-designer.md`, derive expectations
  from the pinned inputs first and run `mukade factory eval check`. Pair each intent
  with a nearby exclusion. Exercise invocation, abstention, follow-ups,
  topic changes and source-defined exceptions. Record the contrasts and
  session cases in `context-eval-cases.json`. Use `mukade factory eval prepare --context`
  for blind sessions and `mukade factory review --adversarial` for independent review.
  Keep authored cases, deterministic replay, simulations and actual installed
  behavior distinct. Legacy projects can be opened without these suites.
- `eval-cases.json` (optional for legacy or policy-only projects): AI-authored requests with expected status and
  ordered capabilities. Use `expect.selections` to test the actual operation
  when a capability serves several intents or depends on a conditional prerequisite.
  `--prepare-eval` gives the host AI rules, catalog and
  contexts without the expectations; `--score-eval <decisions.json>` validates
  and compares. Python never classifies a case (ADR-0015).
- `trigger-eval-cases.json` (optional for legacy or skill-free projects): AI-authored Jump-1 outer-turn activation
  cases (including user-perceived symptom and frustration complaints with no
  technical deliverable verbs) tested with `mukade factory eval prepare/score --trigger`
  for one package or `--trigger --fleet <pkg_or_mp ...>` across a multi-plugin
  Fleet Surface under a skill budget (`mukade/fleet.py`, `mukade/evals.py`;
  ADR-0042, ADR-0045). In Mukade Sync (`../crates/plugin-registry/src/fleet.rs`), active
  Mukade plugins on a harness share one deterministic `# Mukade system` block (a
  delimited `<!-- mukade:system:begin --> ... <!-- mukade:system:end -->` section in
  `<CODEX_HOME>/AGENTS.md` on Codex with `session-context` hooks stripped; the
  alphabetically first active updatable Mukade plugin on the other five Sync
  harnesses) and uniformly fold multi-entry Mukade plugins to `<command>` in
  derived staged artifacts above 15 model-visible skills without mutating `.mp`
  archives or `project-cache` (ADR-0045, `GLOSSARY.md`).

## Tools, hooks and execution

Catalog logical tool requirements with purpose and required/optional status.
Catalog adopted hooks with event, action, declared tools and policy `manual`,
`host-approved` or `active`. Record original defaults, effects, portability and
omitted/uninspected hooks in source provenance; do not assume omitted upstream
files contain none. The host AI must map requirements to real tools and check
availability/authorization. Capability frontmatter describes a hook; it is not
the wiring and grants no permissions.

Owner correction of 2026-11-12 ("se installo il plugin […] allora
può attivare da solo prompt, hook, tools, skills", "tutto ciò che serve"):
installing a generated plugin is the consent, so a release may register by
itself what its package declares in `delivery.json`: text for every session,
hooks with policy `active` and, since 2026-11-21, the MCP servers a source
ships (ADR-0030). May is not should. Same day, on a design system
prompt offered to a package: it "non deve fagocitare tutto" in a package that
is "multi theme, context e intent"; it becomes capabilities found from context,
harmonized with the others, and the owner expects the same judgment
for every new intake. So the form of each absorbed part is an AI
judgment with a recorded reason (`prompts/delivery.md`), always-on is the
exception, and never a Python rule or a default taken from the source's shape.
A package without the document registers nothing it declares; only the Mukade system
section below is added to every release with a skill. Intake and build still execute
and register nothing on the factory machine, and classification never registers
a hook. All six native adapters deliver permanent policy through the host's
system/developer instruction channel. Hermes caps a section at 4,000 characters
(8,000 in all) and skips what is over: a longer policy is never cut, it goes
whole through `pre_llm_call` into the turn's user message (read in the Hermes
source on 2026-11-12, not run live). Antigravity cuts a rule file past 24,000
bytes: a longer policy goes whole through a `SessionStart` hook instead of
`rules/AGENTS.md` (run live on agy 1.5.19, 2026-11-28; ADR-0039). Claude Code,
Codex and Antigravity also register declared source command hooks; unsupported
wirings are rejected. Installing
only skill folders does not load native policy. Host trust, safe mode and
permissions remain authoritative. API requirements and limitations belong in
`INSTALL.md` (ADR-0016, which
supersedes the passive-hook rule of ADR-0007 and its 2026-11-11 amendment).
Hook `run` is literal argv, never shell syntax; generated commands resolve the
plugin root inside a stdlib Python trampoline. Windows batch targets are
rejected; declare the executable and script directly. Codex policy hooks emit
event-specific JSON additionalContext; raw `session-context` is inspection only.
Test native delivery separately from model behavior and record both limits.
After a policy upgrade, Hermes needs a new session because resumed sessions may
retain their persisted prompt. Do not claim refresh from registration alone.
TokenEconomizer's hooks are still `host-approved` and registered on the user's
request by its capability: activating them by default is an open delivery
decision, not yet run live. The first active source hook of a real package was
taste-skill's finish gate on `Stop` (2026-11-17): it exited at once where no
build was armed, and was run live on Claude Code, not on Codex. The owner
removed taste-skill on 2026-11-19 ("la ritengo troppo prescrittiva e
costrittiva"), and that package registers no hook since. A catalog with
an active hook is refused by the runtime without its `delivery.json`: a test
fixture that copies a package's capabilities copies that document too
(`tests/routing_helpers.py`, `copy_delivery`).

Owner decision of 2026-11-09 ("il plugin/skill dovrebbero installarli se
necessario"): a capability installs a runtime dependency it needs and finds
missing (a package, a command-line tool, an application) instead of stopping. It
states in one line what is installed, from which official source and where; uses
project or user scope before anything wider; checks the tool answers; and never
substitutes another engine. A failed install, or the user's objection, blocks
only the delivery that depends on it. The classifier does not treat such a
dependency as a reason to stop. Intake records how each dependency is checked
and installed; when the source gives no method, it says so. Intake and build
still install nothing, and the skill or plugin itself is never installed by a
capability (ADR-0007). What a release registers by itself is ADR-0016's subject.

Owner correction of 2026-11-10 ("sono da valutare runtime caso per caso"): there
is no closed dependency manifest and no build gate on dependencies. The host AI
judges at runtime what the task needs (GSAP, a browser, a runtime) and installs
what is missing under the rule above. `runtime_deps` and capability notes are
guidance from intake, not an exhaustive list.

Analyze contradictions and shared resource writes during harmonization and runtime
selection. Use `conflicts` for incompatible capability IDs, not just role labels.
Python must reject duplicate output producers and conflicting variants before
execution. Preserve one owner per output and explicit sequential handoffs. Map
mutations must hold the writer lock for the full read/modify/write operation.
Evidence is bound to its map and step: `record`/`check` require the `map_id` and
capability returned with the step, and reject anything else unchanged. Capability
bodies hand outputs over in `## Output handoff`, never by writing the map, and
reference helpers as `<package_root>/scripts/<source-id>/...`. A packaged source
`SKILL.md` is stored as `SKILL.source.md`, so no host registers an absorbed
original as a skill; validation rejects a body that names the old file. A mapped
step's result carries `scope`, `remaining_steps` and the exact `submit`
arguments; `checks` carries `submit_check` and `submit_complete` (live runs,
2026-11-12). A direct result carries the exact `record --direct` line as
`submit`, and the skill says to run it even after another shell command was
denied: without both, live hosts left `required_outputs` unrecorded (live
runs, 2026-11-14).

Without an AI decision, `plan` returns classification-required and executes nothing.
The host creates the JSON and submits --classification; users need not know skill
names or write routing JSON. no_match and needs_clarification stop execution.
Resume preserves the validated decision; stale/legacy maps require a new
classification and --new, archiving prior evidence on confirmation. Never silently
migrate old keyword decisions or reuse outputs for a changed classification.

## Principles from the first real use (ADR-0015)

- Design for the second time: specify and test every flow on its second pass
  (second turn, task, run, version, package). Preparation commands are
  rerunnable; a refined request uses `plan --amend`, never a silent restart.
- Declare, do not infer: what the runtime needs to know about meaning is
  AI-authored data (`resumable`, `needs`, `entries.json`, `plugin.replaces`) or
  an AI judgment. No Python proxy such as step count or string equality.
- Verify from outside: fixtures prove mechanics only. Test package behaviour
  with a slug distinct from both the factory module name and its legacy alias. Run the routing eval after catalog or prompt
  changes. A change to the host protocol is run once in a real host first.
- Fit the host: structured coordinator calls, CLI fallback, output
  small enough to stay inline, pre-approval through the host's own field.
- State the per-task cost (calls, tokens, denials) of every safeguard you add.
- Evidence describes the step it is bound to (ADR-0018): never ask a step for a
  check written for another intent or step, and give a check that may not apply
  a declared condition and an honest `not-applicable`, or the runtime manufactures
  a `pass` that proves nothing and then certifies it.
- A rule names what it refers to (ADR-0019): an instruction the host cannot apply
  without knowledge it lacks is no rule. Put the names where the host decides
  (skill descriptions it reads before invoking), not in `INSTALL.md` or a body.

Live host recipe (Claude Code, leaves the owner's configuration untouched):
stage a release of a real package with `--manifest <package>/sources.json --build
--out <scratch>`, then in an empty test project run
`claude -p "<request>" --plugin-dir <scratch>/<slug>/adapters/claude-code
--permission-mode dontAsk --allowedTools "Skill" --output-format stream-json
--verbose --max-budget-usd 2 --no-session-persistence`. Read the transcript for
skills invoked, runtime calls, permission denials and cost; record them, with the
sample size, in `docs/verification/`. First confirm the host loaded what you
built: hidden entries are absent from the init event, so ask one session to list
the package's skills and compare with `entries.json`; a skill with invalid
frontmatter is dropped silently. Start sessions one at a time: sessions started
in parallel loaded no marketplace plugins. Delete the session folders the run leaves
under `~/.claude/projects/`. With the owner's own plugins and MCP servers loaded
every turn carried about 114,000 tokens and cost about 2 dollars on the default
model (2026-11-14), and `--max-budget-usd` is checked between turns. To test the
package alone add `--setting-sources project,local --strict-mcp-config`, name the
model with `--model`, and record both in the result. `--strict-mcp-config` also
drops the MCP servers a plugin registers: leave it out for a package that
declares `mcp_servers` (run of 2026-11-21).

## After every intake, re-pin or harmonization

Follow [Store lab](docs/project-store.md#store-lab) before handing off a package.
The [verification record](docs/verification/2026-12-12-store-lab.md) separates
measured results from [research guidance](docs/papers/README.md#dalla-ricerca-alla-verifica).
Keep package-specific decisions, commands and test data in the store.

1. Trace changed source operations to their delivery, discovery entry, intent,
   output, consumer and applicable check. Revisit existing neighbors and the
   opposite direction of each handoff. Preserve the source rule and cite any
   change needed for coexistence. Keep detailed guidance at the step that uses it.
2. Maintain an explicit case for every supported capability and intent pair.
   Include a close counterexample and follow-ups for changed boundaries.
   Record each acceptable alternative separately, including repeated step IDs
   and conditional prerequisites. Report ambiguous expectations for human or
   host review. Never invent a judgment or remove a hard case to turn a run green.
3. Keep the last accepted catalog while preparing a revision. Validate the
   candidate and its examples together. On rejection retry from the original
   inputs. Recheck the source evidence before changing an expected result.
4. Run the lab on the verified file's carried release, including custom runtimes.
   Read the JSON even on success. Resolve or explain each `uncovered_intents`
   and `graph_only` entry. Check declared commands, manual equivalents, refusals,
   resume, superseded direct outputs and repeated completion. Reuse `MUKADE_BUILD`
   in store tests. Exercise real artifacts and the smallest failure that a
   successful return code might miss.
5. Separate replay, blind routing, blind activation and live host evidence.
   Record case counts, versions, failures and what was not run. Compare matched
   focused and full views in UTF-8 bytes. Claim token or cost savings only with
   matching tokenizer or usage data. Run fleet tests when co-installation matters.

## Adding or re-pinning a source

Look for published releases first. Pin the newest non-draft, non-prerelease tag
with `pin: release`. An upstream with no release or tag gets `pin: static` at
the commit you read, and so does one whose newest release lacks a file the
package uses: say which in the capability's `## Sources` line. A held commit
moves when the owner asks, by this same procedure. Use `pin: head` only when the
owner asks to follow a source commit by commit: every commit of that upstream
then stops `--check-sources`, `--build` and the release of a store until the pin
is moved, also when no selected file changed (owner, 2026-12-04; ADR-0009).
Before moving a pin, diff the selected paths, `LICENSE` and `NOTICE` between the
old and new commit and check that no capability relies on what changed or
disappeared. Prepare the intake and read its `coverage.json`: select every file
the method uses at run time, declare binary media in `media_paths` with its
credit files in `notice_paths`, and explain in `omissions` each named file that
stays out; `check-sources` and `build` refuse the source otherwise (ADR-0026,
ADR-0027). Write the pin and its release into each capability's `## Sources`
line and into the test of that source, where the project's repository has
tests. Record in `delivery.json` what
each part of the source became and why, and review the earlier decisions. When
the source ships an MCP server, judge its tools again (`server_review` is judged on
a commit, and the build refuses a package with a server whose record is judged on
another one). When it serves a package server, copy the description and schema of
each of its forwarded tools again from the new commit and ask the owner again: the
build refuses the old answer on a new commit (ADR-0033). Record the release, the diff
summary, the commands and their results in `docs/verification/`. A release
proves packaging; say what was not executed.

Owner, 2026-11-29 ("fixa tutto", asked whether Mukade may move a pin by itself when the selected files, LICENSE
and NOTICE are identical): a move is mechanical, with no AI, when the new commit holds byte for byte every
selected file, the license file and the NOTICE, and adds no file outside the selection except under
`excluded_paths` (`mukade factory repin`, ADR-0040). The desktop moves such a pin before any change run of a project,
refuses a run the build would refuse before it spends anything, and lets Move pin take several inputs. A
difference, a new upstream file or a shipped MCP server stays the procedure above. A held source (`pin: static`)
follows nothing and is never moved by itself: it moves the same way, to a commit that is named (`mukade factory repin <id>
--to <commit>`, or Move pin in the desktop with the commit in its field), and `mukade factory baseline` says where its
upstream is without calling it behind (owner, 2026-12-04; ADR-0009). Rebuild builds the same
package again with no AI and no network from the `.mp` file's own pinned `inputs/<id>/` copies
(`mukade factory project commit --packaged-inputs`), so an upstream `head` pin that moved with new unread files never
blocks rebuilding an existing project.

