# Harness compatibility

Linux live tests of Vago and Mukade discovery, Sigrid plugin installation and removal, Muro Sync, and host startup and shutdown. A passing run includes every lifecycle stage. The last successful version is retained when a newer run fails.

| Harness | Highest verified version | Verified on | Last attempt | Result |
|---|---|---|---|---|
| Claude Code | 2.1.337 | 2026-12-10 | 2026-12-10 2.1.337 | passed |
| Codex CLI | 0.175.0 | 2026-12-10 | 2026-12-10 0.175.0 | passed |
| OpenCode | 2.5.1 | 2026-12-10 | 2026-12-10 2.5.1 | passed |
| Pi | 1.9.0 | 2026-12-10 | 2026-12-10 1.9.0 | passed |
| Hermes Agent | 1.0.0 | 2026-12-10 | 2026-12-10 1.0.0 | passed |
| DeepSeek Harness | 0.2.2-rc.5 | 2026-12-10 | 2026-12-10 0.2.2-rc.5 | passed |
| Antigravity CLI | — | — | 2026-12-10 | failed — <urlopen error Tunnel connection failed: 403 Forbidden> |

The terminal or protocol test starts each host in an isolated home. Claude Code uses MCP and DeepSeek uses ACP. The other hosts run in a pseudoterminal. The suite checks for surviving processes after shutdown.

See the [runner and checkout requirements](../live-tests.md#cross-application-lifecycle) and the [completed stages per version](harness-support.json). Windows desktop and credentialed model use have separate verification records.
