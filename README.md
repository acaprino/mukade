<h1 align="center">
  <img src="docs/assets/branding/mukade-logo-oni.png" alt="Mukade" width="460">
</h1>

<p align="center"><strong>Mukade is a desktop app and CLI for working with AI coding agents across harnesses: read their sessions in nine of them and continue them in another, query local and API models, run multi-agent chat rooms, keep track of every installation, and build and sync plugins and skills.</strong></p>
<p align="center">Start in Claude Code. Continue in Codex. Ask a local model. Run an agent swarm.<br>Describe the result and let your harness choose the installed skills.</p>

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
  <a href="docs/README.md">Docs</a> ·
  <a href="docs/usage/commands.md">CLI reference</a> ·
  <a href="docs/usage/examples.md">CLI examples</a> ·
  <a href="docs/usage/README.md">User manual</a> ·
  <a href="https://github.com/acaprino/mukade/issues/new">Report a bug</a>
</p>

<table>
  <tr>
    <td width="50%" valign="top">
      <strong><a href="docs/usage/moving-sessions.md">Cross-harness sessions</a></strong><br>
      Find a Claude Code conversation, inspect its tool calls and continue in Codex or Pi. Export it for another machine and review conversion losses.
    </td>
    <td width="50%" valign="top">
      <strong><a href="docs/usage/ask-and-models.md">Local models &amp; APIs</a></strong><br>
      Use one CLI to query a model through a harness or a local OpenAI-compatible API. Get plain text or JSON back.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <strong><a href="docs/usage/chat.md">Agent swarm chat</a></strong><br>
      Bring agents from different harnesses into one chat room. Assign work, follow replies, replay the conversation and invite a model over an API.
    </td>
    <td valign="top">
      <strong><a href="docs/usage/managing-harnesses.md">Harness management</a></strong><br>
      Find system and portable installations. See which profiles they share, compare versions and preview installs, updates or repairs.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <strong><a href="docs/usage/projects.md">Plugin workflows</a></strong><br>
      Choose session rules, describe goals and order native skills across plugins. Preview what reaches each harness.
    </td>
    <td valign="top">
      <strong><a href="docs/usage/plugins.md">Plugin sync</a></strong><br>
      Sync plugins across harnesses and profiles. Pin a version, review changes or keep selected installations up to date automatically.
    </td>
  </tr>
</table>

