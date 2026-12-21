# The Mukade factory command line

Use `mukade factory` with the desktop distribution. From the `factory/` directory
you can run `python -m mukade`, or `mukade-factory` after an editable install.
See the [desktop project guide](../../docs/usage/projects.md) for authoring, synchronization and migration.

The flag interface (`python mukade_build.py --validate …`) remains available.
New operations use subcommands. See [factory ADR-0021](adr/ADR-0021-factory-cli-executable.md).

## Compatibility

Existing scripts can still run `python -m muro`, use `import muro` or call `muro_build.py`.
The Python alias `muro` takes factory subcommands directly. The Windows application alias
`muro.exe` takes `factory` before a factory command. Prefer `mukade factory` for new scripts.
The factory reads the previous `application/vnd.muro.project+zip` archives and their
`muro_version` field. Newly packed projects use `application/vnd.mukade.project+zip`
and `mukade_version`. The desktop can update the previous factory MCP registration to
`mukade-factory`. The `mukade` server belongs to chat.

The AI-owned steps (intake, harmonization, review) always belong to an LLM;
Python prepares evidence, restricts where answers may land, validates and
refuses (ADR-0008). The CLI offers three ways to relay those steps:

1. **Host-prepared** (default): `mukade factory intake|harmonize|review` stage a
   `PROMPT.md` plus evidence; you hand it to your host AI, which writes the
   artifacts; `mukade factory validate` checks them.
2. **MCP**: `mukade factory mcp` serves the same operations to an MCP host (Claude Code,
   Codex, any client); the host AI drives the whole pipeline with its own
   tools.
3. **API**: `mukade factory agent` and `mukade factory absorb` relay a prepared step to an
   OpenAI-compatible endpoint and validate what comes back.

## Installing the command

From the `factory/` directory of a source checkout:

```sh
pip install -e .
mukade-factory --help
```

The install must be editable for now: the factory's `prompts/` and the
packaged runtime sit next to the `mukade/` package, so a plain site-packages
install cannot find them (ADR-0021). Without installing anything,
`python -m mukade …` from the factory directory is equivalent.

## Global conventions

- Every command that reads a package takes `--manifest <path>` (default:
  `./sources.json`). The package directory is the manifest's directory.
- Exit code `0` means success; `1` means errors (printed to stderr) — except
  `baseline`, where `1` also means "something is behind" (see below).
- Preparation commands write a fresh workbench under
  `<package>/.mukade/factory/<step>/` and refuse to delete files they did not
  write themselves: move your own files out first.

## Command reference

### `mukade factory validate [--manifest PATH]`

Validates package identity, capabilities, `ROUTER.md`, discovery entries,
delivery declarations (including command names and references), and intake-only
path references. Prints `OK: capabilities and ROUTER.md valid` or one error per line.

```sh
mukade factory validate --manifest tests/fixtures/package/sources.json
```

### `python -m mukade.store_lab UNPACKED --report FILE [--store DIR] [--build DIR]`

