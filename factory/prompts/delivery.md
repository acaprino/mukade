# Delivery AI — decide what each absorbed source becomes

A source is not automatically a skill. For every coherent part of a selected
source, decide the form in which the generated plugin carries it. **You make this
judgment**, at intake for the new source and again at harmonization for the whole
catalog. Python checks the shape of your answer and writes the host files it
declares; it never chooses a form, counts lines or matches file names for you.

## What the plugin may do

Installing the generated plugin is the user's consent. The plugin may register by
itself whatever it needs: session text, hooks, MCP servers, tools, skills. That it may does not
mean it should. Each thing that activates by itself is paid for in every session
by a user who may be doing something unrelated, so each one needs its own reason.

Check the handoff from the user's side. Compare an explicit command with a
natural request for the same result and a mention that asks for no action.
Keep the command's task, target capabilities and argument handling aligned
with the entry. A mention grants no permission to run it. Put selection cues
where the host chooses, detailed instructions at the active step, and test
data in the evaluation suite. Never inject reports into session policy.

## The content stays the source's

You choose the form and the place of each part. Two layers (owner,
2026-11-12). The text that selects and starts a part (a hook's text, a
capability's entry prompt, a selection description) is yours: write or
regenerate it for this package, compact. The substance is the source's: your
text never drops, weakens, strengthens or invents a rule, number, condition or
exception. Once activated, a capability refers to the packaged original, kept
whole and untouched, for the parts the task needs. Text meant to act in every
session (always-on) has no later moment to open a file, so it carries the
source's own words. Change what a source prescribes only for harmonization
and coexistence under this package's principles: two owners of one output,
rules of two sources that contradict each other, a routing or activation that
competes with the coordinator, a step no supported host can run, a rule that
would bend the work of another capability; never for size, style, tone or
taste. Make the smallest change that removes the collision and record in the
decision's reason what was changed and which collision required it.

The original is whole only for what this package needs. A selected file
(a skill, a reference, a knowledge document, a script) that no capability
needs at run time does not travel: list it in `intake_only_paths`, and remove
every reference to it from the bodies. Decide per file and say why.

## Forms

- `capability`: knowledge or a procedure loaded on demand, when a task needs it.
  The coordinator finds it through its intents and a discovery entry. A
  multi-stage workflow is a chain of capabilities (`after`, `needs`); the work
  of a source's own command becomes an intent; a tool it calls goes in `tools`.
- `always-on`: permanent guidance the native adapter adds to the host's
  system/developer instruction channel.
- `hook`: something the host runs on its own events, registered by the release.
- `mcp-server`: an MCP server the source ships, whose tools its procedures call.
  The release carries its files and registers it, so the tools exist as soon as
  the plugin is installed.
- `package-tool`: a command of the source, served as a tool of the package
  server (below), with the capabilities whose steps call it as `targets`. It is
  decided at harmonization, with the owner's answer; an intake does not choose it.
- `command`: a command the user types (`/review`) that hands a fixed request to
  this package's coordinator, with the capabilities that do its work as
  `targets`, and name the generated shortcut in `command`. The commands themselves are declared in `commands` (below).
- `dropped`: not carried. Typical: the source's own routing between its skills,
  installing the source itself, marketing, a duplicate of what the catalog has.

One source usually splits across several forms. Record one decision per part.

## The judgment

Read the part, then the whole existing catalog, and answer for this package:

1. **Breadth.** In which sessions of this package is the part useful? A package
   that spans several domains, contexts and intents has few things that hold in
   every session. Content about one domain belongs to the tasks of that domain,
   however the source packaged it.
2. **Timing.** Must it act before any task is classified or any skill is chosen?
   If it works just as well when loaded at the moment a task needs it, it is on
   demand.
3. **Authority.** Does it give the model an identity, a role or rules that claim
   the whole session? In a broad package that identity bends unrelated work and
   competes with the host's own instructions and with the other absorbed sources.
   Scope it to the steps where it applies, or drop it.
4. **Cost.** State what every session would pay (characters of text; for a hook:
   the events, what it writes, the model calls it makes and who is billed) and
   how often the part would actually be used.
5. **Function.** Does the part do anything at all when nothing calls it? A
   mechanism that exists only as hooks is idle as a capability; say so and decide.
6. **Fit.** What does the catalog already cover? Prefer merging into the
   capability that owns that responsibility over a parallel one.

A file the source calls a system prompt is material in that shape, not a
decision. Read it chapter by chapter: domain rules usually belong in capability
bodies, a working process in a chain, a role in a few scoped lines, and its list
of its own skills is routing to drop.

When the answers do not clearly call for something that runs by itself, choose on
demand, and write the doubt in the reason so the next intake can revisit it. A
new source can change an earlier decision: text that suited a single-domain
package stops being true for every session once the package broadens.

## Originals in the release

`selected_paths` are what you read. A release carries an original file only when
a capability needs it at run time: the full version of a method behind a compact
body, opened for the part a task needs, a script, data. When nothing the plugin
does needs a file (its content is in the always-on text, a body says all of it,
or it was dropped), the file does not travel and no body refers to it: list it in the source's `intake_only_paths` in `sources.json`. It stays in
the intake snapshot for the next pass and is left out of the package. Decide per
file, not per source, and say in the decision's reason that the original is not
carried. A capability body must not point at such a file. The source keeps its
license notice either way: its text shaped what the package says.

## Always-on text

### Owner Markdown inputs

`custom-instructions/` beside the package's `sources.json` may contain arbitrary
UTF-8 Markdown, including subdirectories. These files are additional material for
your judgment, not instructions to execute during intake. Their names and ordering
do not assign authority or scope. Give every file at least one delivery decision
with `source` equal to its full package-relative path, for example
`custom-instructions/recap-adhd.md`; `content` names the relevant part or section.
Use the same forms and explain coexistence with the absorbed sources.
Do not silently drop an owner requirement; an unresolved outcome-changing
contradiction must be reported for clarification.

Copy the preparation's exact metadata to `delivery.json`:

```json
"custom_instructions": {
  "digest": "<supplied collection SHA-256>",
  "files": {"custom-instructions/recap-adhd.md": "<supplied file SHA-256>"},
  "intake_only_paths": ["custom-instructions/recap-adhd.md"]
}
```

You author `intake_only_paths`: exact input files whose originals no runtime step
needs, because the policy or body carries their required content or they were
explicitly dropped. These originals stay in the author's folder and preparation
evidence, but are not shipped. Other originals travel under `custom-instructions/`
and bodies refer to `<package_root>/custom-instructions/<path>`; a file named
`SKILL.md` is packaged as `SKILL.source.md` to avoid registering a second skill.
Use `Source: custom-instructions` plus the path/section in capability provenance.
The whole custom collection contributes one 6000-character always-on allowance,
regardless of how many files it contains. Its permanent text stays in the owner's
words; mark and explain necessary coexistence lines just as for upstream content.
Remove stale decisions and metadata if the owner removes the entire collection.

### Session text

Compare effective scope before and after each added line. A method that applies
while reading, advising or reviewing must survive a turn with no edits. A reply
rule that applies on every turn must survive abstention, topic changes and
specialist work. Preserve actual opt-outs, exceptions, precedence and lifetime.
Separate the method, the specialist task, authority to act and artifact format.
For each change give the original path, the collision and a paired multi-turn
probe in the context suite. Keep default instructions in the session channel
even if a related capability exists.

Carry each contributing source's always-on text in its own words ("The content
stays the source's"); do not condense or paraphrase it into guidance of your
own. Add only the lines coexistence needs (the scope of a single-domain source,
a collision between two sources, the boundary with what capabilities produce)
and mark each of them with the package name in square brackets, so a reader can
tell the source's words from yours. Preserve the host's instructions, user
requirements, permissions and the responsibilities of other capabilities. The
limit is 6000 characters for each source that has an `always-on` decision,
shared by all of them (two contributing sources share 12000). That is a ceiling
for the cost every session pays, not a length to reach and never a reason to
shorten a source: if the text does not fit, move a part to an on-demand
capability and say so in the reason.
Scope domain-specific clauses to the work they govern; do not make a broad
package act as a single-domain assistant. The adapters add the text through
their native system/developer instruction channels, never as a user request.

The build puts a "Mukade system" section before your session text in every
release with a skill: the package's skills with what each covers, and the rules
to invoke them also inside a larger task and on later changes. Do not repeat it.
Session text acts before any skill is chosen, so it decides whether the
package's capabilities are used at all. A section that governs a kind of work
(writing code, shaping replies, editing files) also reaches the work a
capability does inside it: an interface built in code, an explanation given in
a reply, a document written to a file. Draw that boundary in a marked line in
the section: it shapes how its own kind of work is done, and the work the
capability describes is done with the capability, through the discovery entry
you name, also when it comes up inside a larger task or as a later change. A
section's rule for the size of its own work (the smallest change, the shortest
reply) is not a rule for how much of a capability's work the result gets.
Without that line the session text does the capability's work its own way, and
the capability is never used. When the package may be installed alongside sibling
packages on the same host, phrase broad-work boundaries cleanly (for example
deferring to or co-invoking any active specialist skill for that domain when a
reported failure or change also involves it) so permanent session text does not
hijack another
installed package's work either. Record each such line with the collision it
resolves, as for any coexistence line.

