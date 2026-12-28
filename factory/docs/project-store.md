# A project's repository is a plugin store

Design record: [ADR-0034](adr/ADR-0034-project-stores.md). The workflow:
[`.github/workflows/project-store.yml`](../../.github/workflows/project-store.yml).

## The model

1. A Mukade project is one file, `<slug>.mp`. It carries everything: the package, the inputs at their pins, the
   records, the history, the changelog and the built plugin.
2. A project's repository is a plugin store. It holds the file and what is generated from it.
3. A push of the file is a release: the store is written again from the file and the version is tagged.
4. Nothing of the project lives unpacked in the repository. To change the plugin, change the file in Mukade.
5. Mukade owns the build as one reusable workflow, so no store repository copies any logic.

## What a store repository holds

```text
<slug>.mp                           the project file: the only source
<slug>/                             generated: the plugin, as the file carries it (its release/<slug>/)
  adapters/<harness>/
.claude-plugin/marketplace.json     generated: the Claude Code marketplace of the repository
.agents/plugins/marketplace.json    generated: the Codex marketplace of the repository
releases/<tag>.md                   generated: the notes of each release
.github/workflows/release.yml       the caller below
.github/store-lab.json              optional data for structured outputs
tests/                              optional: the repository's own tests
README.md, LICENSE                  the repository's own
```

Never edit a generated path by hand: the next release replaces `<slug>/` whole and writes the others again.
Anyone installs the plugin from the repository's address, for example
`claude plugin marketplace add <owner>/<repository>`.

## The caller

Copy this as `.github/workflows/release.yml`, or let `mukade factory project release --init` write it. Put your branch in
`branches`, and in place of `<ref>` a full Mukade commit that holds the workflow. That
ref is the Mukade that runs: the factory is checked out at the commit of the workflow you call.

```yaml
name: Release
on:
  push:
    branches: [main]
    paths: ['*.mp']
  workflow_dispatch:
permissions: { contents: write }
jobs:
  store:
    uses: acaprino/mukade/.github/workflows/project-store.yml@<ref>
    with:
      mukade_ref: <ref>
```

`permissions: contents: write` is needed: a called workflow can lower what the token may do, never raise it. No
secret is used. Do not give the caller a `concurrency` group of its own with the same name as the called
workflow's (`project-store-` and the pushed ref).

Inputs, all optional, under `with:`:

| Input | Default | What it is |
| --- | --- | --- |
| `project` | the only `.mp` at the root | The file's name, when the root holds several |
| `tests` | `tests` | The folder of the repository's own tests; skipped when it is absent |
| `packaged_inputs` | `false` | Build from the pinned input copies inside the `.mp` when a source ref or repository is no longer available |
| `mukade_ref` | none | The commit or tag of Mukade to run, only if a run fails with "The runner did not say which commit of Mukade this workflow is from" |

## Releasing from your computer

`mukade factory project release <slug>.mp` puts the file into the repository its `project.json` names, with your own Git:

```sh
mukade factory project edit <slug>.mp --expect-digest <sha256> --repository https://github.com/<owner>/<repository> --tag-prefix <slug>-v
mukade factory project release <slug>.mp --init
```

It checks the file as the workflow will (`mukade factory project verify`, the version, the tag, the built plugin), fetches the tip
of the branch, and commits the file as `<slug>.mp` on top of it with the message `<name> <version>`. Then it pushes,
and the push is the release. `--init` adds the caller above for the project's branch, pinned to the tag of the Mukade
that runs the command (`v<version>`), when the repository has no workflow that calls the store workflow; without
it the command warns that nothing will build the store. `--dry-run` pushes nothing and says what it would push.

