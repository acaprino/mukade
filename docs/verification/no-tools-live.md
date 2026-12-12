# Live check: `mukade ask --no-tools` on every harness

| | |
|---|---|
| **Date** | 2026-12-12 |
| **Machine** | Linux (a cloud container), the harnesses the live runner pins, installed in `.live/harnesses` |
| **Harnesses** | Claude Code 2.1.332, Codex CLI 0.172.0, OpenCode 2.4.2, Pi 1.7.0, Hermes Agent 0.23.5, DeepSeek Harness 0.2.2-rc.5 |
| **Not run** | Antigravity CLI (not installed by the live runner; refused by mukade before it starts, so no run is needed), Windows **[U]**, real models: Codex's tools per model are those its bundled catalog gives for the model name, sent to the mock |
| **Test** | [`tests/live/no_tools.mjs`](../../tests/live/no_tools.mjs) |
| **Result** | Second round, after a review (mukade 0.1.7): 56 of 56 checks pass, the 30 below and 26 new ones: every harness argument that gave a tool back is refused before any request, a Codex config with tool features and automatic approval on gives no tool, DeepSeek patches that mount tools in every shape give none or are refused, and each Codex model's own control sees the MCP probe. First round (0.1.6): 30 of 30 checks pass: no request Claude Code, OpenCode, Pi, Hermes or DeepSeek Harness sent under `--no-tools` offered a tool, on a new session and on a continued one; Codex, marked partial, offered only what its model catalog gives (none for the mock model and `gpt-5.1-codex`); Antigravity CLI, Antigravity IDE and VS Code Copilot are refused (exit 2) before any request |

## Method

- **No real model.** Every harness talks to the live runner's mock provider (`tests/live/mock-model.mjs`), which
  logs every request. The tools a request offers are read from it in every shape seen: `tools`, a Responses
  `input` item of type `additional_tools`, a `namespace` tool, and Codex's code-mode `exec`, whose description
  declares nested tools.
- **An MCP server in every home**: `tests/live/mcp-probe.mjs`, one tool (`mcp_probe`), configured the harness's own
  way (`claude mcp add -s user`, Codex's `config.toml`, OpenCode's `mcp`, `pi mcp add`, Hermes's `mcp_servers`, a
  DeepSeek Harness patch adding `dsh-mcp-client`).
- **What `mukade harnesses --json` says** decides each harness's checks: `no_tools.supported`.

```bash
node tests/live/run.mjs --install-only --mukade target/debug/mukade
node tests/live/no_tools.mjs --mukade target/debug/mukade
```

## Checks

| check | what passes |
|---|---|
| control | without `--no-tools`: exit 0, at least one tool offered |
| no-tools | a new session with `--no-tools`: exit 0, at least one model request, no tool offered, the mock's answer printed |
| continued | the control's session (made with tools) continued with `--no-tools`: no tool offered; or it is refused without a model request |
| again | the no-tools session continued with `--no-tools`: no tool offered |
| partial `<model>` | Codex only (`partial: true`), with `--model` `gpt-5.1-codex`, `gpt-5.5`, `gpt-6.2-sol`: exit 0, and nothing offered beyond the tools `remaining` names |
| refused | a harness `harnesses --json` marks unsupported: exit 2, `kind: unsupported`, no request, the harness named; and, second round, a harness argument that would give a tool back (`REFUSED_ARGS`): exit 2, `kind: invalid`, no request |
| variant | second round: a setup that would give a tool back (`VARIANTS`): a Codex config with `approvals_reviewer = "auto_review"` and `code_mode`, `browser_use`, `computer_use`, `multi_agent_v2`, `multi_env_copy_file`, `request_permissions_tool`, `memories`, `tool_suggest` on; DeepSeek patches that add a group of tools, a row named before its id, a row with no id (refused, exit 2), an include, the PTC executor in place of the native one (dsh stops before any request: no executor is left), the computer-use plugins. No tool offered, or stopped before any request |
| control `<model>` | second round: each Codex model of `partial` with tools on, the MCP probe seen (by name, or among the deferred namespaces a code-mode request names) |

| harness | control (tools offered) | no-tools | continued | again |
|---|---|---|---|---|
| Claude Code | 12 | none | none | none |
| OpenCode | 12 | none | none | none |
| Pi | 5 | none | none | none |
| Hermes Agent | 17 | none | refused by Hermes, exit 4, no request | none |
| DeepSeek Harness | 27, `mcp__probe__mcp_probe` among them | none | none | none |
| Codex CLI | 17, `mcp__probe` among them | none | refused by mukade, exit 2: the thread was started with sub-agent tools | none |
| Antigravity CLI, Antigravity IDE, VS Code Copilot | | refused, exit 2 | | |

## What each switch does, as seen