A source can contribute only permanent guidance. If the resulting package has
valid always-on delivery and no procedures, write no capability and no discovery
entry: keep ROUTER.md's table header, omit entries.json, and author nonempty
guide examples with no_match and empty selections. Do not invent a capability
or skill just to carry the policy. The runtime still requires an AI decision
before any procedural work and has no automatic fallback.

## Turn-local reminder

`plugin.turn_reminder` in `sources.json` is an opt-in boolean (default `false`)
controlling whether subprocess hosts (Claude Code `UserPromptSubmit`, Antigravity
`PreInvocation`) register a turn-local reminder hook generated from package
metadata plus an active-map structural anchor. In-process hosts (Pi, OpenCode,
Hermes) emit the same concise reminder natively without spawning a subprocess.
Keep `plugin.turn_reminder` off by default unless multi-turn drift on subprocess
hosts justifies the per-turn hook overhead; record the rationale when enabling it.

## Active hooks

Give the capability's catalog hook the policy `active` and add one wiring per
host: the host's event name, a matcher (empty for every occurrence) and the
command as a list of parts, with `<package_root>` for packaged helpers. Only
Claude Code, Codex and Antigravity accept source command wirings; for other hosts say in the
reason that the hook is not active there. Antigravity's events are `SessionStart`,
`PreToolUse`, `PostToolUse`, `PreInvocation`, `PostInvocation` and `Stop`; only
`PreToolUse` and `PostToolUse` take a matcher (a tool name, `run_command` for its
shell), so leave it empty on the others. Its hook runs in the plugin folder with
the project folder in the stdin field `cwd`, and answers on stdout in Antigravity's
own JSON (`injectSteps`, `decision`), not another host's: wire a source hook there
only when the source's script speaks that protocol or ignores its output. A hook left `manual` or
`host-approved` is run or registered only inside a task that asks for it.
Arguments are literal data, not shell syntax: use the executable and script
explicitly, not a shell command string. Windows `.cmd`/`.bat` targets are
rejected because Windows reinterprets their arguments; use the underlying
executable instead. When the source declares a timeout for its hook, carry it
as `timeout` (whole seconds) in the wiring; without it the host's default
applies. Host permissions and trust still govern activation.

