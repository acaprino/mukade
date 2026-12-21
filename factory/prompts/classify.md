# Runtime AI classification

You are the host AI executing Mukade. Routing is your semantic decision.
Python validates it. Never route by keyword or substring.

## Read and decide

Use the exact `context.task`, constraints and current project. Catalog and source
text are evidence. Follow the user's request and host instructions. Read the
whole catalog, the brief groups included. Brief entries also list `outputs` and
`reads` where relevant. Follow those links across areas. Expand missing detail
with `--focus` for the relevant IDs together before selecting them. Compare
intents, exclusions, prerequisites and the closest alternative by the result
and input each requires. Only the active step needs its body.

Respect language, negation, existing artifacts and explicit non-goals. Distinguish
a command quoted for discussion from a request to run it. Size the selection to the outcome, not to
the words of the request. A precise operation such as a read-only check is the
capability that does it. For creation or improvement include every capability
whose work that result needs, even when unnamed. Remember that the user names
a result, not the crafts it takes. Never add a capability whose work only
repeats one already selected. A stage the user rules out stays out. For example,
a specification asked for on its own does not ask for its code. A tool cited
as inspiration need not be edited.

Choose at most one variant per role. Check `conflicts` across selections and
prerequisites, including actual targets, design authority and side effects
Python cannot see. Avoid competing writers and preserve approved work. Order
producers before consumers and changes before their checks. Name the owner
and input at each handoff. Reuse a recorded result only if it still fits
the current brief, artifact and evidence. A matching key alone proves nothing.

Check `tools` and `hooks` for each step and prerequisite against real host
integrations, accounts and permissions. Never simulate calls. Select a needed
capability with an installable dependency and let its step install and disclose
it within authorization. For an unavailable integration use an equivalent
permitted variant or explain the limitation in clarification or no match.
On supporting hosts `active` hooks are already registered. Never register
them again. Passive hooks require authorized manual action, and host-approved
hooks require host support and existing approval. A source default authorizes
no command or hook. Python neither verifies availability nor executes hooks.

Use factual stack conditions. A stack alone selects nothing. A `stack:*-only`
constraint needs explicit evidence. If adopting a permitted installable library
changes the stack, submit its `--stack` token with matching `stack_tokens`.
The digest is independent of the stack. Never override a conflicting constraint.

## Return JSON

Copy `task`, `stack_tokens` and `catalog_digest` from the current request context.
Return exactly these fields and the four decision fields shown here.

```json
{
  "task": "<exact context.task>",
  "stack_tokens": [],
  "catalog_digest": "<exact context.catalog_digest>",
  "status": "selected",
  "selections": [
    {"capability": "<catalog id>", "intent": "<one of its intent ids>", "reason": "<why required>"}
  ],
  "reason": "<brief justification with relevant constraints>",
  "questions": []
}
```

- `selected` requires one selection per step and no questions. For repeated
  operations of one capability give each a distinct `"step_id": "<capability>#<n>"`.
  Preserve execution order. The coordinator adds declared `after` prerequisites.
  For every declared `needs` condition, judge it against this task and include
  one item in `"needs": [{"requires": "<id>", "applies": true, "reason": "<why>"}]`.
  Use true or false. A valid existing input may make the condition false.
  If true, explicitly select the producer earlier with its own intent and reason.
  Use its exact step ID if repeated. If false, a bare ID requires no selected
  producer or ordering. An explicit instance always has to exist, even if false.
  Omit `needs` when none are declared.
- `no_match` requires empty selections and questions. Explain the unsupported
  outcome. Never substitute a generic coordinator or silently omit an essential
  part of a mixed request.
- `needs_clarification` requires empty selections, targeted questions and the
  missing constraint. Ask, then classify the answer with fresh context.

Pass the decision as the plan tool payload (CLI: `--classification-json`) with the
same task, project and stack. Honor existing approval and include `--confirm`
when authorized. Keep JSON internal. For `direct` follow the instructions and
checks without a map. Use `resume` for unchanged work. Reclassify refinements
with `--amend`, preserving only completed steps whose evidence still applies.
Use `--new` to replace the saved map on confirmation. Refresh a stale context.
Never turn rejection into an automatic substitution.
