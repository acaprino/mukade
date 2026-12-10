# Cross-application review, 10 December 2026

The [compatibility record](harness-support.md) gives the tested CLI versions. The Linux suite installed each available host in a temporary home and exercised its native configuration, Sigrid 0.0.31, Muro Sync, and startup and shutdown. Muro installed, updated and removed the plugin. After each change, a second plan had no work left. Antigravity CLI 1.5.27 (Linux x86_64, build 6126849739325440) passed every lifecycle stage. After Google returned HTTP 403, the runner fetched the matching GitHub release archive and verified its SHA-256 against Homebrew’s Linux cask before extracting it. The CLI reported Sigrid enabled with its native skills.

| Regression | Check |
| --- | --- |
| A launcher exits while its helper keeps running | A local launcher reports its version and starts a delayed file write. Both Mukade and Vago return the version and the write never occurs. The Muro runtime also exercises failure, timeout and cancellation. |
| A child detaches and clears its environment | The Linux runner adopts it, reports the leak, terminates it and waits for it. The regression checks that its PID has disappeared from `/proc`. |
| A disabled DeepSeek bundle disappears from inventory | With a real dsh profile, Sync updates the bundle while preserving both its disabled state and an unrelated user setting. A malformed bundle list reports an inventory error. |
| The UI accepts input while a refresh never completes | In all three Chromium frontends, the test opens the command palette and types with a request held open. In Muro it then releases the request with an error and retries against the real registry. In Vago and Mukade it confirms a second read completes through their browser development transports. |
| Independent runs overwrite the recorded versions | Eight concurrent updates retain all eight records. A failed upgrade or a run using an existing binary preserves the highest version tested with a fresh installation. |

All 36 source–destination pairs in Mukade's separate pinned session suite passed. Automatic chat with a local model fixture passed in Claude Code, Codex, OpenCode, Pi and DeepSeek Harness 0.2.2-rc.5. The DeepSeek request included the host’s room message, the user prompt and 21 Mukade MCP tools. Hermes still uses manual participation in a Mukade room. Muro's AI authoring commands still select Claude Code or Codex. The factory's Hermes installer respects the host's scanner, which refused the test package embedding the entire factory runtime. A small generated native Hermes adapter passed installation and repeat installation.

The Linux GUI run exercised Imago and Sigrid in Chromium. The Vago CLI and core, its desktop command bridge, and the Muro registry and runtime passed Rust type checking for Windows. Running the packaged Windows applications under WebView2 remains pending.

[Reproduce the lifecycle and GUI checks](../live-tests.md#cross-application-lifecycle)