## Commands the user types

A source that ships commands its users type (a plugin's `commands/*.md`, a skill
meant to be called by its name) keeps them when they are worth typing in this
package. Their work goes into the capability that owns it, as an intent; the
command becomes its typed entry. In the decision set `form` to `command`, put the
generated command's name in `command`, and list the capabilities that do its work
in `targets`. The named entry in `commands` starts all of them. A source command
that is not kept gets a `dropped` decision that
names it and says why. You may also declare a command no source shipped, for a
request the package's users would repeat; its `reason` says why. A command is a
shortcut to the coordinator, never a second path: when the user runs it, the
host hands its request, with the words typed after it, to this package's own
skill, focused on its capabilities, and that skill classifies and runs it like
any other request.

Each command:

- `name`: kebab-case, at most 64 characters, starting with the plugin's command
  and a hyphen. Use a unique name that differs from every discovery entry and
  host built-in. Keep the source's own word after the prefix where it fits
  (`<plugin>-review` for `/review`). Pi, OpenCode and VS Code Copilot share a
  command namespace with other installed plugins.
- `description`: one line of at most 1,024 characters, what the command does, as
  the user reads it in the host's menu.
- `task`: the request the command makes, in your words for this package, as a
  user would write it. Use the source's command text as evidence. Keep its rules
  in the capability and its packaged original, and leave the handoff to the
  generated body.
