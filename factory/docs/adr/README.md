# Mukade factory decisions

[Mukade decisions](../../../docs/adr/README.md) · [Project guide](../../../docs/usage/projects.md) · [Factory CLI](../cli.md) · [Verification](../../../docs/verification/)

Use these decisions when authoring, verifying or distributing a **combined package**. To configure
skills already installed on a profile, start with [Mukade 0010](../../../docs/adr/ADR-0010-native-plugin-orchestration.md).
A combined package can share a project file with a collection of original plugins.
The desktop distribution includes the factory records. Links to source files, tests and Mukade
guides refer to the full repository.

**Accepted** records approval of the original decision. **Proposed** means the wording awaits
separate approval, even when the feature ships. The first four sections describe current behavior.
The deferred design is listed separately.

## Choose a delivery path

| Question | Factory decision | Status |
| --- | --- | --- |
| What belongs to a package and what belongs to the factory? | [0001 · Package identity, inputs and generated releases](ADR-0001-factory-and-coordinator.md) | Accepted |
| Which operation belongs to the host, CLI or API client? | [0021 · Factory commands, MCP and unattended runs](ADR-0021-factory-cli-executable.md) | Proposed |
| What does the project graph show and what can I export? | [0028 · Archive, inspection and host export](ADR-0028-desktop-projects-and-sync.md) | Proposed |
| Which edits require an agent and what can it change? | [0032 · Desktop jobs, cost and safe saves](ADR-0032-desktop-projects-write-side.md) | Proposed |

## Review sources and changes

| Question | Factory decision | Status |
| --- | --- | --- |
| Which revision did the author read? | [0009 · Release, static and head pins](ADR-0009-pin-mode-per-source.md) | Proposed |
| Which files and media must travel? | [0026 · Coverage, omissions and runtime resources](ADR-0026-source-coverage-evidence-at-intake.md) | Proposed |
| What licensing evidence must accompany them? | [0038 · License scope, notices and third-party credits](ADR-0038-multi-section-license-files.md) | Proposed |
| How do multiple sources work together? | [0008 · Intake, relations and harmonization](ADR-0008-llm-owned-intake-and-unification.md) | Proposed |
| What wording and requirements must survive? | [0017 · Source fidelity and documented collisions](ADR-0017-absorbed-content-is-not-altered.md) | Proposed |
| How are owner instructions bound to the review? | [0024 · Files, digests and deliberate omissions](ADR-0024-custom-instructions-markdown.md) | Proposed |
| When can a build or pin change reuse the review? | [0040 · Offline builds and mechanical updates](ADR-0040-runs-that-spend-nothing.md) | Proposed |

## Run the combined package

| Question | Factory decision | Status |
| --- | --- | --- |
| How does the host find an entry? | [0014 · Discovery, shared catalog and skill limits](ADR-0014-discovery-entries.md) | Proposed |
| Who decides what the request means? | [0003 · Model selection and runtime validation](ADR-0003-ai-owned-intent-classification.md) | Proposed |
| Which steps must precede others or cannot coexist? | [0012 · Dependencies, conflicts and output ownership](ADR-0012-data-flow-and-conditional-prerequisites.md) | Proposed |
| What proves this particular step is complete? | [0018 · Intent-specific checks and evidence](ADR-0018-checks-scoped-to-the-step-intent.md) | Proposed |
| What can a coordinator resume or write? | [0043 · Transport, state location and single writer](ADR-0043-coordinator-transport-and-state.md) | Proposed |

## Deliver, evaluate and publish

| Question | Factory decision | Status |
| --- | --- | --- |
| How are skills, commands, policies and hooks delivered? | [0016 · Delivery choices and host support](ADR-0016-delivery-form-and-self-registering-releases.md) | Proposed |
| Which MCP servers and tools may ship? | [0033 · Reviewed servers, owner choices and package tools](ADR-0033-package-mcp-server.md) | Proposed |
| What can a reader explore offline? | [0010 · Generated release guide](ADR-0010-release-html-guide.md) | Proposed |
| What separates a good route from correct session behavior? | [0047 · Discovery, intent and context evaluations](ADR-0047-context-evaluations.md) | Proposed |
| Which build reaches the store? | [0034 · Store workflow, checks and retry rules](ADR-0034-project-stores.md) | Proposed |