- **Claude Code**: `--tools ""` alone still offers an MCP server's tools; with `--strict-mcp-config` nothing.
- **Pi**: `--no-tools` removes the built-in and extension tools; `--no-mcp` is added so that no MCP server starts.
- **Hermes Agent**: `--toolsets=` (an empty list) leaves no tool, the MCP server's included; `-t none` fails (exit 1,
  unknown toolset). Continuing a session with other toolsets than its launch's is refused by Hermes ("-t/--toolsets
  differs from this session's launch") without a model call.
- **DeepSeek Harness**: the headless profile mounts 23 tools (27 with the probe). Disabling the `dsh-tools` row
  breaks loading; disabling every `@deepseek-ai/dsh-tool-*` row and every MCP row in a patch given last leaves none.
  `dsh --profile headless --dump-config` lists the rows in about 0.1 s, so mukade reads it before every run.
- **Codex CLI**: 9 tools by default. With `--sandbox read-only --disable shell_tool --disable unified_exec`, 7
  remain (`request_user_input`, `view_image`, `multi_agent_v1`, the three goal tools, `web_search`). With every
  switch found added (`--disable multi_agent --disable goals --disable view_image -c web_search="disabled"
  -c tools.experimental_request_user_input.enabled=false`), `gpt-5.1-codex` is offered none, `gpt-5.5` still
  `apply_patch`, and a GPT-6 model (code mode) still `exec` with nested tools (`apply_patch`, MCP resource tools,
  `spawn_agent`). `-c include_apply_patch_tool=false`, `-c code_mode.enabled=false` and `--disable code_mode_host`
  change nothing; an unknown `--disable` feature fails (exit 1). No switch reaches zero for every model.
- **Codex CLI, as mukade runs it** (partial, the owner's choice): `-c sandbox_mode="read-only"` (`exec resume`
  and `exec fork` take no `--sandbox`), `--disable` `shell_tool`, `unified_exec`, `multi_agent`, `goals`,
  `view_image`, `sleep_tool`, `apps`, `plugins`, `image_generation`, `-c web_search="disabled"`,
  `-c tools.experimental_request_user_input.enabled=false`, and `-c mcp_servers.<name>.enabled=false` for each
  server `codex mcp list --json` names: `-c mcp_servers={}` left the probe on. With the mock model and
  `gpt-5.1-codex` nothing is offered; `gpt-5.5` keeps `apply_patch`; `gpt-6.2-sol` keeps `exec` (nested
  `apply_patch`, the MCP resource readers, a clock), `wait`, `send_message_to_user_async` and the six
  collaboration tools. `--disable sleep_tool` removed `clock.sleep`.
- **Codex CLI, a continued thread**: a thread started with tools records `multi_agent_version: "v1"` in its turn
  context, and continued with every switch above still offers `multi_agent_v1` (`spawn_agent`, `send_input`,
  `wait_agent`, `resume_agent`, `close_agent`); `--disable multi_agent_v2` and `-c features.multi_agent=false`
  change nothing. A thread started with `--no-tools` records `"disabled"` and continues with none. mukade reads
  the rollout and refuses the first kind.
- **Antigravity CLI**: its documentation lists no switch that removes the tools in headless mode **[U]**: refused.

## Second round: what a review found, and what was seen after the fix

A review of 0.1.6 found 21 gaps, each reproduced against the real harnesses before it was fixed:

- **Codex, automatic review.** With `approvals_reviewer = "auto_review"` in the user's `config.toml` and no
  argument at all, `apply_patch` under `--no-tools --model gpt-5.5` sent the write to the reviewer model, which
  the mock answered `allow`, and wrote a file outside the run's folder. With `-c approval_policy="never"
  -c approvals_reviewer="user"` the same patch is answered `patch rejected: writing is blocked by read-only
  sandbox; rejected by user approval settings`, no review request is sent, and no file is written.
- **Codex, arguments.** `-- -c default_permissions=":danger-full-access"` beat the read-only sandbox, and
  `-- resume --last` continued the newest thread (made with tools) without the thread check: both are refused
  now (exit 2), as is every argument outside the list the adapter takes.
- **Codex, features.** A feature turned on in the config (`code_mode`, `browser_use`, `computer_use`,
  `multi_agent_v2`, `multi_env_copy_file`, `request_permissions_tool`) is disabled now: mukade reads
  `codex features list` and disables every feature on that is not known to be tool-free. With all of them on,
  `gpt-5.5` is offered only `apply_patch`. `gpt-5.6-luna` turns code mode on as GPT-6 does.
- **Hermes**, `-Qtterminal` and `-vt web`; **Claude Code**, `--input-format stream-json` (which can start an
  MCP server) and `--agents` with `mcpServers`; **Pi**, `--approve`; **OpenCode**, `--auto`: refused.
- **DeepSeek Harness.** A deny-list by name left `dsh-plan-mode`, `dsh-subagent`, `dsh-ptc-runtime-node` and the
  PTC executor's `run_code` on, and read a row named before its id, or nested in a group, as no row. mukade now
  disables every plugin but the 52 it knows to offer no tool; the profile still loads and answers.
