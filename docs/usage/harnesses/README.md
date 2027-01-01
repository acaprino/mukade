# Choose a harness

[User manual](../README.md) · [Profiles and executables](../configuration.md) · [Technical notes](../../harnesses/README.md)

A session reader, a destination writer and a program Mukade can launch are separate capabilities. For example, Hermes can answer a prompt and join a room even though it has no model-list command. Check your installation with `mukade harnesses --json`.

## Quick launch

Press **Ctrl+Shift+N**, use the terminal button in the title bar or choose **Harnesses → Quick launch…**. To start with a particular copy, select it and choose **Launch in…**. From Sessions, use the **+** menu for Quick launch. Press **Shift+S** or choose **More about the session → Launch in this folder…** to reuse the current project without resuming the conversation.

| Shortcut | Opens the folder picker for | Base command |
| --- | --- | --- |
| **Alt+1** | [Claude Code](claude-code.md#quick-launch) | `claude` |
| **Alt+2** | [Codex CLI](codex.md#quick-launch) | `codex` |
| **Alt+3** | [OpenCode](opencode.md#quick-launch) | `opencode` |
| **Alt+4** | [Pi](pi.md#quick-launch) | `pi` |
| **Alt+5** | [Hermes Agent](hermes-agent.md#quick-launch) | `hermes` |
| **Alt+6** | [DeepSeek Harness](deepseek-harness.md#quick-launch) | `dsh web` |
| **Alt+7** | [Antigravity CLI](antigravity.md#quick-launch) | `agy` |

### Focus and Matrix

1. **All recent** lists the 20 most recent distinct folders from session listings and successful launches. **This harness** combines that harness's copies. Type to filter and use **↑** and **↓** to change the selection. Paste an absolute path, choose **Path** to type one or use **Browse…**. Check the full path below the command.
2. Choose a harness with a numbered key or **Alt+1** through **Alt+7**. The numbers stay fixed when a CLI is missing. In an empty search field **←** and **→** switch harnesses. Check **Installation** to select a system or portable profile. Switching targets preserves the selected project.
3. Choose **CLI settings** (or the current flags) to open **Launch options**. **Flag guide** shows the native arguments, effects and source for that CLI. If your version rejects an option, check its `--help`. Choose **Done** to return to the command preview.
4. **Enter** in search starts a fresh terminal. You can also use **Launch** or **Ctrl+Enter**. Risky flags always need **Launch once**, including flags recalled from a pin or defaults. On macOS use **Command** for **Ctrl** and **Option** for **Alt**.

Hold **Alt** in search for a moment to inspect **Matrix**. A time marks a recent readable session in the folder and harness. **+** starts from a blank selection and **–** marks an unavailable CLI. Use the arrows or click a cell. Releasing Alt returns to **Focus** with the selection intact. Nothing launches on release. Use **Ctrl+M** or the visible layout buttons to keep the matrix open.

### Continue a conversation

In Focus, select a project and inspect the latest readable session. **Sessions** lets you choose another store or an earlier conversation in the same folder. **Peek** reads a short excerpt from the last two turns on request. Only user and assistant messages are shown.

- **Shift+Enter** in search resumes the selected conversation when the installation matches its store.
- Switch to another harness with **Alt** and its number to keep the source conversation. **Shift+Enter** now opens the **Hop** plan for the selected destination. Review the plan before writing. A missing or incompatible destination cannot be substituted automatically.
- A project can be available even when a conversation is hosted elsewhere. To start fresh use **Enter**. Launch flags apply to that new terminal only.

### Quick access

**F1** inside Quick launch lists its shortcuts. **Ctrl+F** returns to the folder search. **Esc** clears a search filter. **Ctrl+K** opens project actions, including a harness picker. Read the preview as you move through the commands. Tab to a secondary action to copy the path or adjust the launch options.

**Pin setup** or **Ctrl+P** saves the exact folder, installation and options in **F2**, **F3** or **F4**. Name the setup, choose a slot and confirm. Inside Quick launch, press the function key or choose the pin to recall it. Check the command before pressing **Enter**. Open **Pin setup** again to replace or unpin a saved entry. A missing portable copy must be replaced explicitly.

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
