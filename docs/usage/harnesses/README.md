# Choose a harness

[User manual](../README.md) · [Profiles and executables](../configuration.md) · [Technical notes](../../harnesses/README.md)

A session reader, a destination writer and a program Mukade can launch are separate capabilities. For example, Hermes can answer a prompt and join a room even though it has no model-list command. Check your installation with `mukade harnesses --json`.

## Quick launch

Press **Ctrl+Shift+N** anywhere in Mukade or choose **Harnesses → Quick launch…**. To start with a particular copy, select it and choose **Launch in…**. From Sessions, use the **+** menu for Quick launch. Press **Shift+S** or choose **More about the session → Launch in this folder…** to reuse the current project without resuming the conversation.

| Shortcut | Opens the folder picker for | Base command |
| --- | --- | --- |
| **Alt+1** | [Claude Code](claude-code.md#quick-launch) | `claude` |
| **Alt+2** | [Codex CLI](codex.md#quick-launch) | `codex` |
| **Alt+3** | [OpenCode](opencode.md#quick-launch) | `opencode` |
| **Alt+4** | [Pi](pi.md#quick-launch) | `pi` |
| **Alt+5** | [Hermes Agent](hermes-agent.md#quick-launch) | `hermes` |
| **Alt+6** | [DeepSeek Harness](deepseek-harness.md#quick-launch) | `dsh web` |
| **Alt+7** | [Antigravity CLI](antigravity.md#quick-launch) | `agy` |

1. Check **Installation**. The general shortcut starts with the last launched harness when available. A numbered shortcut starts with that harness and its own recent folders. Select a different installation to change profiles.
2. **All recent** combines the last 20 distinct folders across harnesses. **This harness** combines the selected harness's copies. Both include session listings and folders opened through Quick launch, newest first. Type to filter, use the arrows and press **Enter** to choose. Use **Browse…** or **Path** for another folder. If a folder moved, enter its new full path.
3. Check the command preview. **Flag guide** opens the selected CLI's switches, effects and source. Options vary with the installed version. Check its `--help` if a flag is rejected.
4. Choose **Launch** or press **Ctrl+Enter** from the form. A new terminal opens with that copy's profile and the chosen working folder. On macOS use **Command** for **Ctrl** and **Option** for **Alt**.

### Save or clear defaults

Initially Mukade adds no optional flags. Change a setting for one launch, or select **Save as defaults** to remember it across Quick launches of that harness, including other copies. To clear it, select **Use CLI settings** where available, uncheck every option and choose **Clear defaults**. Paths, copy choices and defaults stay in local desktop storage. **Open terminal**, **Resume**, **Start in**, room launches and direct [Vago commands](../vago.md#launch-in-a-project-folder) keep their own settings.

> **Warning** Allowing automatic approvals can let an agent edit files or run commands without asking. Codex `--yolo` also disables the sandbox. Review the folder and the highlighted warning on every launch, especially when using saved defaults.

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