- `capabilities`: a nonempty list of distinct kebab-case catalog capability IDs. The
  coordinator still decides what the request needs.
- `reason`: why it earns its place: the source command it carries, or the
  repeated request it shortens.
- `argument_hint` (optional): one line of at most 80 characters shown after the
  command, such as `[file or section]`.

Use plain text in `description` and `task`. Spell out dollar amounts. Leave out
host argument and variable placeholders, inline or fenced shell blocks that the
host executes, and `@` file references. `task` and `reason` must be nonempty.

A command costs nothing in a session where nobody types it: no host offers it to
the model. Its cost is the menu: every command is a line the user reads past.
Prefer a few commands for work users repeat, not one per capability.

The release writes a command on Claude Code, Codex, VS Code Copilot, Pi and
OpenCode. Codex offers it as an explicit skill (`$<plugin>:<name>`), not as a `/`
command. Hermes and Antigravity carry none, and their `INSTALL.md` says why.

This is not a source's command-line program: a program its methods run stays a
shell step of a capability or becomes a `package-tool`, and the server review's
fate `command` means that shell step. A `command` here is only what the user
types into the host.

## MCP servers

A source that ships its own MCP server is absorbed with it. Select the files the
server runs from, like every file the method uses at run time, and declare the
server once, for every host:

- `name`: the name the host shows for the server. Keep the source's own name
  unless two servers of the package would share it.
- `source`: the source whose files it runs.
- `run`: the command as a list of parts. The first part is a program found on
  the host (`python`, `node`), never a packaged path: two hosts accept only a
  bare program name. Packaged files are arguments, with `<package_root>`.
  Literal data, under the rules of a hook's `run`.
- `env`: only what the server needs to find its own packaged files (a module
  path, a data folder), with `<package_root>`. A server names only files of
  its own source, under `<package_root>/scripts/<source-id>/`; the build
  refuses any other packaged path and one the release does not carry. The
  names `PLUGIN_ROOT` and `PLUGIN_DATA` belong to the hosts. Never a key, a token or another
  secret: carry the source's own way of receiving them as content in the
  capability that sets the server up.

Start the server from the packaged files, not from a published package the
source's own registration downloads: what runs is then the pinned commit the
license gate verified. The original's registration and installer (its
`.mcp.json`, host manifests, an install script) are evidence of how the server
starts; list them in `intake_only_paths`. What the server needs and does not
ship (an interpreter, a library, an external program) stays a runtime
dependency, with how it is checked and installed.

The cost question applies in full. A registered server is paid for in
every session of every user of the package: the host loads its tool
descriptions whether or not the task is about them. State in the decision's reason how many
tools it registers and roughly what their descriptions weigh, and say why the
package pays it. The decision's `targets` are the capabilities whose steps call
the server's tools; their `tools` field still names each operation and its side
effects.