Press **Ctrl+Shift+N** for [Quick launch](docs/usage/harnesses/README.md#quick-launch). Choose recent folders across all harnesses or just one, hold **Alt** to see the matrix, and pin a folder, CLI and flags to **F2–F4**.

Press **Ctrl+Shift+F** for [offline multilingual search](docs/desktop.md#multilingual-search) across Help, chat, session listings and the open conversation. Use **Ctrl+F** inside a conversation to find a turn by topic or phrase.

## Inside Mukade

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshots/session-handoff-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/screenshots/session-handoff-light.png">
  <img src="docs/assets/screenshots/session-handoff-light.png" alt="The session list beside a Claude Code conversation, with its Overview, Conversation, Raw and Ask tabs and the Resume and Hop actions.">
</picture>

<sub>Sessions · Desktop preview using the repository’s <a href="fixtures/claude_code/subagents/">sample Claude Code conversation</a>.</sub>

<details>
<summary><strong>Chat</strong> · Follow a lead, a worker, a peer and an observer across four harnesses</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshots/chat-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/screenshots/chat-light.png">
  <img src="docs/assets/screenshots/chat-light.png" alt="The Swarm view of a sample room: a lead, a worker, a peer and an observer, the messages between them and the role of the selected agent.">
</picture>

[Start a room](docs/usage/chat.md) · [Invite a model](docs/usage/chat-remote.md)

</details>

<details>
<summary><strong>Multilingual search</strong> · Find English instructions with a question in another language</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshots/help-search-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/screenshots/help-search-light.png">
  <img src="docs/assets/screenshots/help-search-light.png" alt="An Italian search for agent permissions opens the English guide to swarm roles.">
</picture>

Press **F1** to search the offline manual. Try the same [local search](docs/desktop.md#multilingual-search) in chat or in a loaded session.

</details>

<details>
<summary><strong>Plugins</strong> · Organize native workflows and sync plugins across profiles</summary>

| [Plugin workflows](docs/usage/projects.md) | [Plugin sync](docs/usage/plugins.md) |
| --- | --- |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshots/synthesis-dark.png"><img src="docs/assets/screenshots/synthesis-light.png" alt="New project form with one source per line."></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshots/plugins-dark.png"><img src="docs/assets/screenshots/plugins-light.png" alt="Add a plugin from a repository, directory or project file."></picture> |

</details>

<details>
<summary><strong>Harnesses</strong> · Compare system and portable copies</summary>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshots/harnesses-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/screenshots/harnesses-light.png">
  <img src="docs/assets/screenshots/harnesses-light.png" alt="Example inventory with active programs, installed versions, missing copies and the size of each home.">
</picture>

The preview uses sample paths and versions. [Inspect your installations](docs/usage/vago.md).

</details>

## Quickstart

Install [Mukade for Windows x64](https://github.com/acaprino/mukade/releases/latest) or extract the entire portable ZIP. Keep the programs and `resources` together. The desktop app uses WebView2. In PowerShell, run the examples from the release folder. Press **F1** in the desktop app to search the offline manual, explore [swarm roles](docs/usage/swarm.md) and prepare [PowerShell or Bash commands](docs/usage/recipes.md).

### Continue a session in another harness

Open **mukade-ui.exe → Sessions**, pick a conversation and choose **Hop**. Review the destination, project folder and plan. Leave the prompt blank to inspect the copy before asking the new agent to act.

```powershell
.\mukade.exe list claude_code --root "$HOME\.claude"
$session = Read-Host 'Session ID'
.\mukade.exe hop claude_code $session pi --root "$HOME\.claude" --dest-root "$HOME\.pi\agent"
```

A hop creates a new native session and preserves the original. The receipt gives its `id`, `resume` command and `manifest.losses`. In the [sample hop](docs/usage/getting-started.md#try-the-same-conversion-from-a-checkout), all eight messages reach Pi and the two `Agent` calls become text.

> [!NOTE]
> A hop copies conversation history. Keep project files and credentials available separately. If only the project remains, [continue from its Git state](docs/usage/work-and-handoff.md).

### Ask a model from the terminal

Use a configured harness, or point Mukade at an OpenAI-compatible server. The second example assumes a server on port 11434 that lists its models. Choose an installed chat model from the response.

```powershell
.\mukade.exe ask pi "Suggest two edge cases for a CSV parser."
```

```powershell
$api = 'http://127.0.0.1:11434/v1'
.\mukade.exe models remote --base-url $api
$model = Read-Host 'Model ID'
.\mukade.exe ask remote --base-url $api --model $model --json "Suggest two edge cases for a CSV parser."
```

`remote` selects the API client, even on localhost. A harness runs on your machine but may use a cloud provider. [Local inference](docs/usage/ask-and-models.md) · [API profiles](docs/usage/remote-models.md) · [Profile vault](docs/usage/remote-models.md#keep-profiles-and-keys-in-the-vault) · [MCP tools and images](docs/usage/mcp-vision.md)

### Start a swarm

With Claude Code and Pi configured, run the two commands in **separate terminals** from the project directory with Mukade on PATH. The first launch opens the room. Open **Chat → review** to see participants and assignments.

```sh
mukade chat launch claude_code --room review --role lead --listen 300
```

```sh
mukade chat launch pi --room review --role worker --listen 300
```

Ask the lead to address a specific task to the worker by name. A worker signals `done` or `blocked`. Choose `--role peer` for free-form replies. [Chat guide](docs/usage/chat.md)

### Build once and sync across harnesses

Open **Plugins → Workflows**, select the harness and choose **Configure**. Review the suggested goals or add your own. Choose **Preview instructions** and **Approve and save**. For Codex, run **Check now** in **Library**, review and apply the plan, then start a new session. See [native workflows](docs/usage/projects.md) for other hosts and existing `.mp` projects.

Use [Mukade’s plugin commands](docs/usage/plugin-cli.md) to work with the same plugins, profiles and projects as the desktop. Keep `mukade-plugin-cli` beside `mukade`.

```powershell
.\mukade.exe plugins list
.\mukade.exe plugins projects
.\mukade.exe factory --help
```

<details>
<summary><strong>Build the CLI from source on Linux, macOS or Windows</strong></summary>

Use Git and a current Rust toolchain supporting edition 2024. On Linux, install OpenSSL development headers and `pkg-config`.

```sh
git clone https://github.com/acaprino/mukade.git
cd mukade
cargo build --release --locked -p mukade --bin mukade
cargo build --release --locked -p mukade-plugin-cli
```

Run `target/release/mukade --version` (on Windows, `target\release\mukade.exe --version`). See [desktop builds](docs/desktop.md#run-and-build) for the full app.

</details>

## Supported harnesses

A harness is the program that runs an agent and stores its history. Mukade can read local sessions from nine harnesses and write to seven.

| Harness | CLI name | Session access |
| --- | --- | --- |
| <img src="docs/assets/branding/harnesses/claude-code.svg" alt="" width="18"> &nbsp; [Claude Code](docs/usage/harnesses/claude-code.md) | `claude_code` | Read and write |
| <img src="docs/assets/branding/harnesses/codex.svg" alt="" width="18"> &nbsp; [Codex CLI](docs/usage/harnesses/codex.md) | `codex` | Read and write |
| <img src="docs/assets/branding/harnesses/opencode.svg" alt="" width="18"> &nbsp; [OpenCode](docs/usage/harnesses/opencode.md) | `opencode` | Read and import |
| <img src="docs/assets/branding/harnesses/pi.svg" alt="" width="18"> &nbsp; [Pi](docs/usage/harnesses/pi.md) | `pi` | Read and write |
| <img src="docs/assets/branding/harnesses/hermes.png" alt="" width="18"> &nbsp; [Hermes Agent](docs/usage/harnesses/hermes-agent.md) | `hermes` | Read and import, tools as text |
| <img src="docs/assets/branding/harnesses/deepseek.svg" alt="" width="18"> &nbsp; [DeepSeek Harness](docs/usage/harnesses/deepseek-harness.md) | `deepseek_harness` | Read and write |
| <img src="docs/assets/branding/harnesses/antigravity.svg" alt="" width="18"> &nbsp; [Antigravity CLI](docs/usage/harnesses/antigravity.md) | `antigravity` | Read and write, tools as text |
| <img src="docs/assets/branding/harnesses/antigravity.svg" alt="" width="18"> &nbsp; [Antigravity IDE](docs/usage/harnesses/antigravity-ide.md) | `antigravity_ide` | Read only |
| <img src="docs/assets/branding/harnesses/vscode-copilot.png" alt="" width="18"> &nbsp; [VS Code Copilot](docs/usage/harnesses/vscode-copilot.md) | `vscode_copilot` | Read only |

[Compare capabilities](docs/usage/harnesses/README.md) · [What travels](docs/usage/what-travels.md) · [Verified versions](docs/verification/harness-support.md)

## Documentation and contributing

[User manual](docs/usage/README.md) · [Desktop guide](docs/desktop.md) · [CLI reference](docs/usage/commands.md) · [Rust and JSON integration](docs/usage/automation.md) · [Troubleshooting](docs/usage/troubleshooting.md)

Target `develop`. For session bugs, include the app and harness versions, the command or screen, and a small sanitized example. Transcripts and exported JSON can contain private code and credentials.

[Project rules](AGENTS.md) · [Architecture](docs/architecture.md) · [Changelog](CHANGELOG.md) · [Apache-2.0](LICENSE) · [Artwork credits](docs/assets/branding/harnesses/README.md)