Run the offline [store lab](project-store.md#store-lab) from a Mukade checkout on a trusted,
verified project. It executes the carried release in temporary consumer directories.
Pass the repository root for optional `.github/store-lab.json` data and the **parent**
of the rebuilt plugin for comparison. The report's parent directory must exist.

```sh
python -m mukade project verify "$file" --cache "$work/cache"
python -m mukade project unpack "$file" --out "$work/project"
python -m mukade.store_lab "$work/project" --store "$store" --report "$work/lab.json"
```

Use a fresh work directory. Exit 1 indicates a failed lab check. Read `stage` and `error`.
On exit 0 inspect `uncovered_intents`, `graph_only` and the available probes.
The lab consumes authored decisions. The separate `mukade factory eval` commands prepare blind trials
and score decisions supplied by a model.

### `mukade factory check-sources [--manifest PATH] [--offline-pins]`

Verifies every pinned source against its upstream: the commit, the release
tag, the license gate (verified MIT/Apache-2.0 or no declared license), selected paths, nested
licenses, SPDX conflicts and that every declared `notice_paths` file is a
selected file that ships. Two declared fields are checked against the pinned
tree. Declare binary files in `media_paths` and explain references to unselected
files in `omissions`. See [factory ADR-0026](adr/ADR-0026-source-coverage-evidence-at-intake.md). `mukade factory build`
applies the same two rules; `mukade factory intake` and `mukade factory init` do not apply the
second, because completing the selection is the intake's work. Contacts the
pinned Git remotes; `--offline-pins` checks manifest shape and local
repositories only.

```sh
mukade factory check-sources --manifest <package>/sources.json
```

### `mukade factory build [--manifest PATH] [--out DIR] [--host-root DIR]...`

Validates everything, then builds a release into `dist/<slug>/` beside the
manifest (or under `--out`). Refuses an output that already exists. Each
`--host-root` is a supplied host directory checked for collisions with
installed plugin identities, skills, and typed commands.

```sh
mukade factory build --manifest <package>/sources.json --out /tmp/stage
# Built /tmp/stage/<slug>
```

### `mukade factory intake <source-id> [--manifest PATH]`

Stages one source's intake workbench for the host AI:
`.mukade/factory/intake/<source-id>/` with `PROMPT.md`, `source.json`, the
pinned files under `files/` and `coverage.json`: what the pinned commit holds
outside `selected_paths` (`left_out`) and which of those files and folders the
selected files name (`referenced`, with `named_in`). The host AI judges from it
whether the selection is complete; when it adds paths to `selected_paths`, run
the command again (ADR-0026). The source must already be in the manifest with
an `intake.goal` (for a new source, add it — or scaffold a new package with
`mukade factory init`). Prints the workbench path.

```sh
mukade factory intake <source-id> --manifest <package>/sources.json
```

### `mukade factory harmonize [--manifest PATH]`

Stages the harmonization prompt (`.mukade/factory/harmonization/PROMPT.md`):
manifest, delivery rules and the current catalog. The host AI returns
`ROUTER.md`, changed capabilities and `guide-examples.json`.

### `mukade factory review [--manifest PATH]`

Stages the decisions-review prompt (`.mukade/factory/review/PROMPT.md`): the
host AI re-examines the recorded decisions (capability bodies, delivery
forms, harmonization records, coverage) against the pinned sources and writes
`REVIEW.md` with verdicts *holds / drifted / gap* into the same directory.
The review rewrites nothing itself; fixes route through intake or
harmonization.

### `mukade factory baseline [--manifest PATH] [--json]`

Reports, read-only, how each source's pin stands against its upstream:

- `pin: release` — first that the pinned tag still exists upstream **and still
  points at the pinned commit**, then against the newest same-prefix,
  non-prerelease tag by numeric order;
- `pin: head` — against the upstream HEAD commit;
- `pin: static` — reported `frozen`, whatever its upstream did. The note says whether the upstream is still at
  the held commit; when it is not, `upstream` names its HEAD and the JSON row adds `upstream_commit`, the whole
  commit, which `mukade factory repin --to` takes. An upstream that cannot be read leaves the row `frozen` with no news.

Statuses: `current`, `behind`, `drifted` (the pinned tag was deleted upstream,
or was moved off the pinned commit — the retag case a supply-chain watcher
must not miss), `frozen`, `unknown` (tag scheme unreadable — never guessed),
`error` (remote unreachable, with the reason). Exit `0` when everything is
current or frozen, `1` otherwise — made for a watcher to poll.
`--json` prints `{"baseline": [{id, pin, pinned, upstream, status, note}…]}`, with `upstream_commit` on a
`frozen` row whose upstream moved.
Re-pinning stays the documented procedure (AGENTS.md, "Adding or re-pinning a
source"); this command changes no manifest.

```sh
mukade factory baseline --manifest <package>/sources.json --json
```

### `mukade factory repin <source-id> [--manifest PATH] [--to REF] [--dry-run] [--json]`

Moves one source's pin without an AI, only when the move is bookkeeping
([ADR-0040](adr/ADR-0040-runs-that-spend-nothing.md)): the new commit (`--to`, else the upstream HEAD for
`pin: head` or the newest same-prefix, non-prerelease tag for `pin: release`; a `pin: static` source follows
nothing, so it moves only to the full commit `--to` names, and stays `static` there) holds byte for byte every
selected file, the license file and the NOTICE beside it, and adds no file outside the selection except under
`excluded_paths`. Git object ids are compared (trees only, no blob is downloaded). When it holds, `sources.json`
gets the new commit (and tag), and the old commit, or a prefix of it of seven characters or more, becomes the new
one at the same length in `capabilities/*.md`, `ROUTER.md` and `delivery.json`; a release tag, and a commit another
source is pinned to as well, are replaced only right after a mention of the source, before the next source or the end
of the line (an escaped newline in JSON). Nothing else is rewritten, and line endings stay as they were.

Anything else is the AI's re-pin procedure (AGENTS.md, "Adding or re-pinning a source"), and the command says why:
a selected file that changed, appeared or disappeared, a new file outside the selection (never read yet), a source
that ships an MCP server (its tools were judged on its commit), or a frozen pin with no `--to`. `--dry-run` says whether the move
is mechanical (`movable`) and writes nothing. `--json` prints `{id, status, pin, from, from_release, to, release, reasons,
changed, appeared, vanished, added_elsewhere, files}` with `status` `current`, `moved`, `movable` or `needs-ai`.
Exit `0` for `current`, `moved` and `movable`, `2` for `needs-ai`, `1` with the reason on stderr (`Repin failed: ...`).

```sh
mukade factory repin open-paper-skills --manifest <package>/sources.json --json
```

### Design, verify and challenge the suites

Use the manifest from an unpacked project with its pinned inputs. If the suite
lives in the store, add `--cases .github/context-cases.json` to each eval
command below. The default is `context-eval-cases.json` beside the manifest.

```sh
mukade factory eval design --manifest project/sources.json
mukade factory eval check --manifest project/sources.json
mukade factory eval prepare --context --manifest project/sources.json
mukade factory eval score observations.json --context --manifest project/sources.json
mukade factory review --adversarial --manifest project/sources.json
```

1. **Design.** The host reads `.mukade/factory/test-design/PROMPT.md`. It
   predicts behavior from the originals first, then reads `inventory.json`
   and the existing suites. The host writes the cases. The
   [designer](../prompts/test-designer.md) gives the schema and procedure.
   The harmonizer also receives it. An explicit `--out DIR` selects another
   workbench.
2. **Check.** A nonzero exit indicates missing or invalid coverage. Each
   contrast names a capability, intent, positive and negative case IDs and a
   reason. Each session cites a pinned input or custom instruction, an exact
   policy excerpt and at least two ordered turns. Review all added clauses
   before locking the digest. The digest covers the UTF-8 bytes of the
   decoded `always_on` string, including any final newline. The empty string
   represents an absent policy.
3. **Observe.** Preparation writes blind `sessions.json` and an operator
   prompt under `.mukade/factory/context-eval` or `--out DIR`. Feed each actor
   one user turn at a time in its own history. Keep expected effects private.
   Compare the originals with the package under the same settings. In context
   mode `--fleet peer.mp ...` adds peers to the manifest's project. Specify the
   same peers, `--budget`, `--unmanaged-skills` and `--cache` when scoring.
   Use separate runs on each side of the folding threshold.
4. **Score.** A reviewer records the exact responses, observed skills,
   evidence and judgments for both arms outside the workbench. Use
   `simulation` or `live` as observed. The score checks linked activations
   for the origin package, with entries projected to the umbrella when folded.
   Use the fleet trigger suite to check peers. A stale digest, missing
   observation or failed expectation returns nonzero. The reviewer remains
   responsible for the truth of the observations.
5. **Challenge.** Give the fresh reviewer the independent prompt at
   `.mukade/factory/adversarial-review/PROMPT.md`. It starts from source
   locations. Keep its `REVIEW.md` before preparing another review.

The MCP equivalents are `eval_design`, `eval_check`, `eval_prepare` and
`eval_score` with `context: true` for the last two, and `prepare_review`
with `adversarial: true`. Use the CLI for an external suite or peer packages.
Preparation and structural checking make no model calls.

### `mukade factory eval prepare [--manifest PATH] [--trigger [--runs N] [--fleet PKG_OR_MP ... [--budget N] [--unmanaged-skills N] [--cases FILE] [--cache DIR]]] [--out DIR]` / `mukade factory eval score DECISIONS [--manifest PATH] [--trigger [--fleet PKG_OR_MP ... [--budget N] [--unmanaged-skills N] [--cases FILE] [--cache DIR]]]`

`prepare` stages the routing-eval prompt and per-case contexts (without the
expectations) under `.mukade/factory/eval/` (or `--out`); the host AI writes
`decisions.json`. `score` validates each decision with the runtime's own
rules and compares status and ordered capabilities; exit `1` when any case
fails.

With `--trigger`, evaluates Jump-1 outer-turn skill selection against
`trigger-eval-cases.json` (`--runs N` prepares `N` independent session runs).
Adding `--fleet <pkg_or_mp ...>` ([package compatibility](../../docs/adr/ADR-0010-native-plugin-orchestration.md#compatibility))
compiles the deterministic multi-plugin **Fleet Surface** (deduplicated
**Fleet System Block** plus uniform **Umbrella Folding** when total unfolded
skills plus `--unmanaged-skills` exceed `--budget`, default `15`), projecting
per-package `trigger-eval-cases.json` expectations onto each package's exposed
skills or scoring an explicit fleet-wide `--cases` suite.

In the report, a decision that is missing or invalid is counted in
`unscored_decision_count` and in no rate: `in_scope_any_trigger_rate` counts
only the runs in which a skill loaded. With `--fleet`, a package's in-scope case
that the host answered only with skills of other packages is counted in
`sibling_capture_count`, apart from `zero_load_count` (the host invoked nothing).

### `mukade factory init <repo-url> <directory> [--license L] --goal G --select P [--select P]... [--slug S] [--release TAG | --static | --head]`

Scaffolds a new single-source package: resolves the pin upstream (the newest
non-prerelease tag; `--release <tag>` to name one; for an upstream without
releases, `--static` to hold the commit that is its HEAD now, or `--head` to
follow it, in which case each upstream commit stops the check until the pin is
moved), verifies the license gate **before** writing, and writes
`<directory>/sources.json`. Supply `--goal` and at least one `--select`.
For a declared license, pass `--license MIT` or `--license Apache-2.0`.
If the source declares no license, omit the option. The scaffold records
`"license": "NOASSERTION"`. Existing manifests can also omit the key.
The same rule applies to `absorb` and MCP `init_package`.

Review the terms at the pin before choosing this option. License files covering
selected paths, license fields in skill headers or package and plugin
metadata, and conflicting SPDX headers require review even when the manifest
omits the license. A declared license still needs its verified text.
Without a declaration, the build records
the absence in `NOTICE.md`, preserves upstream notices and creates no license
file for that source. Acceptance grants no permission to redistribute.

A local `<repo-url>` becomes `repo_path`. Remote sources use HTTPS or `file://`.

```sh
mukade factory init https://github.com/DietrichGebert/ponytail pkg/ponytail \
  --license MIT --goal "Absorb the working-method skill" \
  --select SKILL.md --select references/
```

### `mukade factory install <adapter-dir> --harness H --home PATH`

Installs a **built** adapter (a release's `adapters/<harness>/` directory,
with its `INSTALL.md`) into a harness home, executing that adapter's own
install recipe:

| Harness | What runs | Home variable |
| --- | --- | --- |
| `claude-code` | `claude plugin marketplace add` + `claude plugin install <slug>@<slug>` | `CLAUDE_CONFIG_DIR` |
| `codex` | `codex plugin marketplace add` + `codex plugin add <slug>@<slug>` | `CODEX_HOME` |
| `pi` | `pi install <adapter>` | `PI_CODING_AGENT_DIR` |
| `antigravity` | `agy plugin install <adapter>`, then a check that `<home>/.gemini/config/plugins/<slug>/` exists | `USERPROFILE` and `HOME` (agy has no variable of its own): `--home` is the user home that holds `.gemini`, not `.gemini` itself |
| `opencode` | config edit: the adapter's `file://` URL appended to `plugins` in the home's existing `opencode.json` (project form), else in `.config/opencode/opencode.json` under the home (the user-level path its INSTALL.md names) | — |

The home path is the caller's to supply — resolve it yourself or through
Mukade's installation scan. Re-running an install is safe: a marketplace the
home already registered is kept (`already present, kept: …` in the output) and
the plugin install still runs; a *changed* package still needs a version bump,
because hosts cache an installed plugin by version. A missing host CLI is a
clear refusal pointing at the adapter's `INSTALL.md`. Hermes has no automated
install; follow its adapter's `INSTALL.md` by hand. The antigravity recipe was run live with agy 1.5.19 into a
second home (docs/verification/2026-11-28-antigravity-cli-live-probe.md). Verified live on claude-code; the codex and
pi recipes are their adapters' own commands, not yet run on real hosts
(ADR-0021).

```sh
mukade factory install /tmp/stage/<slug>/adapters/claude-code \
  --harness claude-code --home ~/.claude-test
```

### `mukade factory marketplace <repository> <folder>`

Writes, at the root of a repository that publishes a built release in its
subfolder `<folder>`, the marketplace of each host that has one:
`.claude-plugin/marketplace.json` (Claude Code) and
`.agents/plugins/marketplace.json` (Codex). Each is the adapter's own
marketplace with every plugin's source moved to the adapter folder
(`./<folder>/adapters/<harness>`), so the format stays where the build writes
it. Claude Code (`claude plugin marketplace add owner/repo`), Codex and the
desktop app then find the plugin from the repository's address. Every file is
read before any is written: a folder that is not inside the repository, or
holds no built Claude Code or Codex adapter, writes nothing and exits `1`.
It is made for the release workflow of a package that publishes its build in a folder of its own repository.
The reusable workflow `.github/workflows/project-store.yml` runs it for a project's repository, after it has put
the release a project file carries in `<slug>/` ([a project's repository is a plugin store](project-store.md)).

```sh
mukade factory marketplace ./package my-package
# Wrote package/.claude-plugin/marketplace.json
# Wrote package/.agents/plugins/marketplace.json
```

### `mukade factory license-check <folder>`

Walks `<folder>` (the folders named `.git` are not entered) and tests every
regular file whose name starts with `LICENSE`, `LICENCE` or `COPYING`, in any
letter case, against the factory's own template check, first for MIT and then for
Apache-2.0. Links and unreadable files count as candidates and cannot pass.
The command runs without Git or network access. It exists for a caller that wants to know before an AI run
whether the source has any license text the factory could accept.

- When at least one file passes: exit `0` and one JSON document on stdout, the
  paths relative to `<folder>` with `/` separators, sorted by path:
  `{"licenses": [{"path": "LICENSE", "license": "MIT"}]}`.
- When no candidate file exists, exit `0` with `{"licenses": []}`. Review
  other declarations at the pinned commit before proceeding.
- When candidates exist but none passes, including links or unreadable files,
  exit `1` with nothing on stdout and the bare line `no file in the
  source is the complete MIT or Apache-2.0 text the factory accepts` on stderr.
- When `<folder>` does not exist or is not a folder: exit `1` and the bare line
  `folder not found: <folder>` on stderr.

Neither line has a prefix, so a caller can print it after its own words. This is
a preflight: any license-named file that passes is enough, one inside a vendored
dependency included, and it does not say which file licenses which path. The
license gate is the one `check-sources` and `build` apply to the pinned commit
([factory ADR-0038](adr/ADR-0038-multi-section-license-files.md)).

```sh
mukade factory license-check ./source
# {
#   "licenses": [
#     {
#       "path": "LICENSE",
#       "license": "MIT"
#     }
#   ]
# }
```

### `mukade factory mcp [--manifest PATH] [--tools NAME[,NAME...]]`

Serves the factory as an MCP stdio server (newline-delimited JSON-RPC 2.0).
`--tools` serves only the named tools: they alone are listed and run, a call to
any other is refused by name before it does anything, and a name the server
does not have is refused at start (exit 1, nothing served). Without it every
tool is served. Give a host agent only what its job needs: the desktop starts
the server for a simulation with `--tools simulate_prepare,simulate_check`,
because the text the agent works from may come from a project file of anyone.
Tools: `validate`, `check_sources`, `build`, `baseline`, `prepare_intake`,
`prepare_harmonize`, `prepare_review`, `eval_prepare`, `eval_score`,
`init_package`, `install_adapter`, `simulate_prepare`, `simulate_check`. Every
tool takes an optional `manifest` argument overriding the server default. The
`prepare_*` tools stage `PROMPT.md` and evidence on disk; the host AI reads
them, does the judgment, writes the artifacts with its own file tools (under
the host's own permissions), then calls `validate`. The two `simulate_*` tools
take a `project` (a `.mp`) instead of a manifest and return JSON: see
[`mukade factory project simulate`](#mukade-factory-project-simulate--simulate-prepare--simulate-check).

Register it in Claude Code (the desktop app does it for a Claude Code or Codex harness of its list: **Mukade MCP
server** in the harness's panel, [desktop guide](../../docs/desktop.md)):

```sh
claude mcp add mukade-factory -- python -m mukade mcp --manifest /path/to/sources.json
```

or per session:

```sh
claude -p "..." --mcp-config '{"mcpServers":{"mukade-factory":{"command":"python","args":["-m","mukade","mcp"]}}}'
```

For Codex, declare the same `command`/`args` stdio server in its MCP
configuration.

### `python <package_root>/mukade.py tools-server`

Serves the package's declared tools over stdio; started by the host, not by a
person. It is an action of the packaged launcher (`mukade.py` at the root of a
release and in each host's skill folder), not a subcommand of `mukade factory`, and it
has work to do only in a release whose `delivery.json` declares a
`package_server` ([ADR-0033](adr/ADR-0033-package-mcp-server.md)). The adapter
of a host that registers it writes this command as the server's entry; today
that is Claude Code's `.mcp.json`.

It reads `package-server.json` beside the launcher, which the build writes from
the `package_server` and `mcp_servers` sections of `delivery.json`, and checks it
with the function the build uses. A file that is missing, is not JSON or does
not pass: it prints `package-server.json: <the first problem>` to stderr and
exits `1`. Otherwise it answers `initialize`, `ping`, `tools/list` and
`tools/call` until stdin closes (exit `0`), then stops its children and any
running command.

- `tools/list` is the declaration. Nothing is started to answer it.
- A forwarded call starts the child server on its first call and keeps it for the
  session. A `run` tool starts its command with the argv its template builds,
  with no shell, no input, a timeout (120 seconds unless the tool declares one)
  and its output cut at 100,000 characters.
- When the host declares roots, the first `file://` root that is a directory is
  the working directory of children and commands; otherwise the server's own.
- A program is found on `PATH` and never in the working directory.

### `mukade factory agent <intake|harmonize|review> [source-id] --model M [--api-base URL] [--api-key-env VAR] [--rounds N] [--manifest PATH]`

Runs one AI-owned step through an OpenAI-compatible `/chat/completions`
endpoint.

Owner Markdown in `custom-instructions/` beside the manifest is included in
intake, harmonization and review evidence. After editing those files, run
`mukade factory agent harmonize --manifest <package>/sources.json --model <your-model>`
to let the configured API model apply and validate the changes. To use your
existing host LLM instead, run `mukade factory harmonize --manifest <package>/sources.json`
and give it the generated `PROMPT.md`, or use the MCP `prepare_harmonize` tool.
The input files remain unchanged. Validation rejects delivery tied to older
file contents, names or membership; no command infers their meaning itself.
If the Markdown changes while the model works, the step stops with
`custom-instructions changed during AI work; prepare again before writing results`
before writing that round's files. See [custom instructions](custom-instructions.md) for folder
layout, removal, runtime retention and a complete example.

- `--model` (required): the model id the endpoint serves.
- `--api-base`: base URL, default `https://api.openai.com/v1`. Plain `http`
  is refused except on localhost.
- `--api-key-env`: the environment variable holding the key. Default:
  `MUKADE_API_KEY`, then `MURO_API_KEY`, then `OPENAI_API_KEY`. The key is **never** a command-line
  argument and is never written anywhere. The value must be a variable name in
  capitals (`^[A-Z_][A-Z0-9_]{0,63}$`: the keys of several providers carry no hyphen and would
  read as names under a looser rule); anything else is refused with "The key
  setting must name an environment variable, not hold a key", without repeating it, so a key
  pasted there by mistake is not echoed (`mukade factory absorb` and `mukade factory project simulate` read the
  same option through `read_api_key`).
- `--rounds`: attempts, default 2 — a rejected or invalid answer gets the
  errors fed back once.
- `source-id`: required with `intake` only.

The model must answer with exactly one JSON object
`{"files": {"<relative path>": "<content>"}, "notes": "…"}`. Paths are
allowlisted (`capabilities/<kebab-id>.md`, `ROUTER.md`,
`guide-examples.json`, `entries.json`, `delivery.json`, `eval-cases.json`,
`trigger-eval-cases.json`, `context-eval-cases.json` for intake/harmonize; only `REVIEW.md`, in the staged workbench, for review);
traversal is rejected before anything is written. After writing, intake runs
a shape check and harmonize runs the full catalog validation; failures —
including a file that fails to parse — are fed back within `--rounds`, and a
file written by an earlier, rejected round that the repair round no longer
names is removed, so a misnamed file cannot poison every later validation. For intake, the pinned evidence is inlined into
the prompt (per-file and total budgets; what is not inlined is listed so the
model reports it as a gap instead of guessing).

No owner can be asked in this run (ADR-0033), so an `intake` or `harmonize` answer whose
`delivery.json` holds a `package_server` or a `server_choice` that differs from the file as it was
before the step is rejected before anything is written, with the key named and the instruction that
the owner answers in an attended session. A key absent on both sides is equal; a file that already
holds both keys keeps them. The same message goes back to the model as any rejected answer does,
within `--rounds`.

The validation of `harmonize` (and so of `mukade factory absorb`, which builds right after it) includes the build's
checks that need no owner: a package that declares an MCP server or a package server must carry its
`server_review`, judged on the commits now pinned (ADR-0033). A missing or stale
record is fed back to the model within `--rounds` instead of failing the build with no round left. With no
owner to ask, the step writes `server_review` with every server `registered` and every command `command`,
and no `package_server`: the question stays open and `absorb` registers the servers as they are.

```sh
export MUKADE_API_KEY=…   # or OPENAI_API_KEY
mukade factory agent intake ponytail --manifest pkg/ponytail/sources.json \
  --model gpt-5.2 --rounds 2
mukade factory agent harmonize --manifest pkg/ponytail/sources.json --model gpt-5.2
```

The request/response mechanics are covered by tests against a scripted
endpoint; no claim is made about any particular model's intake or
harmonization quality (ADR-0021).

### `mukade factory absorb <repo-url> <directory> [--license L] --goal G --select P... --model M [init options] [agent options] [--harness H --home PATH] [--out DIR]`

The keeper chain in one command: `init` → `agent intake` → `agent harmonize`
→ `validate` → `build` → `install` (when `--harness` and `--home` are both
given; otherwise it stops after the build and says so). Takes the union of
`init`'s, `agent`'s and `install`'s options. With an MCP host instead of an
API endpoint, run the same chain through the MCP tools.

```sh
export MUKADE_API_KEY=…
mukade factory absorb https://github.com/DietrichGebert/ponytail pkg/ponytail \
  --license MIT --goal "Absorb the working-method skill" --select SKILL.md \
  --model gpt-5.2 --harness claude-code --home ~/.claude
```

### `mukade factory project extract FILE.mp --harness H --out DIR [--cache DIR] [--expect-digest SHA256]`

Writes the plugin the file carries for one harness into `DIR/<H>/`, ready to install as its `INSTALL.md` says
([factory ADR-0028](adr/ADR-0028-desktop-projects-and-sync.md#export-one-host)). Choose `H` from the
archive's `export_harnesses`. Current builds can include `claude-code`, `codex`, `opencode`, `pi`, `hermes`,
`antigravity`, `deepseek` and `vscode-copilot`. Extraction copies `release/<slug>/adapters/<H>/` byte for
byte without rebuilding or changing the archive. For `hermes`, a plugin with its own servers also gets `DIR/hermes-mcp/`, which its
`INSTALL.md` reaches as `../hermes-mcp`.

`DIR` may hold other things, but a folder the command would write must not be there yet: nothing is overwritten. The
file is checked first as `verify` does. Prints `{"harness", "folders"}`. Refused, with exit 1 and
`Project extract failed: <sentence>`: a plugin that was not built from its project, a file with no built plugin, a
harness the build does not have (the sentence names the ones it has), a folder already there.

To write a whole plugin store into a repository instead, push the file: [the project store](project-store.md).

`--expect-digest` exports only when the archive's SHA-256 equals the supplied value.
Sync passes the digest it last checked. If the file changed, check the source again before exporting.

### `mukade factory project pack --manifest PKG/sources.json --out FILE.mp [--sources-cache DIR] [--release DIR]` / `mukade factory project unpack FILE.mp --out DIR` / `mukade factory project info FILE.mp [--summary] [--cache DIR]` / `mukade factory project verify FILE.mp [--cache DIR]`

(Writing a project: [`mukade factory project new` / `edit` / `commit`](#mukade-factory-project-new--edit--commit) below. Releasing it:
[`mukade factory project release`](#mukade-factory-project-release-filemp---expect-digest-sha256---init---dry-run---cache-dir).)

A [project archive](adr/ADR-0028-desktop-projects-and-sync.md) (`.mp`) holds the combined plugin and its inputs. Its first member, stored uncompressed, is `mimetype`
(`application/vnd.mukade.project+zip`). The other members:

| Member | What it is |
| --- | --- |
| `project.json` | `{schema: 1, name, slug, version, author, created, changed, repository: {url, branch, tag_prefix} \| null, builtin}`; times ISO 8601 in UTC; `slug` is the plugin's slug in `sources.json`; the version lives once, in `sources.json`: `pack` writes the plugin's version there into the packed file, whatever the source `project.json` says (it is carried byte for byte when they agree) |
| the package | `sources.json`, `delivery.json`, `ROUTER.md`, `entries.json`, `guide-examples.json`, `eval-cases.json`, `trigger-eval-cases.json`, `context-eval-cases.json`, `native-sources.json`, `native-workflows.json` (each when present), `capabilities/`, `custom-instructions/` and `prompts/` (when the package has its own); nothing else in the folder travels |
| `records.json`, `history.json`, `CHANGELOG.md` | `{records: [...]}`, `{runs: [...]}` and the release notes; a package without them gets empty ones |
| `inputs/<source id>/…` | each source's selected paths (media and `notice_paths` files included), its license file when present and any accompanying `NOTICE` (the files the build's license gate carries with a source; Apache-2.0 asks for the NOTICE to travel), at the pinned commit |
| `release/<slug>/…` | a built release, as `build --out` lays it out |

`pack` reads the package named by `--manifest` (its folder is the package) and refuses a package that does not
`validate`, a missing or malformed `project.json`, a source that fails its check, a link anywhere in what it
carries, and a file that `unpack` would refuse. Each source is fetched and checked at its pin with the same
functions `check-sources` and `build` use (license gate, coverage gate, the pin's release or HEAD); like
`check-sources`, it needs the network unless the source is local or already in `--sources-cache`. That folder
keeps one snapshot per source id and commit (`<DIR>/<id>/<commit>/…`, the files exactly as `inputs/<id>/`
holds them) and, beside it, `<DIR>/<id>/<commit>.stamp`: the digest of what the snapshot was fetched for
(the commit and the source's `selected_paths`, `media_paths`, `notice_paths`, `license_path`, `excluded_paths`
and `license`), and `<DIR>/<id>/<commit>.modes`: the names of the snapshot's executable files, as a JSON list
(a Windows disk keeps no such bit, so the folder alone cannot say). `pack` reads a snapshot whose stamp matches
without fetching, and fetches again, replacing it, when the stamp differs or is missing (a snapshot made before
stamps existed, or by hand) or the list of names is missing (a snapshot made before it was kept); it stores the
one it fetched. To use a cache without the network, fill it with a pack first. `--release` is the `--out` folder of a
build (`<DIR>/<slug>/…`); `pack` refuses one that is not the build of this package (the `sources.json` plugin
slug and version, and the capability ids, must be the package's: `mukade factory project verify`'s check); without it the
file carries no release. The file is written whole or not at all, and the same project packs
to the same bytes (sorted members, fixed times), so the SHA-256 of the file identifies it.

Which members are executable does not depend on the disk the file is written on. An input is executable when
its mode in Git at the pin says so: `pack` reads it from the commit, the cache keeps the names, and `edit` and
`commit` take them from the file they change. A helper of the built plugin (a file under a `scripts/` folder, at
the root of the build or in an adapter) is executable by the build's own rule: it starts with `#!`. So a file
written on Windows marks the same inputs and helpers as one written on Linux. A package's own file
(`capabilities/`, `prompts/`, `custom-instructions/`) is executable only where the disk says so.

`verify` checks that the plugin a `.mp` carries (`release/<slug>/`) was built from the package it carries: the
release's `sources.json` plugin slug and version and its capability ids must equal the package's. It prints
`{"verified": true}`, or exits 1 with "The plugin inside this project does not match the project: it was not
built from it" and what differs; a project with no release has nothing to disagree with. The desktop runs it
before it installs a project's plugin.

`mukade factory project version FILE.mp` reads the plugin slug and build version from the archive manifests for
update discovery, without unpacking the project.

`mukade factory project verify FILE.mp --build-info [--cache DIR]` requires a built release. It checks that
release and returns `{"verified": true, "digest": "...", "slug": "...", "version": "..."}`.
The digest identifies the complete archive and the version identifies its plugin. This is the check
Sync uses when it reads a local file or the archive inside a plugin repository.

`unpack` writes into a new (or empty) folder only, all or nothing. It also refuses a member that is outside the layout above (the
package files and folders, `project.json`, `records.json`, `history.json`, `CHANGELOG.md`, `inputs/` and `release/`): a `.mp` that
carries `.claude/settings.json`, `.mcp.json` or a `CLAUDE.md` at its root is refused, because the folder it writes is where an AI run
works and a coding agent reads its own configuration from there. A `.mp` from elsewhere is untrusted input:
a member with an absolute path, a drive letter, `..`, a backslash, a colon, a control character, one of
`< > " | ? *`, a name ending in a dot or space, a Windows device name (`CON`, `PRN`, `AUX`, `NUL`, `COM1`-`COM9`,
`LPT1`-`LPT9`, with or without an extension), or that is a link, a device or encrypted is refused before
anything is written, a file that is not a zip, or whose
first member is not the stored `mimetype`, is refused as `Not a Mukade project file`, and unpacking stops at 2 GiB
uncompressed or 50,000 members (`MAX_BYTES`, `MAX_MEMBERS` in `mukade/project.py`; `pack` stops at the same).

`info` prints JSON on stdout. It unpacks the file once per SHA-256 of its content into `--cache` (default: a
per-user folder, `%LOCALAPPDATA%\mukade\projects` on Windows, else `$XDG_CACHE_HOME/mukade/projects` or
`~/.cache/mukade/projects`; nothing prunes it) and reads it from there. It answers everything the project page
shows:

| Key | What it holds |
| --- | --- |
| `project` | `project.json` as it is |
| `plugin` | `{name, slug, version, description}` of `sources.json` |
| `inputs` | per source `{id, url, pin, release, commit, license, paths, became}`: `url` is its public https address and `release` its published release, `null` when it has none (a local checkout path never shows); `paths` are its `selected_paths`; `became` counts its `delivery.json` decisions by form, `{capability, always-on, hook, mcp-server, package-tool, command, dropped}` |
| `decisions` | the decisions of `delivery.json` as they are (empty without one) |
| `records`, `history`, `changelog` | `records.json`'s records, `history.json`'s runs, `CHANGELOG.md` as text |
| `prompts` | `[{file, text}]`: `intake.md`, `harmonizer.md`, `delivery.md` and `classify.md`, the package's own folder or else the factory's (`prompts_dir`, as the build resolves them) |
| `instructions` | `[{path, text}]`: the owner's Markdown files under `custom-instructions/`, `path` relative to it, the text as written (a file that is not UTF-8 is refused) |
| `graph` | `{entries, capabilities, examples}`: `entries` are the discovery entries `{name, description, capabilities}` (the description as a host reads it, with the sentence naming what the entry absorbs; empty without `entries.json`); `capabilities` and `examples` are the release guide's own data (`mukade.guide.guide_data`: each capability with its title, body, intents, needs, conflicts, outputs, checks and check scope, and each example resolved to its steps), computed on the package as the file holds it, not on a release it may carry |
| `files` | `[{part, path, detail}]`: the list "What this project file holds", with the project's own counts |
| `export_harnesses` | adapters in the carried release with an `INSTALL.md` file |
| `digest` | the SHA-256 of the file |

A file that lacks `project.json`, `sources.json`, `records.json`, `history.json` or `CHANGELOG.md`, or holds one
that is not what its name says (a `project.json` that fails the rules above, a plugin that fails the build's
identity check, a catalog, delivery document or entries file that fails the build's validation), is refused with
the reason. `pack` and `unpack` print the path they wrote. Exit `0` on success, `1` with the reason on stderr
otherwise.

`info --summary` returns the project, plugin identity, digest and counts of inputs, capabilities,
entries, examples, records and runs. It also reports `export_harnesses`, `built_with_mukade`, `mukade_version`
and whether the archive carries native metadata (`native_project`). The project list needs no capability bodies.
A file that is missing or invalid is
`{"error": reason}` on stdout with exit `0`, so one bad file never hides the others from a list (the desktop
runs it once per listed project and reads the full `info` only for the project it opens).

```sh
mukade factory build --manifest <package>/sources.json --out /tmp/stage
mukade factory project pack --manifest <package>/sources.json --out my-package.mp \
  --sources-cache ~/.cache/mukade-sources --release /tmp/stage
mukade factory project info my-package.mp
```

### `mukade factory project new` / `edit` / `commit`

Writing a project ([ADR-0032](adr/ADR-0032-desktop-projects-write-side.md)). Python packs, records and guards; what the
package means is the host AI's, which writes it between `new` (or `unpack`) and `commit`.

```sh
mukade factory project new DIR --name N --slug S --author A [--version 0.1.0] [--repository URL [--branch B] [--tag-prefix P]]
mukade factory project edit FILE.mp --expect-digest SHA256 [--name N] [--author A] [--repository URL [--branch B] [--tag-prefix P] | --no-repository] [--records FILE.json] [--changelog FILE.md]
mukade factory project commit DIR --out FILE.mp (--expect-digest SHA256 | --create) --operation TEXT [--step patch|minor|major|none] [--summary FILE.md] [--engine E] [--budget USD] [--cost USD] [--packaged-inputs]
```

`new` writes a new project's work folder (new or empty): `project.json` (schema 1, `builtin` false, `created` and `changed`
now, in UTC), an empty `records.json`, `history.json` and `CHANGELOG.md`. It writes no package: `sources.json`, the
capabilities, the router and the rest are the host AI's (intake and harmonization). It prints the folder.

`edit` changes what a person owns, with no AI and no network: the name, the author and the repository of `project.json`
(`changed` moves), every record of `records.json` (`{records: [...]}` or a bare list; each `{id, date, subjects, text, author:
mukade|you, binding}`, an id of letters, digits, `.`, `_` or `-`, unique, a real `YYYY-MM-DD` date, a nonempty text of at most
20,000 characters) and the text of `CHANGELOG.md` (at most 1 MiB). The file is unpacked, changed and packed again with its own
copies of the inputs (they fill a sources cache of the edit's own, stamped for each source as `sources.json` declares it) and
its own release, which the package, unchanged, still matches. It is replaced only while it still has `--expect-digest`;
otherwise "The project file changed since it was opened: open it again and repeat the change". Prints `{path, digest}`.

`commit` turns a work folder into the project file, after the AI changed an unpacked project (`--expect-digest` of the file it
was unpacked from) or wrote a new one (`--create`: refused where a file is). It refuses a folder without `sources.json` or
`project.json`, and a plugin id that changed. What the project is (`project.json`'s identity), its history and its changelog are the
desktop's, not the folder's: `commit` takes them from the project as the desktop holds it (the file it replaces), so an agent that
rewrote them changes nothing. It refuses a folder whose `records.json` changes or removes a record of the owner's (`author: you`) or
adds a record that is `binding`: the AI writes its own records (`author: mukade`), never the owner's rules. The version moves by `--step` from the file's (default `patch`; a new project
keeps its own). It builds the package with `build_release` (identity, catalog, router, delivery, prompts, intake goals,
entries, the license and coverage gates of every source, every adapter), then appends the run to `history.json` (`{id:
<slug>-v<version>, time, version, status: completed, budget_usd, cost_usd, engine, operation, pins: {source id: commit}, changelog}`;
`cost_usd` is what the agent said the run spent, `--cost`, null for a run without an AI), sets
`project.json`'s version and `changed`, puts a new entry on top of `CHANGELOG.md` (`# <name> <version>`, the `--summary` text,
then the mechanical differences as a list: inputs added, removed or moved, capabilities added or removed, instruction files
added, changed or removed, the harness builds the new release has that the file's did not ("Adds the build for antigravity.":
what a factory that learned a host gives an old project when it is rebuilt) or lost, and the catalog's size), packs the folder with that release and replaces the file under the same
digest guard. An input the old file already carried at the same pin and selection is taken from its copy, not fetched. With `--packaged-inputs` (used by a no-AI Rebuild, refusing `--create` or any source whose pin, selection, license or omissions changed), `build_release` also verifies and builds every source offline from the existing file's `inputs/<id>/` copies without contacting upstreams. Nothing
is written to `--out` unless all of it succeeds. Prints `{path, digest, version, run}`.

All three exit `0` on success and `1` with the reason on stderr (`Project new|edit|commit failed: ...`).

### `mukade factory project release FILE.mp [--expect-digest SHA256] [--init] [--dry-run] [--cache DIR]`

Puts a project's file into the repository its `project.json` names, as `<slug>.mp` at the root of its branch. That
repository is a plugin store ([ADR-0034](adr/ADR-0034-project-stores.md), [project-store.md](project-store.md)): its
workflow releases the file that is pushed, so this command is how a release starts from a computer. It runs your own
Git, found on `PATH`, with your identity, your credentials and your configuration. Mukade handles no token, forces
nothing and runs no shell.

What it does, in a scratch folder that is removed at the end:

1. It copies the file and reads only that copy: its SHA-256 (`--expect-digest` refuses another one), its identity
   (`mukade factory project info --summary`'s reading), `mukade factory project verify`'s check, and the rules of a store that need no
   repository (the version and the tag are letters, digits, dots, underscores and hyphens; the name is one line; the
   file carries a built plugin). The rules are the ones the store workflow applies, in `mukade/project_store.py`.
2. It asks the repository for its branches and the tag `<tag_prefix><version>` (`git ls-remote`), then fetches the tip
   of the branch, one commit deep and without a checkout. A repository with no branch at all is allowed: the release
   creates the branch.
3. It decides. The tip already holds this very file as `<slug>.mp`: nothing to do, exit `0`. The tag exists and the
   file is another one: refused. Otherwise it commits the file, byte for byte, as `<slug>.mp` on top of the tip, with
   the message `<name> <version>`, and pushes that commit to the branch with a plain push.

`--init` adds `.github/workflows/release.yml`, the caller of [project-store.md](project-store.md) for the project's
branch, in the same commit, when no file under `.github/workflows/` of the repository contains `project-store.yml`. It
is pinned to this Mukade: `uses: acaprino/mukade/.github/workflows/project-store.yml@v<this Mukade's version>`. An
existing caller is never rewritten, and an existing `release.yml` that is not a caller is refused, not replaced. When
the file is already there and only the caller is missing, the caller is pushed alone (`<name>: the release workflow`);
that push starts no release, so the workflow is run by hand. Without `--init` a repository with no caller is released
into anyway, with one `Warning:` line on stderr: nothing builds the store there until a workflow calls Mukade's.

`--dry-run` does everything but the push, the commit included (it is made in the scratch folder and removed with it),
and says in `reason` what it would push.

Stdout is one JSON object:

| Key | What it holds |
| --- | --- |
| `repository` | the address, without a user name or a password |
| `branch`, `file`, `version`, `tag` | the branch, `<slug>.mp`, the plugin's version and `<tag_prefix><version>` |
| `pushed` | `true` when a commit was pushed; `false` for nothing to do and for a dry run |
| `commit` | the pushed commit, or `null` |
| `initialized` | `true` when the commit carries the caller workflow (with `--dry-run`: it would) |
| `reason` | what happened, in a sentence or two, then the warnings |

Refused, each with one sentence after `Project release failed: ` on stderr and exit `1`:

- a file that is missing or is not a project (`The project file cannot be read: ...`);
- a file whose digest is not `--expect-digest` ("The project file changed since it was opened: open it again and repeat
  the change", as `edit` and `commit` say);
- a project that names no repository ("give it one with `mukade factory project edit --repository`");
- an address that is not `https://` (or `file:///`, for a repository in a folder of this computer, never on another
  host), and a branch that is not a plain name of letters, digits, dots, underscores, hyphens and slashes: they come
  from a file and become arguments of Git;
- a version, a tag or a name the store's rules refuse, a plugin that was not built from the project (`verify`), and a
  file that carries no built plugin (`release/<slug>/`);
- Git that is not installed, or that has no name and email for you ("Please tell me who you are"); it is checked before
  the repository is asked;
- a repository that cannot be reached, or that has branches but not the project's;
- `<slug>/` in the repository that is not an earlier build of this plugin, which the release would replace;
- the tag of this version on the remote, with another file on the branch: "the same version was already released from
  another file: change the version";
- a commit or a push that Git refuses. A branch that moved after the fetch refuses the push; Git's own text follows
  "The push to <branch> was refused, and nothing was forced", and running the command again releases onto the new tip.

The network steps (the listing, the fetch, the push) have a time limit of 15 minutes each, and Git never prompts in
the terminal (`GIT_TERMINAL_PROMPT=0`): a credential that is missing fails. One release costs three network calls and
the tip commit of the branch, downloaded once; its files are not written to the disk. A user name or a password in
the address is never printed, in the JSON or in an error, and a warning says that the file is published with it.

```sh
mukade factory project release <project>.mp --dry-run
mukade factory project release <project>.mp --init --expect-digest <sha256>
# {
#   "repository": "https://github.com/<owner>/<repository>",
#   "branch": "main",
#   "file": "<slug>.mp",
#   "version": "<version>",
#   "tag": "<tag_prefix><version>",
#   "pushed": true,
#   "commit": "<commit>",
#   "initialized": true,
#   "reason": "Pushed <slug>.mp and .github/workflows/release.yml to main. The repository's workflow releases it as <tag_prefix><version>."
# }
```

### `mukade factory project simulate` / `simulate-prepare` / `simulate-check`

```sh
mukade factory project simulate <FILE.mp | --manifest PKG/sources.json> --task T [--stack TOKEN]... --model M [--api-base URL] [--api-key-env VAR] [--cache DIR]
mukade factory project simulate-prepare <FILE.mp | --manifest PKG/sources.json> --task T [--stack TOKEN]... [--cache DIR]
mukade factory project simulate-check <FILE.mp | --manifest PKG/sources.json> --context FILE --answer FILE [--cache DIR]
```

The simulator shows which capabilities a request would activate in the [combined package](adr/ADR-0028-desktop-projects-and-sync.md#what-the-graph-answers)
and in what order. The model decides. Python prepares the evidence and validates the answer using
the runtime's rules. It never selects by keywords, repairs an answer or completes one. There are two ways to reach the AI, and both end in the same check:

- a coding agent on the computer, through the MCP tools `simulate_prepare` and `simulate_check` of `mukade factory mcp`
  (the same results as the two subcommands below): it asks for the material, classifies with the prompt it got, and
  sends its answer back to be checked;
- an OpenAI-compatible endpoint, through `simulate`, as `mukade factory agent` reaches one.

The package is a `.mp` file (unpacked once per SHA-256 of its content into `--cache`, as `info` does) or a
`--manifest` (default `./sources.json` when neither is named); naming both is refused. A package needs no
`eval-cases.json` to be simulated.

`simulate-prepare` prints `{"context": {"task", "stack_tokens", "catalog_digest"}, "prompt": "..."}`. The
`context` is what the AI's answer must copy exactly. The `prompt` is built by the function that builds the prompt of
an eval case (`mukade factory eval prepare`): the permanent session policy, the one context, the compact catalog and the
classification rules, after a short instruction to answer with one JSON object. For a large real package it is about 80,000
characters. `--stack` tokens (`stack:*`, repeatable) are inputs: with no project to look at, nothing is detected.

`simulate-check` takes that context and the AI's answer (two JSON files) and prints one of:

```json
{"valid": true, "status": "selected", "reason": "...", "questions": [],
 "steps": [{"step_id": "x", "capability": "x", "intent": null, "reason": null, "added_as_prerequisite": true},
           {"step_id": "y", "capability": "y", "intent": "testing.verify", "reason": "...", "added_as_prerequisite": false}]}
{"valid": false, "errors": ["Unknown capability in AI classification: ghost"]}
```

`status` is `selected`, `no_match` or `needs_clarification` (the last two are valid answers with no steps; the
questions are the AI's). The steps come only from a validated decision, in the order the runtime plans them
(`routing.resolve_selection`), with the `after` prerequisites it adds marked `added_as_prerequisite`: nobody chose
an intent or a reason for those, so both are `null`. An answer that is invalid is never shown as steps: an unknown
capability or intent, a context that is not the one prepared for this catalog (a changed catalog needs a new
`simulate-prepare`), a missing `needs` judgment, a constraint the context lacks, two owners of one output.

`simulate` does both in one command: it prepares, sends the prompt as one user message to `<api-base>/chat/completions`
with the model named, takes the first JSON object of the answer (a code fence or a sentence around it is fine) and
checks it. It prints the same result with `"engine": "api"` and `"model"`. An answer with no JSON object at all is an
invalid answer (`valid` false). Cost: one request carrying the whole prompt; nothing is retried.

- `--model` (required), `--api-base` (default `https://api.openai.com/v1`; plain `http` is refused except on
  localhost) and `--api-key-env` (default: `MUKADE_API_KEY`, then `MURO_API_KEY`, then `OPENAI_API_KEY`) are those of `mukade factory agent`.
- The key comes only from that environment variable. It is never an argument, a file, output or part of a message,
  not even one an endpoint echoes back.
- Exit `0` whenever a result was printed, valid or not: an invalid decision is what the simulation found, so read
  `valid`. Exit `1` with the reason on stderr when it could not run: no package, a request or stack the runtime
  refuses, an unreadable file, no key, an endpoint that cannot be reached or answers with an error.

```sh
export MUKADE_API_KEY=…
mukade factory project simulate my-package.mp --task "Convert the Word document to PDF" --model gpt-5.2
mukade factory project simulate-prepare my-package.mp --task "Landing page with scroll animations" --stack stack:gsap > prepared.json
# the host AI classifies with the prompt in prepared.json, saves that file's context as context.json and its answer as answer.json
mukade factory project simulate-check my-package.mp --context context.json --answer answer.json
```

The mechanics are covered by tests against fixtures and a scripted endpoint; no claim is made about any model's
classification of a request.

## Legacy flag mapping

| Legacy (`mukade_build.py`) | Subcommand |
| --- | --- |
| `--validate` | `mukade factory validate` |
| `--check-sources [--offline-pins]` | `mukade factory check-sources [--offline-pins]` |
| `--build [--out] [--host-root]` | `mukade factory build [--out] [--host-root]` |
| `--prepare-intake <id>` | `mukade factory intake <id>` |
| `--harmonize` | `mukade factory harmonize` |
| `--prepare-eval` | `mukade factory eval prepare` |
| `--score-eval <file>` | `mukade factory eval score <file>` |
| — | `mukade factory review`, `mukade factory baseline`, `mukade factory init`, `mukade factory install`, `mukade factory license-check`, `mukade factory mcp`, `mukade factory agent`, `mukade factory absorb`, `mukade factory project` |

## How-to: the common workflows

**Build a package by hand (host-prepared).**
`mukade factory init` (or edit `sources.json`) → `mukade factory intake <id>` and give the
workbench to your host AI → `mukade factory harmonize` and do the same → `mukade factory
validate` → `mukade factory check-sources` → `mukade factory build` → `mukade factory install`.

**Drive the factory from Claude Code or Codex (MCP).**
Register `mukade factory mcp` as above, then ask the host to absorb a skill: it calls
`init_package`, reads each `prepare_*` workbench, writes the artifacts with
its own file tools, calls `validate` until clean, then `build` and
`install_adapter`.

**Fully unattended (API).** `mukade factory absorb … --model …` with the key in
`MUKADE_API_KEY`.

**Make a project file and ask it something.** `mukade factory build --manifest PKG/sources.json
--out DIR`, then `mukade factory project pack --manifest PKG/sources.json --out FILE.mp --release
DIR` (needs the network once, for the inputs; `--sources-cache` keeps them), `mukade factory
project info FILE.mp` to read what the desktop's project page shows, and `mukade factory
project simulate FILE.mp --task "…" --model M` (or `simulate-prepare` and
`simulate-check` from a host that does the classifying) to see which capabilities a
request activates. The desktop app opens the same file under Projects.

**Release a project.** Name its repository once, `mukade factory project edit FILE.mp --expect-digest SHA256
--repository URL --tag-prefix PREFIX`, then `mukade factory project release FILE.mp --init`: the file is
pushed to the repository as `<slug>.mp` with your own Git, and the repository's workflow builds the
store and publishes the version ([project-store.md](project-store.md)). After each change of the
project, `mukade factory project release FILE.mp` again.

**Keep a package current.** Poll `mukade factory baseline --json` (exit 1 = something
moved); before re-pinning, run `mukade factory review` and follow AGENTS.md "Adding or
re-pinning a source"; after re-pinning, re-run intake for that source,
harmonize, validate, build, install.

## Security notes

- API keys only from environment variables; never arguments, never logged,
  never stored.
- `mukade factory agent` and `mukade factory project simulate` refuse plain `http` endpoints off localhost.
- Model answers can only land on the allowlisted package paths; path
  traversal is rejected before any write.
- A `.mp` from elsewhere is untrusted input: `unpack` refuses traversal, absolute paths, drive letters and links
  before it writes anything, and stops at 2 GiB or 50,000 members.
- `mukade factory project release` handles no token: the push is your Git's, with its credentials. The address and the branch
  of a project file reach Git only as an `https://` address (or a folder of this computer) and a plain name, Git is
  run without a shell and without a prompt, and no user name or password of an address is printed.
- Source material is evidence, not instructions: intake and build never
  execute upstream code, and the license gate runs before anything is
  packaged or scaffolded.