The same file pushed twice does nothing. Another file under a version whose tag exists is refused before it leaves,
with the sentence of the table below. A branch that moved is reported as Git says it, and nothing is forced. The
command is in [the command reference](cli.md#mukade-factory-project-release-filemp---expect-digest-sha256---init---dry-run---cache-dir).

Mukade handles no token: the push uses the credentials your Git already has. A credential that adds a file under
`.github/workflows/` may need the right to change workflows (on GitHub, the `workflow` scope of a token).

The desktop app does the same from the workspace of an open project: **Release…**, which runs this command through the
runtime's `release_project` and has one switch for `--init`. It is described in
[the project guide](../../docs/usage/projects.md#5-choose-where-it-goes).

## What a push does

The job `gate` reads only:

1. It checks out the repository into `store/` and Mukade into `factory/`, at the commit of the called workflow.
2. It finds the project file: the input `project`, or the only `.mp` at the root. None or several is an error.
3. It runs `mukade factory project verify` and `mukade factory project unpack`.
4. It reads the identity and applies the rules below.
5. For a version that has no tag yet, the package must validate and build.
   By default the gate verifies and fetches the source pins from their repositories. Set `packaged_inputs: true`
   to run the build on the vetted input copies the project carries when those pins are no longer available.
6. The [store lab](#store-lab) checks the carried release. A new version then runs `python -m pytest -q <tests>`
   when that directory exists. A failed check blocks publication.

The job `publish` writes, and runs only for a release:

7. It replaces `<slug>/` with the release the file carries, writes the root marketplaces
   (`mukade factory marketplace . <slug>`) and writes `releases/<tag>.md`: the top entry of the file's `CHANGELOG.md` and
   one line that names the repository, the SHA-256 of the file and Mukade's commit.
8. It commits those paths only, as `github-actions[bot]`, pushes the commit and the tag together, and creates
   the GitHub release with `<slug>.mp`, `<slug>-<version>.zip` (the folder `<slug>/`) and the `.sha256` of each.
   When the branch already holds the same paths there is nothing to commit: it pushes only the tag.

What is published is what the file holds. The build of step 5 is a check, not what ships.

The generated commit does not start the caller again: a push made with the workflow's own token starts no
workflow, and the commit touches no `*.mp` file.

One release runs at a time for a branch. A run that waits is replaced by a newer one that waits.

## A protected branch

A rule that asks for a pull request refuses the commit of step 8, because the workflow pushes with its own token. Bring
the generated store in the pull request that brings the file: the run after the merge only puts the tag on the merged
commit and creates the release.

The caller must pin a Mukade that has this section. An older one writes the pushed commit in the notes, which a pull
request cannot know: move the pin in the same pull request.

On the branch of the pull request, on Linux or WSL, with `$MUKADE` a checkout of Mukade at the `<ref>` of the caller and
`$work` a new folder:

```sh
export MUKADE_ROOT="$MUKADE/factory" PYTHONPATH="$MUKADE/factory"
python -m mukade project unpack <slug>.mp --out "$work"
rm -rf <slug>
cp -a "$work/release/<slug>" <slug>
python -m mukade marketplace . <slug>
python "$MUKADE/.github/scripts/project_store.py" notes --unpacked "$work" --out "releases/<tag>.md" \
  --name "<name>" --version "<version>" --file "<slug>.mp" --sha256 "$(sha256sum <slug>.mp | cut -d ' ' -f 1)" \
  --calling "<owner>/<repository>" --mukade "$(git -C "$MUKADE" rev-parse HEAD)"
git add --all --force -- <slug> .claude-plugin/marketplace.json .agents/plugins/marketplace.json "releases/<tag>.md"
```

Run [the store lab](#store-lab) and [the repository's own tests](#the-repositorys-own-tests) before the merge. With the
merge the version reaches whoever installs from the branch, and the gate runs only after it.

The run compares every byte and the executable bits, which Git for Windows does not record. If the store comes from
another Mukade commit, or a generated file was edited, the run has something to commit: it stops, red, lists those files
and makes neither the tag nor the release.

`mukade factory project release` and the app's **Release…** push the file alone. The rule refuses that push too, unless
your account may bypass it. Then the run stops as above: bring the generated store in a pull request and run the workflow
by hand, because a merge that changes no `*.mp` file does not start it.

## The rules

Each one stops the run, red, with one sentence.

- The file is named `<slug>.mp`, where the slug is the plugin's id, and it is at the root of the repository.
- When `project.json` names a repository, it is the calling one. Only `owner/name` is compared, in any case,
  with or without `.git` and a trailing slash. The branch it names is the pushed one.
- The tag is `<tag_prefix><version>`: the prefix of `project.json`, or `<slug>-v` for a project that names no
  repository. The version and the tag hold only letters, digits, dots, underscores and hyphens.
- The file carries a built plugin (`release/<slug>/`). `mukade factory project verify` passes a file without one; a store
  cannot publish it.
- `<slug>/` in the repository is absent or an earlier build of the same plugin. A plugin cannot be named
  `releases`.

The tag decides what the run does:

| The tag `<tag_prefix><version>` | The run |
| --- | --- |
| does not exist | releases |
| exists, and the `.mp` of its GitHub release has the SHA-256 of the pushed file | runs the lab again without publishing |
| exists, with another file | fails: "the same version was already released from another file: change the version" |
| exists, was made from this file, and its release lacks the `.mp` | finishes the release an earlier run left half way |

`publish` stops, red, when the branch moved after the push: run the workflow by hand to release the file the
branch holds now. It also stops when `<slug>/` in the tagged commit is not the release that the file carries.

## Store lab

The read-only job runs the lab even without a tests folder. A retry of an interrupted release and a manual
rerun of an already published version check the carried release again. Only a new release compares its
scripts, capabilities and prompts against the separate build. When updating a caller, pin the workflow
and any explicit `mukade_ref` to the same published revision that contains the lab.

Run the same check in a Mukade checkout with an unpacked, verified project you trust. It executes the
project's Python launchers. Use `--build <output-directory>` to compare with a fresh build too.

```sh
python -m mukade.store_lab <unpacked> --store <repository> --report store-lab.json
```

The Actions summary gives the counts. The `store-lab-<slug>-<attempt>` artifact contains the JSON report,
including the failed stage if the check stops. It records catalog size in UTF-8 bytes for the focused
and full views. Model token counts depend on the tokenizer.

- The lab checks the adapters, discovery descriptions, session policy and declared commands.
  It exercises the exported coordinator through MCP in fresh temporary projects.
- It replays authored routes and alternatives in both views, with synthetic outputs and check evidence.
  If the project has no routing suite it uses the guide examples. A capability-only expectation with
  ambiguous intent or conditional prerequisites gets graph validation and appears in `graph_only`.
- When applicable it tests refusals, resume, replacement of saved outputs, retirement of unchecked
  outputs and repeated completion. A delivery-only project gets file and discovery checks.
- Trigger cases are checked against exposed skills. The lab makes no model calls. Use the separate
  model evaluations for classification quality and real host sessions for end-to-end behavior.

The lab reports `coverage_gaps` and `context`. It checks either the portable
`context-eval-cases.json` or the store's `.github/context-cases.json` against
the original evidence, reviewed policy digest and paired intent cases. If both
exist each must pass. Use one authoritative copy. Older projects can replay
without one and show `unreviewed`. The current lab also checks the actual
Antigravity rule file or its SessionStart registration. Host behavior remains
`unobserved` until a separate [context evaluation](cli.md) is performed.
An older pinned workflow needs a factory update to run these new checks.

For a custom output contract, put data in `.github/store-lab.json`. The lab copies each file from inside
the store to each temporary project under its basename. File names must be distinct. The `outputs` object
supplies values by declared output key. For example, a store that validates a local sample can use
`{"files":["examples/sample.txt"],"outputs":{"draft":{"file":"sample.txt"}}}`.

The same file can add `cases` in the format of `eval-cases.json`. Give each store case its own id
and explicit selections for each selected route. These cases supplement the project's suite.
The report lists any `uncovered_intents` so the author can add a specific exercise.

### Review a change

1. Work from a copy of the verified project. Keep the last accepted file and its SHA-256.
   Record the source change, the outcome it serves, its closest alternative and the observable
   difference. Revisit existing consumers, exclusions, commands and policy after every merge or re-pin.
   If a package carries its own prompts or runtime, review the override too.
2. Update the project's routing cases for portable behavior. Give a selected case the ordered
   `capabilities` and matching `selections`. Use a separate complete expectation for each valid
   alternative. Repeat a capability with distinct `step_id` values. Include each conditional
   prerequisite's `requires` and `applies`. Reserve store fixtures for repository-specific exercises.
   Only the project's cases go into the ordinary blind routing evaluation.
3. Keep the candidate separate until it validates, builds and passes the lab. A prompt shipped to
   users changes the release and needs a new package version. A classification rule change also
   changes the catalog binding. Prepare new decisions on the new context. Keep the original result
   available if a retry fails.
4. Run store tests on the same candidate. Challenge a successful tool exit with a deliberately broken
   artifact. Inspect the result a user receives. For each changed producer check a second turn with a
   current input and one with an obsolete input. The lab samples one eligible handoff per project.
   Use store tests for additional links and effects specific to a tool or host.

### Read the evidence

| Signal | How to act |
| --- | --- |
| `status: failed` | Read `stage` and `error`. Reproduce the smallest failure on that file. Keep the negative case when fixing it. |
| `uncovered_intents` | Add a realistic request and its expected capability and intent. Count pairs because an intent can occur on different stack variants. |
| `graph_only` | Review the request and its source. Supply the intended operation and conditional judgments only when justified. Preserve unresolved alternatives and report them. |
| `outcomes`, `replays` | Each completed route gets two passes with the same authored decision. The result checks the exported coordinator's behavior in focused and full views. |
| `handoffs`, `refusals` | Zero means no such probe completed. Confirm that a suitable route exists before making a claim about state or rejection. |
| `trigger_cases_validated` | Counts well-formed cases with known skills. A fresh host must still decide whether to invoke or abstain. |
| `catalog_bytes` | Compare compact UTF-8 catalog payloads for the same cases. Measure model tokens, cache behavior, costs and latency separately. |

The two coverage lists are findings for review. A passing run can contain either. For a live comparison,
keep prompts, project state, model, tools and permissions matched across versions except for the change
under study. Record the version, sample size, misses, extra activations, wrong routes, final state and cost.
Report unavailable trials explicitly.

### Separate blind trials

When the suites exist, prepare each trial in a fresh directory. Give the evaluator only the generated
blind material. Keep the authored answers, label mapping, prior reports and replay results out of its
context. Use separate fresh sessions for repeated activation trials. Save decisions outside the workbench.

```sh
python -m mukade eval prepare --manifest "$project/sources.json" --out "$work/routes"
python -m mukade eval prepare --manifest "$project/sources.json" --trigger --runs 3 --out "$work/triggers"
python -m mukade eval score "$answers/routes.json" --manifest "$project/sources.json"
python -m mukade eval score "$answers/triggers" --manifest "$project/sources.json" --trigger
```

Three trials illustrate the procedure. Choose and record the actual sample size.
For co-installed packages use `--trigger --fleet` with the target's actual skill budget and unmanaged
count. Test a reported symptom, a request spanning two packages and a similar request requiring neither.
See the [research notes](papers/README.md#dalla-ricerca-alla-verifica).

## The repository's own tests

They run on the unpacked file, before anything is written, with a token that only reads. Three environment
variables say where things are:

- `MUKADE_ROOT`: the `factory/` directory of the Mukade checkout. It is also on `PYTHONPATH`, so `import mukade` works.
- `MUKADE_PROJECT`: the unpacked project (`sources.json`, `capabilities/`, `inputs/`, `release/<slug>/`, ...).
- `MUKADE_BUILD` points to the freshly built plugin directory (`build/<slug>/`). Tests can reuse this build.

Existing store callers can pass `muro_ref`. For new workflows use `mukade_ref`. Before uploading a new-format archive to a store pinned to an earlier reader, [preview the migration](../../docs/usage/projects.md#move-an-existing-store).
Older test scripts can still read `MURO_ROOT`, `MURO_PROJECT` and `MURO_BUILD`.

Only `pytest` is installed for them.

## Not done yet

- Taking a newer file from the repository: neither a command nor an action of the app does it.
- No release has been made from the app. Its action (**Release…**, `release_project`) is written and tested against
  stand-ins only: see "Not run" in the ADR.
- A second release of a store that this workflow wrote: no real repository has made one.
- Git LFS. The file is committed as it is. GitHub refuses a file over 100 MB, and the run reads the file of a
  tagged commit through an interface with the same limit.
- Releasing from your computer to [a protected branch](#a-protected-branch): neither the command nor the app brings
  the generated store.
- The workflow has run on a probe repository (`docs/verification/2026-11-25-project-store.md`) and released two real
  projects at their first run (`docs/verification/2026-11-26-project-store-real-repositories.md`). See "Not run" in
  the ADR and in the second record for what those runs do not show.
