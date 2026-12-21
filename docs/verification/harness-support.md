# Harness compatibility

Live tests of Vago and Mukade discovery, Sigrid plugin installation and removal, Mukade Sync, and host startup and shutdown, on Linux and on Windows. A passing run includes every lifecycle stage. The last successful version is retained when a newer run fails.

| Harness | Platform | Highest verified version | Verified on | Last attempt | Result |
|---|---|---|---|---|---|
| Claude Code | Linux | 2.1.337 | 2026-12-10 | 2026-12-10 2.1.337 | passed |
| Claude Code | Windows | 2.1.337 | 2026-12-10 | 2026-12-10 2.1.337 | passed |
| Codex CLI | Linux | 0.175.0 | 2026-12-10 | 2026-12-10 0.175.0 | passed |
| Codex CLI | Windows | 0.175.0 | 2026-12-10 | 2026-12-10 0.175.0 | passed |
| OpenCode | Linux | 2.5.1 | 2026-12-10 | 2026-12-10 2.5.1 | passed |
| OpenCode | Windows | 2.5.1 | 2026-12-10 | 2026-12-10 2.5.1 | passed |
| Pi | Linux | 1.9.0 | 2026-12-10 | 2026-12-10 1.9.0 | passed |
| Pi | Windows | 1.9.0 | 2026-12-10 | 2026-12-10 1.9.0 | passed |
| Hermes Agent | Linux | 1.0.0 | 2026-12-10 | 2026-12-10 1.0.0 | passed |
| Hermes Agent | Windows | 1.0.0 | 2026-12-10 | 2026-12-10 1.0.0 | passed |
| DeepSeek Harness | Linux | 0.2.2-rc.5 | 2026-12-10 | 2026-12-10 0.2.2-rc.5 | passed |
| DeepSeek Harness | Windows | 0.2.2-rc.5 | 2026-12-10 | 2026-12-10 0.2.2-rc.5 | passed |
| Antigravity CLI | Linux | 1.5.27 | 2026-12-10 | 2026-12-10 1.5.27 | passed |
| Antigravity CLI | Windows | 1.5.28 | 2026-12-10 | 2026-12-10 1.5.28 | passed |

The terminal or protocol test starts each host in an isolated home. Claude Code uses MCP and DeepSeek uses ACP. The other hosts run in a pseudoterminal (a ConPTY on Windows, closed as a person closes the terminal). The suite checks for surviving processes after shutdown: on Windows every command runs in a Job Object of its own.

See the [runner and checkout requirements](../live-tests.md#cross-application-lifecycle) and the [completed stages per version](harness-support.json). The packaged Windows applications and credentialed model use have separate verification records.
