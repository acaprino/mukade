# Live check: `mukade ask --system` on every harness

| | |
|---|---|
| **Date** | 2026-12-18 |
| **Machine** | Linux (a cloud container), the harnesses the live runner pins, installed in `.live/harnesses` |
| **Harnesses** | Claude Code 2.1.332, Codex CLI 0.172.0, OpenCode 2.4.2, Pi 1.7.0, Hermes Agent 0.23.5, DeepSeek Harness 0.2.2-rc.5 |
| **Not run** | Antigravity CLI (not installed by the live runner; refused by mukade before it starts, so no run is needed), Windows **[U]**, a `.cmd` launcher **[U]**, real models: whether a model follows the text is not measured, only where the request carries it |
| **Test** | [`tests/live/system_prompt.mjs`](../../tests/live/system_prompt.mjs) |
| **Result** | 19 of 19 checks pass in one run: three for each of the six harnesses, and the refusal of Antigravity CLI |

## Method

- **No real model.** Every harness talks to the live runner's mock provider (`tests/live/mock-model.mjs`), which
  logs every request.
- **Where the system's instructions go** is read by API: `system` of Anthropic Messages; `instructions`, or an
  `input` item whose role is `developer` or `system`, of OpenAI Responses; a message whose role is `system` or
  `developer` of Chat Completions. A text in a message whose role is `user` counts as the user's.
- **What `mukade harnesses --json` says** decides each harness's checks: `system.supported`.

```bash
node tests/live/run.mjs --install-only --mukade target/debug/mukade
node tests/live/system_prompt.mjs --mukade target/debug/mukade
```

## Checks

| check | what passes |
|---|---|
| system | `--system` with one line: exit 0, the mock's answer printed, a model request carries the line among the system's instructions, and none carries it as a user's message |
| file | `--system-file` with a text of two lines that holds double quotes, a percent sign, an ampersand and angle brackets: the same, and the text is in the request whole, character for character |
| no-tools | the same file with `--no-tools`: the same |
| refused | a harness `harnesses --json` says takes no system prompt: exit 2, `kind: unsupported`, no request, the harness named |

| harness | how mukade gives it the text | where the request carried it | system | file | no-tools |
|---|---|---|---|---|---|
| Claude Code | `--append-system-prompt-file`, a file of the run | Messages `system`, its third text block | pass | pass | pass |
| Codex CLI | `-c developer_instructions=…`, one TOML line | Responses `input`, an item of role `developer` | pass | pass | pass |
| OpenCode | `OPENCODE_CONFIG_CONTENT`, the run's file added to `instructions` | Chat Completions, the message of role `system` | pass | pass | pass |
| Pi | `--append-system-prompt`, a file of the run | Messages `system` | pass | pass | pass |
| Hermes Agent | `HERMES_EPHEMERAL_SYSTEM_PROMPT` | Chat Completions, the message of role `system` | pass | pass | pass |
| DeepSeek Harness | a patch setting `personaSuffix` of the `system-prompt` plugin | Messages `system` | pass | pass | pass |
| Antigravity CLI | | | refused, exit 2 | | |

## What was seen

- **A second request without the text.** OpenCode and DeepSeek Harness each make a request of their own for the
  session's title, with another system prompt: the text is not in it, and is in the request that answers.
- **Pi reads a file's name as the file.** `--append-system-prompt` given the path of a file adds the file's
  content, not the path.
- **Codex keeps its base instructions.** `developer_instructions` does not reach `instructions`: Codex sends it as
  a developer message in `input`, which is where it puts instructions that are not its own.
- **With `--no-tools` nothing changes.** The switches that take the tools away leave the text where it was, on
  every harness.
