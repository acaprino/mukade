<h1 align="center">
  <img src="docs/assets/branding/mukade-logo-oni.png" alt="Mukade" width="640">
</h1>

<p align="center"><strong>Continue a coding-agent session in a different harness.</strong></p>

<p align="center">
  <a href="https://github.com/acaprino/mukade/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/acaprino/mukade?sort=date&amp;style=flat-square"></a>
  <a href="https://github.com/acaprino/mukade/actions/workflows/verify.yml"><img alt="Verify" src="https://img.shields.io/github/actions/workflow/status/acaprino/mukade/verify.yml?branch=develop&amp;style=flat-square&amp;label=verify"></a>
  <a href="https://github.com/acaprino/mukade/actions/workflows/release.yml"><img alt="Release build" src="https://img.shields.io/github/actions/workflow/status/acaprino/mukade/release.yml?branch=main&amp;style=flat-square&amp;label=release%20build"></a>
  <a href="LICENSE"><img alt="Apache-2.0 license" src="https://img.shields.io/github/license/acaprino/mukade?style=flat-square"></a>
</p>

<p align="center">
  <a href="#quickstart">Quickstart</a> ·
  <a href="#supported-harnesses">Harnesses</a> ·
  <a href="#desktop-app">Desktop</a> ·
  <a href="docs/README.md">Docs</a> ·
  <a href="https://github.com/acaprino/mukade/issues/new">Report a bug</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshots/session-handoff-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/assets/screenshots/session-handoff-light.png">
  <img src="docs/assets/screenshots/session-handoff-light.png" alt="Mukade showing the Aurora Atlas release handoff transcript, its subagent sessions, and the Hop action.">
</picture>

<sub>Mukade's browser preview with a fictional release handoff to Codex.</sub>

Start a task in Claude Code and pick it up in Pi, Codex CLI, or another supported destination. Mukade reads the saved conversation and creates a native session in the destination harness. The original stays intact. A receipt shows the new session ID and how to resume, and a manifest records what was converted or omitted.

- **Find and inspect history.** Browse standard and portable stores, including supported session branches and subagents.
- **Carry sessions between machines.** Export a session as JSON, then import it into a writable harness.
- **Find every installation.** `vago.exe`, beside `mukade.exe`, inventories system installations and portable copies (`vago list`), inspects one (`describe`), finds portable copies in a folder (`scan`) and reads the upstream version feeds (`versions`).
- **Ask a harness from a script.** Find installed harnesses and available models, send a prompt, and capture the answer as text or JSON.
- **Compare remote models.** Search the [local models.dev registry](docs/usage/model-registry.md), inspect each provider's limits and save a profile for direct API calls.
- **Connect running agents.** Use a local MCP room when agents need to exchange messages or follow work across harnesses.

## Quickstart