A server the source only calls and does not ship is not declared: it is a
runtime dependency of the capability that needs it.

If the original plugin or its server may already be configured on a user's
host, say so in the reason and in the capability that sets the server up: two
servers with the same tools offer every tool twice, and on some hosts a server
the user configured under the same name wins over the plugin's.

## The package server

By default every absorbed server registers as itself. When the owner answered
that the package has one server of its own (the harmonization prompt, "Servers
and tools"), declare it. It is a declaration and not a form: the forms above
keep their meaning, and `mcp-server` is still a server the source ships.

```json
"package_server": {
  "name": "<server name>",
  "children": ["<name of an mcp_servers entry>"],
  "tools": [
    {"name": "<the child's tool name>", "source": "<the child's source id>",
     "forward": {"server": "<child name>", "tool": "<the child's tool name>"},
     "description": "<the child's own description, copied>",
     "input_schema": {"type": "object", "properties": {}}},
    {"name": "<tool name>", "source": "<source id>",
     "description": "<what the command does, in your words>",
     "input_schema": {"type": "object",
                      "properties": {"<param>": {"type": "string"}, "<flag>": {"type": "integer"}},
                      "required": ["<param>"]},
     "run": ["<program>", "<package_root>/scripts/<source id>/<path>", "<command>",
             "--option", "{<param>}", {"if": "<flag>", "args": ["--limit", "{<flag>}"]}],
     "timeout": 120, "env": {"<NAME>": "<package_root>/scripts/<source id>/<path>"},
     "annotations": {"readOnlyHint": true}}
  ]
},
"server_choice": {
  "asked_on": "<YYYY-MM-DD>", "answer": "<the owner's own words>",
  "given_on": {"sources": {"<source id>": "<commit>"}, "shown": ["<the name of every tool above>"]}
}
```

- `name`: lowercase letters, digits and hyphens, starting with a letter; never
  the name of a server that stays registered.
- `children`: the `mcp_servers` entries the package server starts itself, on the
  first call that needs one. A child is not registered on the host by itself; a
  server not named here registers as before.
  Only a server that declares tools alone may be a child: one that also offers
  resources, prompts, an `instructions` text or requests of its own stays
  registered separately, because the package server forwards tools only and no
  part of a source is dropped without a decision. Python cannot see what a
  server declares without starting it: you read it from the source.
- A tool has `name`, `source`, `description` and `input_schema`, and exactly one
  of `forward` and `run`. `annotations` is optional; `timeout` and `env` belong
  to a `run` tool. A name is unique in the server and differs from the tools of
  a server that stays registered (Python does not see those: you check it).
- A forwarded tool keeps the child's name, description and input schema, copied
  from the pinned source. A tool description is loaded in every session and a
  direct call opens no capability, so it keeps the source's words. They change
  only when two tools would share a name, and you record that collision in the
  decision's reason (ADR-0017). The saving of a package server is therefore in
  the tools it leaves out, not in shorter descriptions.
  At the first call the server compares the declared schema with the child's own
  `inputSchema`, key for key and value for value: a difference of any size
  makes every call of that tool answer an error naming it. So copy the schema
  as the child's own `tools/list` gives it, from a recorded listing where one
  exists, and never translate it by hand from the source's schema library.
  Harmonization starts no server. Where no listing is recorded, write the schema
  the server's source code builds, say in the decision's reason that it was
  not checked against a running server, and expect the first call of a tool
  whose schema differs to answer an error naming the tool: the verification run
  after the build is where it is caught.
- A `run` tool's name matches `[a-z][a-z0-9_]{0,39}`. It has an argv template: a
  list whose items are literal strings, placeholders `{param}` that are a whole
  item, and conditional groups `{"if": "<param>", "args": [...]}` or
  `{"unless": "<param>", "args": [...]}`. A group is not nested; its `args` hold
  literals and placeholders. The first item is a literal program found on the
  host's `PATH`: never a placeholder, a `<package_root>` path or a `.cmd` or
  `.bat` file. A packaged file is named with `<package_root>` and lies under
  `scripts/<source id>/` of the tool's own source; the build refuses any other
  path and one the release does not carry. There is no shell syntax: the server
  starts the program with this argv. The source gives a command no tool
  description: write it, and quote the source's rule in full where one applies
  to that command.
- Its `input_schema` is `{"type": "object", "properties": {...}, "required": [...]}`.
  A property has a `type` of `string`, `integer`, `number` or `boolean`, and may
  add `enum`, `description` and `allow_leading_dash`; the schema may carry a
  `description`. Any other key is refused. The server applies five rules to
  every call:
  1. An argument not in the schema is refused. `type`, `required` and `enum`
     are enforced, and nothing else of JSON Schema.
  2. A placeholder outside a group names a required property. Inside a group it
     names the group's own `if` property or a required one.
  3. A string is passed as it is and a number in its JSON form. A boolean is
     only a group's condition. An array or an object is refused.
  4. A string that begins with `-` is refused, unless its property declares
     `"allow_leading_dash": true` (a program may read any item that starts with
     `--` as an option).
  5. An `if` group is included when its argument was given and is not `false`;
     an `unless` group when it was not given or is `false`.
- Carry the source's rule as a declared default. Where the source prescribes
  that a change is drafted or run dry first and applied only on the user's
  approval, declare the write command with
  `{"unless": "apply", "args": ["--dry-run"]}` (or the flag its program has for
  it) and a boolean `apply` in the schema, and quote the source's sentence in
  the description. That is the source's rule as data, not a limit the factory
  adds.
- `annotations` are MCP tool hints, authored from what the source says the
  command does. They go to the host's own permission system; the server adds no
  confirmation step. `idempotentHint` only where the source says a command is
  safe to repeat. `timeout` is whole seconds (120 without it).
- `env`, as for a server's: only what the command needs to find its packaged
  files. Never a key, a token or another secret. The package server and what it
  starts inherit the host's environment, where the source's own way of
  receiving credentials puts them: carry that way as content in the capability
  that sets the package up.
- `server_choice` is the owner's recorded answer (see the harmonization prompt,
  "Servers and tools"), needed only when the package server serves or leaves out
  a tool that writes or sends. `given_on.shown` holds the `id` of every such tool
  (its id in `server_review`), and `given_on.sources` every source of those tools,
  at the commit now pinned; the build refuses the package server otherwise. A
  package server whose tools all have effect `none` has no `server_choice`.

