<h1 align="center">
  <img src="docs/assets/branding/mukade-logo-oni.png" alt="Mukade" width="420">
</h1>

<p align="center"><strong>Switch coding agents and pick up where you left off.</strong></p>

<p align="center">
  <a href="https://github.com/acaprino/mukade/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/acaprino/mukade?sort=date&amp;style=flat-square"></a>
  <a href="https://github.com/acaprino/mukade/actions/workflows/verify.yml"><img alt="Verify on develop" src="https://img.shields.io/github/actions/workflow/status/acaprino/mukade/verify.yml?branch=develop&amp;label=verify&amp;style=flat-square"></a>
  <a href="https://github.com/acaprino/mukade/actions/workflows/release.yml"><img alt="Release on main" src="https://img.shields.io/github/actions/workflow/status/acaprino/mukade/release.yml?branch=main&amp;label=release%20build&amp;style=flat-square"></a>
  <a href="LICENSE"><img alt="Apache-2.0 license" src="https://img.shields.io/github/license/acaprino/mukade?style=flat-square"></a>
</p>

<p align="center">
  <a href="https://github.com/acaprino/mukade/releases/latest"><strong>Download for Windows x64</strong></a> ·
  <a href="#quickstart">Quickstart</a> ·
  <a href="#supported-harnesses">Harnesses</a> ·
  <a href="docs/README.md">Documentation</a> ·
  <a href="https://github.com/acaprino/mukade/issues/new">Report a bug</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshots/session-handoff-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/screenshots/session-handoff-light.png">
  <img src="docs/assets/screenshots/session-handoff-light.png" alt="Mukade showing a Claude Code conversation, the input to an Agent call and the Hop action.">
</picture>

<sub>Desktop preview using the repository’s <a href="fixtures/claude_code/subagents/">sample Claude Code session</a>.</sub>

Start an investigation in Claude Code and finish it in Pi. Mukade reads the saved conversation and creates a **new native session** in Pi. This is a *hop*. The original remains available, and a receipt shows you what changed.

In the sample above, Claude Code asked two subagents to inspect modules. When you [try this hop](docs/usage/getting-started.md#try-the-same-conversion-from-a-checkout), all eight messages reach Pi. The receipt flags both `Agent` calls because Pi receives them as text.

## Quickstart

Install [Mukade for Windows x64](https://github.com/acaprino/mukade/releases/latest) or extract the entire portable ZIP. Keep the four programs and `resources` together. The desktop app uses WebView2.

1. Open **mukade-ui.exe → Sessions**. Choose an installation and open a conversation.
2. Select **Hop**. Check the destination, project folder and plan. Leave the prompt blank to inspect the result before starting the agent.
3. Confirm once. Review the receipt and choose **Show in sessions** or **Resume in terminal** where available.

> [!IMPORTANT]
> A hop copies conversation history. Bring your checkout, dependencies and credentials to the destination separately. If only a local project remains, [continue from its Git state](docs/usage/work-and-handoff.md).

### From PowerShell

From the release folder, list Claude Code sessions, then paste a full ID to copy one into your standard Pi profile.

```powershell
.\mukade.exe list claude_code --root "$HOME\.claude"
$session = Read-Host 'Session ID'
.\mukade.exe hop claude_code $session pi --root "$HOME\.claude" --dest-root "$HOME\.pi\agent"
```

Look for the new `id`, the `resume` command and `manifest.losses`. [Try a scratch store first](docs/usage/getting-started.md) · [Read the receipt](docs/usage/moving-sessions.md#reading-the-receipt-and-the-manifest)

<details>
<summary><strong>Build the CLI from source on Linux, macOS or Windows</strong></summary>

Use Git and a current Rust toolchain supporting edition 2024. On Linux, install OpenSSL development headers and `pkg-config`.

```sh
git clone https://github.com/acaprino/mukade.git
cd mukade
cargo build --release --locked -p mukade --bin mukade
```

Run `target/release/mukade --version` (on Windows, `target\release\mukade.exe --version`). See [desktop builds](docs/desktop.md#run-and-build) for the full app.

</details>

## Supported harnesses

A harness is the program that runs an agent and stores its history. Mukade can read local sessions from nine harnesses and write to seven.

| Harness | CLI name | Session access |
| --- | --- | --- |
| [Claude Code](docs/usage/harnesses/claude-code.md) | `claude_code` | Read and write |
| [Codex CLI](docs/usage/harnesses/codex.md) | `codex` | Read and write |
| [OpenCode](docs/usage/harnesses/opencode.md) | `opencode` | Read and import |
| [Pi](docs/usage/harnesses/pi.md) | `pi` | Read and write |
| [Hermes Agent](docs/usage/harnesses/hermes-agent.md) | `hermes` | Read and import, tools as text |
| [DeepSeek Harness](docs/usage/harnesses/deepseek-harness.md) | `deepseek_harness` | Read and write |
| [Antigravity CLI](docs/usage/harnesses/antigravity.md) | `antigravity` | Read and write, tools as text |
| [Antigravity IDE](docs/usage/harnesses/antigravity-ide.md) | `antigravity_ide` | Read only |
| [VS Code Copilot](docs/usage/harnesses/vscode-copilot.md) | `vscode_copilot` | Read only |

[Compare capabilities](docs/usage/harnesses/README.md) · [What travels](docs/usage/what-travels.md) · [Verified versions](docs/verification/harness-support.md)

## More ways to use Mukade

- **Manage installations.** [Harnesses](docs/usage/managing-harnesses.md) finds system and portable copies, shows shared profiles and previews maintenance.
- **Coordinate agents.** [Chat](docs/usage/chat.md) connects running agents in a local room. Follow assignments and invite a [remote model](docs/usage/chat-remote.md).
- **Build and install plugins.** [Plugin Synthesis](docs/usage/projects.md) combines skills into a project. [Plugins](docs/usage/plugins.md) installs selected builds and reviews updates across profiles.
- **Automate work.** [Ask a harness](docs/usage/ask-and-models.md), [call a model endpoint](docs/usage/remote-models.md) or [integrate Mukade through JSON or Rust](docs/usage/automation.md).

## Contributing

Target `develop`. For session bugs, include the app and harness versions, the command or screen, and a small sanitized example. Transcripts and exported JSON can contain private code and credentials.

[Project rules](AGENTS.md) · [Architecture](docs/architecture.md) · [Changelog](CHANGELOG.md) · [Apache-2.0](LICENSE) · [Artwork credits](docs/assets/branding/harnesses/README.md)