**Windows x64.** Download `Mukade-<version>-setup.exe` or extract `Mukade-<version>-windows-x64.zip` to a local folder. The release includes the desktop app, `mukade-ui.exe`, and three command lines: `mukade.exe` (sessions, hops, asking a harness), `mukade-chat.exe` (the chat rooms and the remote endpoints; larger than `mukade.exe`, as it holds Mukade's session library as well as the chat service) and `vago.exe` (find the harnesses). Keep the four in one folder: `mukade chat …` and `mukade ask remote …` still work because `mukade.exe` hands them to `mukade-chat.exe` beside it. The desktop app uses WebView2 and needs the command lines beside it. [Latest release](https://github.com/acaprino/mukade/releases/latest)

In PowerShell, from the folder containing `mukade.exe`, point Mukade at your Claude Code and Pi stores. The example uses their standard paths. Substitute an ID from the session list.

```powershell
$env:CLAUDE_CONFIG_DIR = Join-Path $HOME '.claude'
$env:PI_CODING_AGENT_DIR = Join-Path $HOME '.pi\agent'
.\mukade.exe list claude_code
.\mukade.exe hop claude_code YOUR_SESSION_ID pi
```

Run the receipt's resume command from the project folder. Keep the destination store variable set when you resume. You can also pass `--root` and `--dest-root` to select stores explicitly, and `--cwd` if the destination uses a different checkout. [First handoff](docs/usage/getting-started.md) · [Reading the receipt](docs/usage/moving-sessions.md#reading-the-receipt-and-the-manifest)

<details>
<summary><strong>Build the CLI from source</strong></summary>

Use Git and a Rust toolchain that supports the 2024 edition. The default features also require the OpenSSL headers and `pkg-config` on Linux.

```bash
git clone https://github.com/acaprino/mukade.git
cd mukade
cargo build --release --locked -p mukade --bin mukade
```

The executable is in `target/release/`. See the [desktop build instructions](docs/desktop.md#run-and-build) for `mukade-ui`.

</details>

## Supported harnesses

<table>
  <tr>
    <td align="center" valign="top" width="212">
      <br>
      <img src="docs/assets/branding/harnesses/claude-code.svg" height="52" alt=""><br>
      <strong>Claude Code</strong><br>
      <code>claude_code</code><br>
      <sub>Read and write</sub>
      <br><br>
    </td>
    <td align="center" valign="top" width="212">
      <br>
      <img src="docs/assets/branding/harnesses/codex.svg" height="52" alt=""><br>
      <strong>Codex CLI</strong><br>
      <code>codex</code><br>
      <sub>Read and write</sub>
      <br><br>
    </td>
    <td align="center" valign="top" width="212">
      <br>
      <img src="docs/assets/branding/harnesses/opencode.svg" height="52" alt=""><br>
      <strong>OpenCode</strong><br>
      <code>opencode</code><br>
      <sub>Read and write</sub>
      <br><br>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="212">
      <br>
      <img src="docs/assets/branding/harnesses/pi.svg" height="52" alt=""><br>
      <strong>Pi</strong><br>
      <code>pi</code><br>
      <sub>Read and write</sub>
      <br><br>
    </td>
    <td align="center" valign="top" width="212">
      <br>
      <img src="docs/assets/branding/harnesses/hermes.png" height="52" alt=""><br>
      <strong>Hermes Agent</strong><br>
      <code>hermes</code><br>
      <sub>Read and write</sub>
      <br><br>
    </td>
    <td align="center" valign="top" width="212">
      <br>
      <img src="docs/assets/branding/harnesses/deepseek.svg" height="52" alt=""><br>
      <strong>DeepSeek Harness</strong><br>
      <code>deepseek_harness</code><br>
      <sub>Read and write</sub>
      <br><br>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top" width="212">
      <br>
      <img src="docs/assets/branding/harnesses/antigravity.svg" height="52" alt=""><br>
      <strong>Antigravity CLI</strong><br>
      <code>antigravity</code><br>
      <sub>Read and write</sub>
      <br><br>
    </td>
    <td align="center" valign="top" width="212">
      <br>
      <img src="docs/assets/branding/harnesses/antigravity.svg" height="52" alt=""><br>
      <strong>Antigravity IDE</strong><br>
      <code>antigravity_ide</code><br>
      <sub>Read only</sub>
      <br><br>
    </td>
    <td align="center" valign="top" width="212">
      <br>
      <img src="docs/assets/branding/harnesses/vscode-copilot.png" height="52" alt=""><br>
      <strong>VS Code Copilot</strong><br>
      <code>vscode_copilot</code><br>
      <sub>Read only</sub>
      <br><br>
    </td>
  </tr>
</table>

Tool history, reasoning, branching, and compaction capabilities depend on the source and destination. [Support matrix and CLI IDs](docs/usage/harnesses/README.md) · [What travels](docs/usage/what-travels.md) · [Live verification](docs/live-tests.md)

## Desktop app

Open `mukade-ui.exe` to browse and search sessions, inspect transcripts, and preview a hop before writing. The app can export, import, and resume sessions from the receipt, and it can manage MCP rooms. [Desktop guide](docs/desktop.md)

Open **Plugin Synthesis** to [create and harmonize plugins](docs/usage/projects.md), open existing Muro `.mp` files, review decisions, simulate requests and export builds. The factory is available through `mukade factory`.

Open **Plugins** to [manage your plugin list](docs/usage/plugins.md), choose the harnesses for each plugin and review or schedule updates. The CLI uses the same list through `mukade plugins`.

## Automation

### Asking a harness

Run `mukade harnesses --json` to discover available executables. Use `mukade models codex` to look up model choices or `mukade ask codex --json "Summarize this repository"` to get an answer through Codex's own configuration and credentials. [Ask and models](docs/usage/ask-and-models.md)

### Calling a model directly

Run `mukade endpoints protocols` to see the 42 remote adapters available offline, including
Gemini, Claude, OpenAI, Vertex, Bedrock and Ollama. With a saved profile, use
`mukade models remote --endpoint <name>` to query its catalog where supported and
`mukade ask remote --endpoint <name> "Hello"` to send a prompt.
The [remote model guide](docs/usage/remote-models.md) covers model families, example IDs,
authentication, tool calls, JSON output, limits and sources.

### Working with a project

For a Codex desktop chat with a local project, `mukade work` inspects the Git state and `mukade handoff` prepares a handoff note. Use `mukade chat` to manage the local MCP room service from the CLI. [Hosted chats](docs/usage/work-and-handoff.md) · [MCP chat](docs/usage/chat.md)

### Rust library

Embed Mukade through the Rust crate. Add it with `cargo add mukade --git https://github.com/acaprino/mukade.git`, then use `hop` with a source session ID and the configured store roots.

```rust
use mukade::{HarnessId, HopRequest, hop};
use mukade::{hop::SessionRef, roots::StoreRoots};

fn main() -> Result<(), mukade::HopError> {
    let source = SessionRef::id(HarnessId::ClaudeCode, "YOUR_SESSION_ID");
    let request = HopRequest::new(source, HarnessId::Pi, StoreRoots::from_env());
    let receipt = hop(&request)?;
    println!("{}", receipt.dest_id);
    Ok(())
}
```

The crate also exposes `export` and `import` for callers that manage session documents. [Rust and host integration](docs/usage/automation.md)

## Contributing

Include the harness, version, command, and a sanitized transcript fixture when reporting a session bug. Open pull requests against `develop`. [Contributor instructions](AGENTS.md) · [Adapter architecture](docs/architecture.md#adding-a-harness) · [Changelog](CHANGELOG.md)

## License

[Apache-2.0](LICENSE). The [harness marks](docs/assets/branding/harnesses/README.md) belong to their respective owners.

The [cross-application harness tests](docs/verification/harness-support.md) record the most recent verified version of each CLI, including plugin installation, removal and process shutdown.