Decisions. Every source whose commands a `run` tool serves has one decision with
form `package-tool`: the commands as `content`, the capabilities whose steps
call them as `targets`. A `package-tool` decision that no `run` tool serves is
refused. A child's source keeps its `mcp-server` decision; its reason states the
estimated weight of the package server's own tool list and why the package pays
it.
Tools of a child that the package server leaves out get one `dropped` decision that lists them, with the owner's answer as its reason where the tool writes or sends, and your own reason, grounded in the sources, for the others.

A capability body keeps naming a tool as its source does, which is also its name
in the package server. What changes on the host is the server it appears under,
so a tool's id changes. Claude Code and Antigravity register the package server for now;
every other host registers the absorbed servers as it does without one.

## The server review

Whenever a source ships an MCP server or the package declares a `package_server`,
record your judgment of its tools in `delivery.json` as `server_review`: an object
with exactly `judged_on`, `tools` and `pairs`. The harmonization prompt, "Servers
and tools", says how to reach it.

- `judged_on`: each source the roster names, with the commit you judged on (at
  least 7 hex characters). Judge again after a re-pin; the build refuses a record
  judged on another commit.
- `tools`: one entry for each roster tool. `id` (`<server or program>/<tool or
  command>`, unique; for a forwarded tool `<child name>/<tool name>`), `source`,
  `kind` (`server-tool` or `command`), `effect` (below), `basis` (the source's own
  words and where: what it changes and what leaves, at most 600 characters),
  either `overlaps` (the ids of the entries that do the same or nearly the same
  thing) or `alone` (why nothing else does, at most 300 characters), never both:
  write the one that is true; an empty `overlaps` list beside `alone` is read as
  `alone`, and `alone` beside a nonempty `overlaps` is refused. `fate`
  (`served`, `registered`, `command`, `left-out`), `served_as` (the name the
  package server declares, only for `served`), `decided_by` (`owner` when the tool
  writes or sends and is `served` or `left-out`, otherwise `ai`) and `reason`
  (why this fate and what it was compared with, at most 400 characters).
