# Cross-application review, 10 December 2026

The [compatibility record](harness-support.md) gives the tested CLI versions. The Linux suite installed each available host in a temporary home and exercised its native configuration, Sigrid 0.0.31, Muro Sync, and startup and shutdown. Muro installed, updated and removed the plugin. After each change, a second plan had no work left. Antigravity CLI 1.5.27 (Linux x86_64, build 6126849739325440) passed every lifecycle stage. After Google returned HTTP 403, the runner fetched the matching GitHub release archive and verified its SHA-256 against Homebrew’s Linux cask before extracting it. The CLI reported Sigrid enabled with its native skills.

| Regression | Check |
| --- | --- |
| A launcher exits while its helper keeps running | A local launcher reports its version and starts a delayed file write. Both Mukade and Vago return the version and the write never occurs. The Muro runtime also exercises failure, timeout and cancellation. |
| A child detaches and clears its environment | The Linux runner adopts it, reports the leak, terminates it and waits for it. The regression checks that its PID has disappeared from `/proc`. |
| A disabled DeepSeek bundle disappears from inventory | With a real dsh profile, Sync updates the bundle while preserving both its disabled state and an unrelated user setting. A malformed bundle list reports an inventory error. |
| The UI accepts input while a refresh never completes | In all three Chromium frontends, the test opens the command palette and types with a request held open. In Muro it then releases the request with an error and retries against the real registry. In Vago and Mukade it confirms a second read completes through their browser development transports. |
| Independent runs overwrite the recorded versions | Eight concurrent updates retain all eight records. A failed upgrade or a run using an existing binary preserves the highest version tested with a fresh installation. |

All 36 source–destination pairs in Mukade's separate pinned session suite passed. Automatic chat with a local model fixture passed in Claude Code, Codex, OpenCode, Pi and DeepSeek Harness 0.2.2-rc.5. The DeepSeek request included the host’s room message, the user prompt and 21 Mukade MCP tools. Hermes Agent was then given a chat adapter, and Muro's project runs Hermes Agent and OpenCode (the Windows section below). The factory's Hermes installer respects the host's scanner, which refused the test package embedding the entire factory runtime. A small generated native Hermes adapter passed installation and repeat installation.

The Linux GUI run exercised Imago and Sigrid in Chromium. The Vago CLI and core, its desktop command bridge, and the Muro registry and runtime passed Rust type checking for Windows. The packaged Windows applications were then run under WebView2 (below).

## Windows, same day

Windows 11 Home 26H2, build 26300.9974, AMD64; WebView2 158.0.4370.61; Node 24.14.1. Every program came from a
pre-release that GitHub Actions built on `develop` (`release.yml`), its SHA-256 checked against the release asset's
digest; nothing was compiled on the machine. Each run had a temporary profile; the person's own Muro, Codex,
Antigravity and Claude processes were left running and untouched, and only the test's own processes were counted.

| Check | Build | Result |
|---|---|---|
| Muro's native smoke (`.github/scripts/desktop-smoke.ps1`), portable zip and installer; the three installers (Vago 0.1.4, Mukade 0.1.4, Muro 0.0.9) installed, started and removed | Muro 0.0.9 `dev-3277d7f` | pass |
| Vago in its window: palette, typing and another view while a scan is held open; a broken command line said and Retry recovering; an update check held open, timing out after 13 s with its processes ended; closing during a held check; nothing left | Vago 0.1.4 `dev-9f6f08f` | 11 of 11; palette 65 ms, typing 392 ms, view 59 ms, key to frame 14 ms median |
| Mukade in its window, the same kinds of step | Mukade 0.1.4 `dev-63864e1`, again on `dev-192a755` | 9 of 9 both times; on `dev-192a755` palette 74 ms, typing 383 ms, view 46 ms, key to frame 10 ms median while a check is held |
| Muro in its window: an unreadable registry said; the assisted creation with OpenCode said before the run to have no dollar limit, held open, cancelled (297 ms, OpenCode ended), and a failing run said why | Muro 0.0.9 `dev-240e453` (`4920757` after it changed only a sentence of Settings) | pass ([record](https://github.com/acaprino/muro/blob/develop/docs/verification/2026-12-10-project-agents.md)) |
| Lifecycle of Claude Code, Codex, OpenCode, Pi, Hermes Agent, DeepSeek Harness and Antigravity CLI: detect, configure, start, command, install Sigrid, reopen, Muro Sync update, remove, final check | the versions in the [compatibility record](harness-support.md); Mukade `dev-63864e1`, Vago `dev-51ca7b4`, Muro `dev-3277d7f` (OpenCode again with Muro `dev-240e453`) | 7 of 7 |
| Antigravity CLI for Windows x64, the artifact of the machine's architecture: 1.5.28 in the lifecycle; 1.5.27 in Mukade's session suite | Mukade `dev-63864e1` | pass; 13 new pairs passed, each read back and named by `agy conversations list` (table below) |
| DeepSeek Harness 0.2.2-rc.5 launched into a room, folders with spaces: receive, send, listen, wake, Ctrl+C | Mukade 0.1.4 `dev-63864e1` | pass; woken in 1.1 s, Ctrl+C in 0.05 s |
| Hermes Agent 1.0.0 launched into a room, folders with spaces: `chat trust hermes` (a second trust changes nothing), receive, send, listen, wake, Ctrl+C | Mukade 0.1.4 `dev-192a755` | pass in two runs; the five room tools offered, woken in 1.1–1.2 s, Ctrl+C in 1.4–2.2 s, nothing left |

New session pairs with Antigravity CLI 1.5.27 on Windows, against the local mock (every one passed the hop, the
read-back and Antigravity's or the destination's own listing):

| Source | → Antigravity | Antigravity → |
|---|---|---|
| Antigravity | pass | (the same pair) |
| Claude Code | pass | pass |
| Codex | pass | pass |
| OpenCode | pass | pass |
| Pi | pass | pass |
| Hermes Agent | pass | pass |
| DeepSeek Harness | pass | pass |

Not run: a project generated, validated, saved and reopened by Muro's assisted creation, which needs a model that can
do the factory's intake (a paid run; no spending cap was given, so none was made); Muro project runs with Codex
(its untrusted-folder sandbox blocks the write), Pi, DeepSeek Harness and Antigravity CLI (no Google sign-in was
made).

[Reproduce the lifecycle and GUI checks](../live-tests.md#cross-application-lifecycle)
