# Native session formats

Use the [compatibility matrix](../usage/harnesses/README.md) for commands and current support. The following engineering notes retain the upstream versions, observed records and evidence behind the adapters. A verified behavior in one version may change in a later one.

| Reader | Investigate |
| --- | --- |
| [Claude Code](claude-code.md) | Project directory naming, parent chains, agent files and compact boundaries |
| [Codex CLI](codex.md) | Rollouts, thread metadata, rollbacks, encrypted fields and hosted rows |
| [OpenCode](opencode.md) | SQLite discovery, standalone export and native import documents |
| [Pi](pi.md) | Session trees, leaves, fork paths and reasoning payloads |
| [Hermes Agent](hermes-agent.md) | Profile databases, rotated histories and the native importer |
| [DeepSeek Harness](deepseek-harness.md) | Compressed frames, profile patches and session headers |
| [Antigravity CLI](antigravity.md) | Conversation databases, protobuf steps and the CLI writer |
| [Antigravity IDE](antigravity-ide.md) | Shared read format and separate IDE home |
| [VS Code Copilot](vscode-copilot.md) | Workspace metadata, delta logs and snapshots |

[Architecture](../architecture.md) · [Store catalog](../reference/harness-catalog.md) · [Interchange rules](../session-interchange-spec.md) · [Live tests](../live-tests.md)