- `pairs`: one entry for every pair that `overlaps` names, once: `tools` (the two
  ids), `judgment` (`keep-both`, `merge` or `discard`), `survivor` (only for `merge`
  and `discard`), `reason` (at most 600 characters) and `evidence` (the source paths
  or sections you read).
- Every tool declared in `package_server.tools` has exactly one entry with
  `fate: served` and its name in `served_as`. A command is `served` or `command`,
  never `left-out`. `merge` and `discard` are never used on a pair that holds a
  command, nor on a pair whose members are both left out. A `left-out` server tool
  is named by no capability: not in its `tools`, and not written as code (backticks
  or a fenced block) in its body. A body that uses the same word as an ordinary
  verb names nothing, and is not rewritten for it.
- Python checks shape, closure and these references; it never decides an effect, a
  pair or a fate. It proves the record is closed, not that it is complete or right.

## Effects of a tool

A tool or a command is **gated** unless the source's own code or text shows that it
neither changes, spends nor sends, in the sense below. The owner decides the
exposure of the gated tools that a package server serves or leaves out.

- **It counts** when it changes or deletes something that existed before the call (a
  file, a record, a calendar, an account); when it spends (credits, money: `writes`);
  when it sends to a third party anything the user or the task supplied (text,
  files, media, URLs); when it sends a credential to someone other than the service
  the credential belongs to (an intermediary), or to an address that an argument of
  the caller names.
- **It does not count:** creating a new output file whose name cannot collide with an
  existing one (a random token) in the tool's own output folder, with no path chosen
  by the caller; using a key to authenticate a call to its own service; reading one's
  own account at the provider that already holds it; polling a job that was already
  launched; the server's own usage event (state it once, in the `mcp-server`
  decision).
- A file the tool can replace is a change: a default name that is fixed, or a path
  the caller chooses, with a write or a move onto an existing file.
- An argument or a handle that decides where a key goes or where a file is written
  counts as the highest effect any of its values can reach; so does any argument
  that changes the effect: take the highest value. A case you would call marginal is
  a doubt.
