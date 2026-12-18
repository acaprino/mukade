# Choose a harness

[User manual](../README.md) · [Profiles and executables](../configuration.md) · [Technical notes](../../harnesses/README.md)

A session reader, a destination writer and a program Mukade can launch are separate capabilities. For example, Hermes can answer a prompt and join a room even though it has no model-list command. Check your installation with `mukade harnesses --json`.

## The nine harnesses

All nine can supply readable local conversations. **Launch** starts an agent in a [room](../chat.md). **Connect** adds persistent user-scope MCP tools. **Start in** opens an agent on a [project handoff note](../work-and-handoff.md).

| Harness | CLI ID | Destination | Ask | Model list | Chat | Start in |
| --- | --- | --- | --- | --- | --- | --- |
| [Claude Code](claude-code.md) | `claude_code` | Yes | Yes | Aliases | Launch, connect | Yes |
| [Codex CLI](codex.md) | `codex` | Yes | Yes | Harness | Launch, connect, trust | Yes |
| [OpenCode](opencode.md) | `opencode` | Yes | Yes | Harness | Launch, connect | — |
| [Pi](pi.md) | `pi` | Yes | Yes | Harness | Launch, connect | — |
| [Hermes Agent](hermes-agent.md) | `hermes` | Yes | Yes | — | Launch, trust | — |
| [DeepSeek Harness](deepseek-harness.md) | `deepseek_harness` | Yes | Yes | — | Launch | — |
| [Antigravity CLI](antigravity.md) | `antigravity` | Yes | Yes | — | Launch, connect | Yes |
| [Antigravity IDE](antigravity-ide.md) | `antigravity_ide` | — | — | — | — | — |
| [VS Code Copilot](vscode-copilot.md) | `vscode_copilot` | — | — | — | — | — |

A dash means Mukade does not offer that operation for this target. IDE users can open the original conversation in the IDE or [copy it out](../moving-sessions.md). A source-only destination is refused with exit 2.

## How each destination is written

These are **headless** command forms. Use the actual path and arguments in your receipt, followed by a prompt. Set the destination profile and run from its project folder.

| Destination | Native storage | Resume prefix | Native compaction |
| --- | --- | --- | --- |
| Claude Code | Project JSONL | `claude -p --resume ID` | Yes |
| Codex | Rollout JSONL | `codex exec resume ID` | Yes |
| OpenCode | `session import --standalone` | `opencode run --standalone --session ID` | Yes |
| Pi | Project JSONL | `pi -p --session FILE` | Yes |
| Hermes | `sessions import`, historical tools as text | `hermes chat -Q --resume ID -q` | — |
| DeepSeek | Compressed session log | `dsh --profile headless --session-id ID` | — |
| Antigravity CLI | Conversation database, historical tools as text | `agy --conversation ID --output-format json -p` | — |

For the first four, an agent can also generate a [new summary](../what-travels.md) as a source. Historical tool translation varies by tool, arguments and destination shell. See the [tool tables](../../tool-conversion-tables.md) and [recorded verification](../../verification/harness-support.md) for version-specific details.
