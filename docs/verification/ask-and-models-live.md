# Live check: `mukade ask` and `mukade models` against the real harnesses

| | |
|---|---|
| **Date** | 2026-12-08 |
| **Machine** | Linux (a cloud container), the harnesses the live runner pins, installed in `.live/harnesses` |
| **Harnesses** | Claude Code 2.1.332, Codex CLI 0.172.0, OpenCode 2.4.2, Pi 1.7.0, Hermes Agent 0.23.5, DeepSeek Harness 0.2.2-rc.5 |
| **Not run** | Antigravity CLI (not installed by the live runner), Antigravity IDE and VS Code Copilot (no headless run); Windows **[U]** |
| **Design** | [`docs/superpowers/specs/2026-12-08-ask-and-models-design.md`](https://github.com/acaprino/mukade/blob/70f1e2617dc1558499f4af7f5f326f82e3c06ee6/docs/superpowers/specs/2026-12-08-ask-and-models-design.md) |
| **Result** | First round: 75 of 75 checks pass: every option on every harness that takes it, every refusal, and the model listings; three readers fixed on the way. Second round, after the code review and its fixes: the 72 checks of the matrix again, a session continued from another folder, `--no-tools` with an MCP server configured, and what a continued run counts ([below](#second-round-after-the-review)) |

## Method

- **No real model.** Every harness talks to the live runner's mock provider (`tests/live/mock-model.mjs` on
  `127.0.0.1`), configured in a home of its own as `node tests/live/run.mjs` does it. The mock answers
  `MOCK-REPLY <n> messages`, where `n` is the number of messages it was sent, and logs every request: what reached
  the provider (the prompt, the model, the tools, the reasoning settings) is read from that log.
- **A scrubbed environment**: `HOME`, the `XDG_*` folders and every harness's store variable point into the lab;
  no provider key or base URL of the container's own reaches a harness.
- **The prompt** of the first check is `Line one\n- Say "hi" & done $HOME \`x\``: two lines, a leading dash on the
  second, quotes, `&`, a variable and backticks. It must reach the provider byte for byte.
- **Ephemeral runs** are judged on the store: the list of files under it before and after (Claude Code's
  `projects/`, Codex's `sessions/`, Pi's `sessions/`), the SHA-256 of every file for a continued session, and
  OpenCode's `session_v2` rows.

## Checks

Each harness ran, through `mukade ask <harness> --json` with its `--<harness>-exe`:

| check | Claude Code | Codex | OpenCode | Pi | Hermes | DeepSeek |
|---|---|---|---|---|---|---|
| answers, and names its session | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| the prompt reaches the provider intact | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ (in its main request; its title request quotes it again) |
| `--session` continues it (the mock sees more messages, the new prompt among them), same id | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| `--model` reaches the provider (`mock-two`) | ✅ | ✅ | ✅ `mock/mock-two` | ✅ with `--provider mock` | ✅ | ✅ with `--provider mock` |
| `--ephemeral`: an answer, no session id, the store as it was | ✅ | ✅ | ✅ the session deleted | ✅ | refused, exit 2 | not run |
| `--session --ephemeral`: the history seen, every file as it was | ✅ | ✅ (`exec fork --ephemeral`) | ✅ the fork deleted | ✅ (`--fork <file>`) | | |
| `--no-tools`: the request offers no tool | ✅ | refused, exit 2 | ✅ (`tools: []`) | ✅ | | |
| `--effort high` reaches the provider | ✅ `output_config.effort: high` | ✅ `reasoning.effort: high` | | ✅ `thinking.budget_tokens` | ✅ `reasoning_effort: high` | refused, exit 2 |
| an option it cannot honour is refused, exit 2, no request | ✅ `--provider` | ✅ `--no-tools` | ✅ `--provider` without `--model` | ✅ `--provider` without `--model` | ✅ `--ephemeral` | ✅ `--effort` |
| `mukade models` | ✅ the aliases, `source: catalog` | ✅ 14 models, `--offline` too | ✅ the mock's two and OpenCode's own | ✅ the mock's two | refused, exit 2 | refused, exit 2 |

Also checked: `mukade models` with no harness lists the four that have a listing side by side in 1.6 s and says
why the other two have none; `harnesses --json` carries `ask` and `models`; a missing executable is `kind: spawn`,
exit 4; `vscode_copilot` and an empty prompt are refused with exit 2.

## Failures, as each harness reports them

With the mock stopped, each harness was asked again (`--timeout 100`); its output is kept in
`fixtures/<harness>/ask/error.*`:

| harness | what it does when the provider cannot be reached | what `ask` reports |
|---|---|---|
| Claude Code | retries for about three minutes, then a result with `is_error: true` and `subtype: success` | `kind: failed` (it exits 1), the API error |
| Codex | prints `{"type":"error","message":"Reconnecting..."}` and keeps retrying | `kind: timeout` at the deadline; the process tree is stopped |
| OpenCode | `retry` events, then an `error` event, exit 1 | `kind: failed`, `OpenCode reported an error: ECONNREFUSED…` |
| Pi | three retries, then a message with `stopReason: error`, exit 0 | `kind: answer`, `Pi reported an error: Connection error.…` |
| Hermes | keeps retrying past 100 s, nothing but its `system` event printed | `kind: timeout` |
| DeepSeek Harness | `final` with `reason: {kind: error, error: {message, code}}`, exit 1 | `kind: failed`, `ended the run as error: Connection error.…` |

## Fixed on the way

- **DeepSeek Harness** reads its launcher's options only before the app's first one: `--patch` after `--json` was
  refused (`unknown option '--patch'`), so a caller's patch after `--` failed. The caller's patches now go first.
  Its `{"type":"error"}` event is read as the failure, and its nested `reason.error.message` too.
- **Pi** finds a session by id only in the session folder it is given: `--fork <id> --session-dir <dir>` failed
  ("No session found matching"). The id is now resolved to its file first.
- **An error message** named a prompt given as an argument (Antigravity CLI): it is now shown as `<prompt>`.

## Second round, after the review

The same lab, the same pinned harnesses, with the build that holds the review's fixes. Four scripts:

| run | what it checks | result |
|---|---|---|
| the matrix | the 72 checks of the first round's table (each option, refusal and listing), again | 72 of 72 |
| another folder | a session made in `work/`, continued with `--session` and `--cwd other/`: the mock sees the first prompt's word in the second request, and the same id comes back | 16 of 18: Claude Code, Codex, OpenCode, Pi and Hermes pass; DeepSeek Harness refuses (below) |
| `--no-tools` with an MCP server | a home whose configuration adds a local MCP server (`mcp-probe.mjs`, one tool): offered without `--no-tools`, nothing offered with it | Claude Code and Pi pass; OpenCode offers nothing with `--no-tools`, also with a `build` agent that allows every tool, but its control run never connected the probe **[U]** |
| what a continued run counts | a first run, then `--session` (and `--session --ephemeral`) of one model call each: `usage` must be one call's (10 in, 5 out from the mock), not the session's | 12 of 12, after the fix below; and OpenCode's `--session --ephemeral --no-tools` (the summary's command: `--fork --agent mukade-no-tools`) sees the history, offers no tool and leaves the store as it was |

What the second round found or settled:

- **Pi from another folder** asked on stdin whether to fork the session, read the prompt as the answer and gave
  none: `--session` now gives Pi the session's absolute file. Passes.
- **DeepSeek Harness** refuses a session recorded in another folder (`session "…" was recorded in "…/work", not
  "…/other"`, exit 1): its own rule; mukade reports it as `kind: failed`. Run it with the session's `--cwd`.
- **Claude Code** counts the run in `usage`, but restores a resumed session's `total_cost_usd` and `modelUsage`:
  three runs of one call each reported a cost of 0.00014, 0.00028 and 0.00042, and `modelUsage` 10, 20 and 30
  input tokens. A continued session now reports no `cost_usd`, and its model only when the session used one.
- **Codex and Hermes** report a continued session's total; with the baseline taken from their stores, a continued
  run reports one call (10 in, 5 out), an ephemeral Codex continuation (`exec fork`) too.
- **Claude Code kept the MCP server's tools** with `--tools ""` alone: the request offered
  `mcp__probe__post_comment` (and `DeferredToolPlaceholder`). `--strict-mcp-config` loads no MCP server: nothing is
  offered.
- During the review, two reviewing agents pointed the lab's configurations at another port, so Codex retried
  without end ("Reconnecting…"); the configurations were set back before this round. The first round ran before
  that change.

## Not verified

- Antigravity CLI: not installed in the lab; the command is the resume command of the receipt with a prompt, and
  the form that starts a new conversation is not seen live **[U]**.
- Windows: `.cmd` launchers of Pi and OpenCode take the prompt on stdin (no quoting); not run there **[U]**.
- Real providers: every answer came from the mock.
- OpenCode's `--no-tools` against a connected MCP server: the deny held, but the probe never connected in the
  control run, so an MCP tool offered and then withheld was not seen **[U]**.
- Stopping mukade by a signal: checked against fake launchers (`tests/ask_cli.rs`), not against a real harness
  mid-answer; on Windows, not at all **[U]**.