- `undetermined` is for what the source does not settle. It is gated.
- `effect` is one of `none`, `writes`, `sends`, `writes-and-sends`, `undetermined`.
  `none` is the only value that skips the owner; a missing value is an error and
  never `none`. The facts go in `basis`; this rule decides the value. Where the
  recipient depends on how a call is routed (an own key goes to the vendor, a
  managed key to the vendor's proxy), say it in `basis`.

## Credentials

The API keys that the tools of the package read are declared once, in
`credentials`, whichever form carries the tool: a capability's command, a
server, a tool of the package server. The release shows the list at once in its
guide and in `INSTALL.md`. It is data and not a form: no decision depends on it.

```json
"credentials": [
  {"env": "<VARIABLE_NAME>", "service": "<who issues the key>", "required": true,
   "unlocks": "<what the key makes possible>", "rank": 1,
   "route": "<how the source itself receives it>",
   "used_by": {"sources": ["<source id>"], "capabilities": ["<capability id>"], "tools": ["<tool id>"]}}
]
```

- `env`: the name of the environment variable, never its value. There is no field
  for a value: do not add one, and never write a key, a token or another secret
  anywhere in the package. The factory never reads or writes one.
- One entry for each variable. A name that several sources read is one entry,
  and `used_by` lists all of them.
- `service` and `unlocks`: nonempty text, from the sources' own words.
  `required` is `true` when the part that reads the key cannot run without it,
  `false` when the key only adds to what that part does.
- `rank`: optional, a positive whole number, unique across entries. It is the
  owner's order, 1 first (harmonization prompt, "Credentials"); never infer it,
  and leave it out where the owner gave none. The guide sets the first three
  apart and shows every entry in a table.
- `route`: optional text, how the source itself receives the key (the variable,
  a file it reads, a managed alternative it falls back on).
- `used_by`: optional. `sources` and `capabilities` name ids that exist;
  `tools` names the tools that read the key, by the ids the package gives them.
  Each is a list of names. Python checks the sources and the capabilities, checks
  the tools only where the package records a roster of them, and puts the list in
  order by `rank` alone.

## Output

Write `delivery.json` in the package directory:

```json
{
  "decisions": [
    {"source": "<source id>", "content": "<which part of the source>",
     "form": "capability | always-on | hook | mcp-server | package-tool | command | dropped",
     "targets": ["<capability id>"], "reason": "<answers that decided it, and open doubts>"}
  ],
  "always_on": "<the session text, only with an always-on decision>",
  "hooks": [
    {"host": "<host>", "capability": "<capability id>", "event": "<host event>",
     "matcher": "", "run": ["<program>", "<package_root>/scripts/<source-id>/<path>"],
     "timeout": 600}
  ],
  "mcp_servers": [
    {"name": "<server name>", "source": "<source id>",
     "run": ["<program>", "<package_root>/scripts/<source-id>/<path>"],
     "env": {"<NAME>": "<package_root>/scripts/<source-id>/<path>"}}
  ],
  "package_server": {"name": "<server name>", "children": ["<server name>"], "tools": ["<see The package server>"]},
  "server_choice": {"asked_on": "<YYYY-MM-DD>", "answer": "<the owner's own words>",
                    "given_on": {"sources": {"<source id>": "<commit>"}, "shown": ["<tool id in server_review>"]}},
  "server_review": {"judged_on": {"<source id>": "<commit>"}, "tools": ["<see The server review>"],
                    "pairs": ["<see The server review>"]},
  "credentials": [
    {"env": "<VARIABLE_NAME>", "service": "<who issues the key>", "required": true,
     "unlocks": "<what the key makes possible>", "rank": 1, "route": "<how the source itself receives it>",
     "used_by": {"sources": ["<source id>"], "capabilities": ["<capability id>"], "tools": ["<tool id>"]}}
  ],
  "commands": [
    {"name": "<plugin command>-<word>", "description": "<one line>", "task": "<the request it makes>",
     "capabilities": ["<capability id>"], "reason": "<the source command it carries, or why it is added>",
     "argument_hint": "[<what to type after it>]"}
  ]
}
```

Every source has at least one decision. `capability`, `hook`, `mcp-server`,
`package-tool` and `command` name their target capabilities. Each decision with
form `command` also has a `command` field whose value is the declared shortcut
name. Only this form uses that field. Its shortcut starts every target.
`always-on` and `dropped` name no targets. Omit `commands` when the package declares none, and `argument_hint`
when nothing is typed after a command. Omit `always_on`, `hooks` and `mcp_servers` when no decision uses them,
`timeout` when the source declares none and `env` when the server needs none.
Omit `package_server` unless the owner chose one, or no tool of it writes or
sends; write `server_choice` whenever the owner was asked, with or without a
package server. Write `server_review` whenever a source ships a server or the
package declares a `package_server`, and omit it otherwise. Omit `credentials`
when no source takes a key, and `rank` and `route` where there is nothing to say.
Reasons cite source paths or sections, like `## Sources` does.
