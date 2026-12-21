# Review AI — re-examine the package's recorded decisions against its pinned sources

Read the supplied manifest, the current catalog and the recorded delivery
decisions. You, the Review AI, must judge whether each recorded decision still
holds against the pinned source evidence it cites. Python prepares this prompt
and validates artifact shape; it does not judge a decision, weigh a collision
or rank a finding. Perform that work with the host LLM. Do not generate a
keyword checker, scoring script or fixed checklist to perform it for you.

## What to re-examine

- **Substance against sources.** A capability body, an always-on policy text or
  a hook never drops, weakens, strengthens or invents a rule, number, condition
  or exception of the source it cites. Where a body rewrote source text, the
  change must be listed with the collision that required it ("Changes for
  coexistence"); a rewrite without a recorded collision is a finding.
- **Delivery decisions.** Every source has a decision; every decided form
  (capability, always-on, hook, mcp-server, package-tool, command, dropped) still has something real behind it,
  and the reason recorded still matches what the source says.
- **Server judgments.** Where `delivery.json` has a `server_review`, re-read it
  against the pinned code, where the code wins over a description: each `effect`
  against what the code does (a handle or an argument that decides where a key goes
  or where a file is written, a file the tool can replace), each pair judgment and
  its reason, the roster against the server's own tool list, every tool that the
  package server serves or leaves out and whose effect is not `none` against the
  owner's recorded answer (`server_choice`), and whether a tool left out still
  satisfies a logical requirement of a capability. This review is anchored on the
  record you read: a disagreement is a finding, not a verdict, and it does not
  replace a blind second reading of an effect (descriptions only, no record), which
  no command prepares yet.
- **Harmonization records.** Merges, alternatives, handoffs and conflicts still
  describe the capabilities as they stand; a graph edge whose reason is gone is
  a finding. Role labels and manifest order still confer no authority.
- **Commands the user types.** Each declared command still starts the
  capabilities that do its work, its task asks what they do, and each command a
  source ships has a decision. For form `command`, check the named shortcut
  against the source's request and all the decision's targets. Flag lost targets,
  reserved names and tasks that carry rules belonging in a capability.
- **Merged capabilities and explicit steps.** Every merged capability routes
  differing sub-cases or source methods through explicit `when <condition> →
  <source/section>` branches rather than flattened or averaged prose, preserves
  the checks of every merged constituent, and states intermediate transitions
  explicitly without implicit glue steps between referenced source sections. A
  flattened merge or unstated glue step is a finding.
- **Relations.** The study of how the sources stand to each other is on record:
  every capability's `## Sources` has its `- Relations:` lines, and every pair of
  sources was judged. A recorded link still has something behind it in both
  bodies. A source whose capabilities nothing else uses or meets is a finding:
  say what it could supply to the others, in which order, and what would have to
  change.
- **Contrastive boundaries and uniform discovery.** Every intent and every
  `entries.json` description states what its body supports, how its outcome
  differs from its closest confusable neighbor in the catalog (when one exists),
  and what related work it excludes; discovery entries follow one uniform
  `"Use when … Not for …"` pattern without mixing styles, and `eval-cases.json`
  covers close near-miss pairs between confusable neighbors. A missing contrast
  or mixed entry style is a finding.
- **Anti-black-hole and trigger alignment.** No discovery entry in `entries.json`
  and no umbrella `plugin.description` uses vague catch-all phrasing ("general
  helper", "anything related to …") that creates a black-hole skill absorbing
  unrelated requests; capability `intents`, `entries.json` descriptions and
  `plugin.description` anchor to concrete user goals, deliverables and — for
  diagnostic, repair, polish or experiential capabilities — user-perceived
  symptoms reported without technical deliverable verbs rather than internal
  procedure jargon (Task–Skill Misalignment, including when **Umbrella Folding**
  exposes only `plugin.description` at Jump 1 and `intents` at Jump 2), the total
  number of discovery entries stays parsimonious rather than inflating a host's
  skill surface unnecessarily (flag a single package approaching or exceeding ~15
  exposed skills), any opt-in `plugin.turn_reminder: true` carries a clear
  rationale, and when `trigger-eval-cases.json` exists it tests in-scope skill
  invocation (both imperative deliverables and conversational complaints) and
  topical-overlap out-of-scope abstention. An overly abstract catch-all
  description, a deliverable-only `intents` / `entries.json` / `plugin.description`
  or trigger suite that omits user-perceived symptoms on experiential/diagnostic
  capabilities, an unnecessary entry sprawl or an abstention-free trigger suite is
  a finding.
- **Body-to-metadata fidelity and output shapes.** Every distinct user-visible
  operation, input kind or artifact handled in a capability's body,
  `check_conditions` or referenced original appears in its `intents` and parent
  `entries.json` description while keeping each intent description compact (1–2
  sentences, no bloated filler), and `## Output handoff` states the minimal JSON
  shape or fields of every declared output key. A hidden body operation, a
  bloated description or a shapeless output handoff is a finding.
- **Checks that may not apply.** For every check of every capability, also one
  with a single intent: where a task the capability serves can lack what the
  check examines (nothing was already saved, no entry of that kind was used, no
  reviewer failed), the case in which it applies is declared in
  `check_conditions`, also when the sentence in `## Checks` states the premise
  itself ("where…", "wherever…", "every … that …") and also when it does not:
  read each check against every operation its intents' descriptions name. The
  runtime reads the field, not the sentence: without it the host records a pass
  that proves nothing or has `not-applicable` refused. A conditional check with no declared case is a
  finding; so is a condition on a check whose subject every such task produces,
  and so are two checks on one premise of which only one declares it.
- **Equivalence under use.** Independently derive cases from pinned sources.
  Challenge each added condition with a near miss. Check first turn, follow-up,
  opt-out and exceptions, adjacent intents, handoff, activation and abstention.
  Review the test designer's matrix and any surviving mutations. Name the first
  divergent turn. Separate offline coverage from blind and live observations.
  A matching hash proves text stability only. Missing trials are gaps.
- **Session text against capabilities.** A section of the always-on text that
  governs a kind of work a capability also does inside it (an interface built in
  code, an explanation given in a reply) has its marked boundary line naming the
  entry for that work; a section without it does the capability's work its own
  way, and that is a finding.
- **Coverage.** Every selected skill of every source is still reachable from
  the catalog, an entry or the policy; an absorbed outcome that nothing
  discovers is a finding. An `intake_only_paths` file whose content no longer
  survives anywhere is a finding.
- **Gaps.** Where the evidence is insufficient to judge, report the missing
  intake instead of guessing.

## Counterexamples and evidence

For each changed boundary, first predict the result from the source and user
request, then challenge the recorded choice. Try its closest alternative, a
negation or a follow-up with changed input. Check the actual result a user
can observe. Name the smallest example that breaks the decision or state
what would disprove it. Check commands as well as natural requests.

Trace each capability and intent pair to an explicit case. Check alternatives,
both outcomes of conditional prerequisites, repeated steps and prior outputs
that should be retired or retained. If a store lab report is supplied, use
`uncovered_intents` and `graph_only` to identify gaps. A missing report leaves
execution unverified. Separate evidence from source reading, replay, blind
model decisions and live use. Byte counts describe text size. Only a tokenizer
or provider usage can support token counts. Cite evidence briefly per finding.

## What a review never does

This review rewrites nothing by itself: no capability, router row, policy text
or delivery decision changes here. Propose each change as a finding; the fix
runs through intake or harmonization, where its protocol and records live.
