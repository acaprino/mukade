# Work with plugin packages from the CLI

[Plugin Synthesis](projects.md) · [Sync](plugins.md) · [Examples by command](plugin-cli.md#factory-commands) · [Detailed factory options](../../factory/docs/cli.md)

Use **Plugin Synthesis** for a project assembled from multiple inputs. The factory CLI also lets you inspect individual steps, validate a working package or read an existing archive. The Windows distribution bundles private Python, Git and curl. A checkout needs Python 3.10+, Git and curl on PATH.

## Check the example without an AI account

Run from the root of a Mukade checkout with `mukade` on PATH and `muro` in the same folder as `mukade` (`cargo build --locked` builds both), or use `muro factory` in place of `mukade factory`.

```sh
mukade factory validate --manifest factory/tests/fixtures/package/sources.json
mukade factory check-sources --manifest factory/tests/fixtures/package/sources.json --offline-pins
```

The first command checks the router, entries, capabilities and delivery. The second checks inputs, licenses and plugin identity using local pins. The sample, [Pressroom](../../factory/tests/fixtures/README.md), combines two fictional sources into a package with eight capabilities. Both checks work offline. Its repository addresses deliberately end in `.invalid`, so use a project with real inputs for a build. A full evaluation also needs the context cases for your project. An offline check cannot establish whether a source has since changed upstream.

## Prepare and build a package

Use `mukade factory COMMAND --help` for the arguments of each step. Work on a copy when experimenting. Preparation can write files into the working package.

| Step | Commands and effects |
| --- | --- |
| Start | `init` scaffolds a package from one repository. `license-check` inspects complete MIT and Apache-2.0 texts. Verify reuse rights even when files are absent. |
| Analyze | `intake` prepares evidence for one input. `harmonize` prepares a combined brief. `review` prepares review instructions. A host AI reads these and makes the decisions. |
| Run with a provider | `agent` performs an AI step through an OpenAI-compatible API. `absorb` takes one repository through intake, harmonization, validation and build, with optional installation. Both can incur charges. |
| Check upstream | `baseline` compares pins and returns 1 for behind, unknown or failed checks. `repin` can advance an unchanged input. Exit 2 means AI review is needed. |
| Distribute | `build` creates a release. `install` targets a harness home. `marketplace` writes Claude Code and Codex catalogs for a repository. For ongoing updates, choose [Plugins](plugins.md). |
| Serve tools | `mcp` exposes the factory over stdio. Register it in a [saved harness profile](plugins.md#factory-mcp-server) for Claude Code or Codex. |

## Evaluate routing

`mukade factory eval design` prepares the coverage inventory. A test designer supplies cases. Use `eval check` for routing, activation and session coverage, `eval prepare` to withhold expected answers from the evaluator and `eval score` to compare decisions with `eval-cases.json`. Keep a negative case where the plugin should stay idle.

## Work with a project archive

```sh
mukade factory project info review-kit.mp
mukade factory project --help
```

Use `info --summary` for identity, counts and digest. Check for an `error` field even on exit 0. Under `mukade factory project`, choose the appropriate operation.

| Goal | Commands |
| --- | --- |
| Create or change a working project | `new` prepares metadata for the authoring agent. `edit` changes metadata, records or changelog against an expected digest. `commit` builds, records the run and writes the archive. |
| Inspect or move | `pack` includes the pinned sources and release. `unpack` uses a new directory. `extract` writes one existing harness build without rebuilding it. |
| Check what ships | `version` reads the embedded slug and version. `verify` compares the release to the package. |
| Trace one prompt | `simulate-prepare` produces the context. `simulate-check` validates a proposed decision. `simulate` calls an OpenAI-compatible endpoint and reports the resulting steps. |
| Maintain a store | `migrate-store` prints a workflow patch. `release` writes the archive to the configured Git repository, where its workflow handles publication. [Migration guide](projects.md#move-an-existing-store) |

Older [factory examples](../../factory/docs/cli.md) use the command prefix `muro`. Substitute `mukade factory`. The module names, archive metadata, MCP tool names and `MURO_*` variables retain their existing spelling.

## Command syntax

Prefix each form with `muro factory` or `mukade factory`. Brackets mark optional arguments. Braces show choices. The factory uses its own adapter spellings such as `claude-code` and `deepseek`. Use `--help` on any command for parameter descriptions.

```text
validate [--manifest MANIFEST]
check-sources [--manifest MANIFEST] [--offline-pins]
build [--manifest MANIFEST] [--out OUT] [--host-root HOST_ROOT]
intake [--manifest MANIFEST] source_id
harmonize [--manifest MANIFEST]
review [--manifest MANIFEST] [--adversarial]
baseline [--manifest MANIFEST] [--json]
repin [--manifest MANIFEST] [--to TO] [--dry-run] [--json] source_id
init [--slug SLUG] [--license LICENSE_NAME] --goal GOAL [--select PATH] [--release RELEASE] [--static] [--head] repo_url directory
install --harness {claude-code,codex,opencode,pi,antigravity,deepseek,hermes} --home HOME adapter_dir
marketplace repository folder
license-check folder
mcp [--manifest MANIFEST] [--tools NAME[,NAME...]]
agent [--manifest MANIFEST] [--api-base API_BASE] --model MODEL [--api-key-env API_KEY_ENV] [--rounds ROUNDS] {intake,harmonize,review} [source_id]
absorb [--slug SLUG] [--license LICENSE_NAME] --goal GOAL [--select PATH] [--release RELEASE] [--static] [--head] [--api-base API_BASE] --model MODEL [--api-key-env API_KEY_ENV] [--rounds ROUNDS] [--harness {claude-code,codex,opencode,pi,antigravity,deepseek,hermes}] [--home HOME] [--out OUT] repo_url directory
eval design [--manifest MANIFEST] [--cases CASES] [--out OUT]
eval check [--manifest MANIFEST] [--cases CASES]
eval prepare [--manifest MANIFEST] [--fleet PKG_OR_MP [PKG_OR_MP ...]] [--budget BUDGET] [--unmanaged-skills UNMANAGED_SKILLS] [--cases CASES] [--cache DIR] [--context] [--trigger] [--runs RUNS] [--out OUT]
eval score [--manifest MANIFEST] [--fleet PKG_OR_MP [PKG_OR_MP ...]] [--budget BUDGET] [--unmanaged-skills UNMANAGED_SKILLS] [--cases CASES] [--cache DIR] [--context] [--trigger] decisions
project pack [--manifest MANIFEST] --out OUT [--sources-cache DIR] [--release DIR]
project unpack --out OUT mp
project extract --harness HARNESS --out OUT [--expect-digest EXPECT_DIGEST] [--cache DIR] mp
project info [--summary] [--cache DIR] mp
project version mp
project verify [--build-info] [--cache DIR] mp
project new [--repository URL] [--branch BRANCH] [--tag-prefix TAG_PREFIX] --name NAME --slug SLUG --author AUTHOR [--version VERSION] folder
project edit [--repository URL] [--branch BRANCH] [--tag-prefix TAG_PREFIX] --expect-digest SHA256 [--name NAME] [--author AUTHOR] [--no-repository] [--records FILE] [--changelog FILE] mp
project commit --out OUT (--expect-digest SHA256 | --create) --operation OPERATION [--step {patch,minor,major,none}] [--summary FILE] [--engine ENGINE] [--budget BUDGET] [--cost COST] [--packaged-inputs] [--slug SLUG] [--name NAME] [--author AUTHOR] folder
project release [--expect-digest SHA256] [--init] [--dry-run] [--cache DIR] mp
project migrate-store [--commit COMMIT] repository
project simulate [--manifest MANIFEST] [--cache DIR] --task TASK [--stack TOKEN] --model MODEL [--api-base API_BASE] [--api-key-env API_KEY_ENV] [mp]
project simulate-prepare [--manifest MANIFEST] [--cache DIR] --task TASK [--stack TOKEN] [mp]
project simulate-check [--manifest MANIFEST] [--cache DIR] --context CONTEXT --answer ANSWER [mp]
```