## Deferred design

[0020 · Package documentation based on upstream manuals](ADR-0020-official-package-documentation.md)
remains **Proposed**. The owner deferred implementation. Current releases use the generated guide
and per-host installation instructions.

## Historical references

Older comments, instructions and verification records cite the factory numbering, sometimes under
the name Muro. Use the table to follow a retired ID. The
[previous edition](https://github.com/acaprino/mukade/tree/da9a3364ee2f5169f04e7e2c20011b1fa0adb786/factory/docs/adr)
preserves the full texts at the start of this revision, including approval history.

| Retired factory IDs | Where the decision lives now |
| --- | --- |
| 0002 | The two-prompt design and four-rule router were accepted on 2026-11-09. See [0001](ADR-0001-factory-and-coordinator.md) for identity, [0003](ADR-0003-ai-owned-intent-classification.md) for the later routing contract and [0038](ADR-0038-multi-section-license-files.md) for licensing. |
| 0004 | [0012](ADR-0012-data-flow-and-conditional-prerequisites.md) covers ownership and conflicts. [0043](ADR-0043-coordinator-transport-and-state.md) covers the writer lock. |
| 0005, 0006, 0025 | [0038 · License files, Apache notices and declared credits](ADR-0038-multi-section-license-files.md) |
| 0007, 0039, 0044 | [0016 · Runtime dependencies, Antigravity and explicit commands](ADR-0016-delivery-form-and-self-registering-releases.md) |
| 0011 | [0001 · Separate package and factory](ADR-0001-factory-and-coordinator.md) |
| 0013 | [0043 · Runtime lifecycle and isolation](ADR-0043-coordinator-transport-and-state.md) |
| 0015 | [0008 · Source scope](ADR-0008-llm-owned-intake-and-unification.md), [0003 · Selection](ADR-0003-ai-owned-intent-classification.md), [0018 · Checks](ADR-0018-checks-scoped-to-the-step-intent.md) and [0047 · Evaluation](ADR-0047-context-evaluations.md) |
| 0019, 0037, 0042, 0045 | Retired before this revision. See [Mukade 0010 · Native workflows and compatibility](../../../docs/adr/ADR-0010-native-plugin-orchestration.md#compatibility) and [factory 0014 · Package discovery](ADR-0014-discovery-entries.md). |
| 0022 | [0021 · Agent commands and MCP](ADR-0021-factory-cli-executable.md) |
| 0023, 0031 | [Mukade 0013 · Shared desktop and process boundaries](../../../docs/adr/ADR-0013-desktop-and-command-boundaries.md) and [Mukade 0014 · Registry](../../../docs/adr/ADR-0014-plugin-sync-and-recovery.md) |
| 0027 | [0026 · Binary media](ADR-0026-source-coverage-evidence-at-intake.md) |
| 0029 | [Mukade 0014 · Removal and recovery](../../../docs/adr/ADR-0014-plugin-sync-and-recovery.md) |
| 0030 | [0033 · Servers supplied by sources](ADR-0033-package-mcp-server.md) |
| 0035 | [0028 · Export one host](ADR-0028-desktop-projects-and-sync.md#export-one-host) |
| 0036 | [0008 · Study relationships](ADR-0008-llm-owned-intake-and-unification.md) |
| 0041 | [0008 · Harmonization](ADR-0008-llm-owned-intake-and-unification.md), [0014 · Discovery](ADR-0014-discovery-entries.md), [0047 · Evaluation](ADR-0047-context-evaluations.md) and [Mukade 0014 · Sync overlaps](../../../docs/adr/ADR-0014-plugin-sync-and-recovery.md) |
| 0046 | [0032 · Authoring agents and spending limits](ADR-0032-desktop-projects-write-side.md) |

Keep retired numbers reserved. Qualify cross-project references with **Mukade** or **factory**.
Paths in factory metadata start at `factory/`. Update the relevant table when a decision changes
and keep measurements in [verification records](../../../docs/verification/).
