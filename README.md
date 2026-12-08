<h1 align="center">
  <img src="docs/assets/branding/mukade-logo-oni.png" alt="Mukade" width="780">
</h1>

<p align="center"><strong>Continue a coding-agent session in a different harness.</strong></p>

<p align="center">
  <a href="#quickstart">Quickstart</a> ·
  <a href="#supported-harnesses">Harnesses</a> ·
  <a href="#ask-a-harness-from-a-script">Ask a harness</a> ·
  <a href="#desktop-app">Desktop app</a> ·
  <a href="#local-mcp-chat">MCP chat</a> ·
  <a href="#ecosystem">Ecosystem</a> ·
  <a href="#contributing">Contributing</a>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-77a98a" alt="Apache-2.0 license"></a>
  <a href="#rust-library"><img src="https://img.shields.io/badge/Rust-CLI%20%2B%20library-c17451" alt="Rust CLI and library"></a>
</p>

---

Start a task in Claude Code, then pick it up in Pi, Codex, or another supported harness. Mukade reads the saved history and creates a **native session** in the destination. The original session stays intact. The receipt gives you the new session ID, the command to resume it, and a manifest of what was converted or left behind.

- **Browse and resume** sessions from multiple harnesses in one desktop window.
- **Export and import** sessions as JSON for backups or handoffs to another machine.
- **Ask any installed harness from a script.** `mukade models` lists the models each one can use; `mukade ask` sends it a prompt, with the model, effort or session you choose, and prints its answer as text or JSON.
- **Connect running agents** in a local MCP room so they can exchange messages and follow each other's work.
- **Find the work of a chat you cannot read.** A chat the Codex desktop app hosts on ChatGPT is listed when its project has a local folder. `mukade work` shows what git holds there, and `mukade handoff` prepares a note on it and the command that starts Claude Code or Codex CLI there (with `--run` it starts it). The conversation's text is not read yet.
- **Embed the handoff** in your own tool through the Rust library.

## Quickstart

**Windows x64: download.** Take `Mukade-<version>-windows-x64.zip` from [Releases](https://github.com/acaprino/mukade/releases) and
extract it to a plain local folder, for example `C:\tools\mukade`. Not into a git checkout or a
OneDrive folder (on Windows 11 often the Desktop and Documents): [chat refuses those](docs/usage.md#local-chat-between-harness-instances).

| file | what it is |
| --- | --- |
| `mukade.exe` | the command line: `list`, `hop`, `dump`, `write`, `chat` … |
| `mukade-ui.exe` | the [desktop app](docs/desktop.md); needs the WebView2 runtime, part of Windows 11, and `mukade.exe` beside it |

The programs are not signed: Windows SmartScreen may ask before the first run (**More info** →
**Run anyway**). `Mukade-<version>-setup.exe`, on the same page, installs them instead.

**Any platform: build from source** with [Rust](https://rustup.rs/) and Git.

```sh
git clone https://github.com/acaprino/mukade.git
cd mukade
cargo build --release --locked
```

The build produces `mukade` in `target/release/`, with `.exe` on Windows; the desktop app has [its own build](docs/desktop.md#run-and-build). Add that directory to your `PATH` or run the binaries by their paths.

**Continue a Claude Code session in Pi.** Replace `SESSION_ID` with an ID from `list` and use the paths to your own stores.

```text
mukade list claude_code --root "/path/to/.claude"
mukade hop claude_code SESSION_ID pi --root "/path/to/.claude" --dest-root "/path/to/.pi/agent" --manifest hop.json
```

Run the receipt's `resume` command from the project folder. Pass `--cwd` when the destination uses a different checkout. With the default compaction settings, the hop converts the selected history locally. The destination harness uses its own model and credentials when you resume.

[Full usage guide](docs/usage.md) · [Store configuration](docs/usage.md#7-stores-and-executables) · [Reading the receipt](docs/usage.md#4-reading-the-receipt-and-the-manifest)

## Supported harnesses

All seven adapters can list and export sessions, and can act as both the source and destination of a hop. `mukade harnesses` shows which installations and stores Mukade can see on your machine.

| Harness | CLI ID | Session support | Chat connection |
| --- | --- | --- | --- |
| <img src="docs/assets/branding/harnesses/claude-code.svg" width="24" alt=""> **[Claude Code](docs/harnesses/claude-code.md)** | `claude_code` | Read and write · detects running sessions · carries every branch of its tree | CLI · MCP live-tested |
| <img src="docs/assets/branding/harnesses/codex.svg" width="24" alt=""> **[Codex CLI](docs/harnesses/codex.md)** | `codex` | Read and write · carries every branch of a thread (redone pages, rollbacks) · lists the hosted chats of the Codex app that have a local folder, as unreadable | CLI · MCP live-tested |
| <img src="docs/assets/branding/harnesses/opencode.svg" width="24" alt=""> **[OpenCode](docs/harnesses/opencode.md)** | `opencode` | Read and write · imports via OpenCode | CLI · MCP setup · launch plugin (seen live with OpenCode 2.2.5) |
| <img src="docs/assets/branding/harnesses/pi.svg" width="24" alt=""> **[Pi](docs/harnesses/pi.md)** | `pi` | Read and write · carries every branch of its tree | CLI · MCP setup · launch extension (seen live with Pi 1.4.0) |
| <img src="docs/assets/branding/harnesses/hermes.png" width="24" alt=""> **[Hermes Agent](docs/harnesses/hermes-agent.md)** | `hermes` | Read and write · imported tool history travels as text | CLI |
| <img src="docs/assets/branding/harnesses/deepseek.svg" width="24" alt=""> **[DeepSeek Harness](docs/harnesses/deepseek-harness.md)** | `deepseek_harness` | Read and write · native `dsh` session logs | CLI |
| **[Antigravity CLI](docs/harnesses/antigravity.md)** | `antigravity` | Read and write · tool history travels as text in both directions | CLI · MCP setup · launch hooks in the project (seen live with agy 1.5.20) |

Every pair of the six, at the versions out on 2026-11-28 (Claude Code 2.1.332, Codex 0.172.0, OpenCode 2.4.2, Pi 1.7.0, Hermes 0.23.5, DeepSeek Harness 0.2.2-rc.5), was hopped, read back and opened by the destination itself, each in a store of its own and without a model: [live tests](docs/live-tests.md) · [record](docs/verification/2026-11-28-live-runner.md). Hermes import and readback were [verified on v0.23.1](docs/verification/2026-11-12-hermes-writer-live.md). A DeepSeek session was imported and resumed with [`dsh` 0.2.2-rc.1](docs/verification/2026-11-12-dsh-writer-live.md). Source-model summaries and destination-native compaction are available for Claude Code, Codex, OpenCode, and Pi. The Codex summary path was tested against a mock provider. [Compaction options](docs/usage.md#5-choose-what-travels) · [Summary verification](docs/verification/source-model-summary-live.md)

## What travels with a session

Mukade reads the transcript in the source harness's native order, converts messages and tool history, checks the destination's format, then writes a new session. Tool calls the destination cannot represent can travel as text. Provider-specific reasoning follows the selected reasoning policy and the destination's replay support.

Use `--children` to include supported subagent sessions, `--interrupted drop` to leave out unfinished work, or `--compaction portable` to carry an existing summary and its remaining turns. The manifest records conversions, omissions, and the fingerprint of the source.

[History and compaction](docs/usage.md#5-choose-what-travels) · [Tool conversion tables](docs/tool-conversion-tables.md) · [Interchange specification](docs/session-interchange-spec.md)

## Ask a harness from a script

Another program can use every harness on the machine through one command line: which harnesses there are, which models each can use, and one prompt with its answer. The harness answers with its own credentials, configuration and tools, as its print mode would; Mukade holds no key.

```sh
mukade harnesses --json                     # each harness: executable, version, "ask", "models"
mukade models codex                         # the models `ask --model` takes, one per line
mukade ask pi --model anthropic/claude-haiku-5.5 --provider openrouter "Summarize README.md"
echo "Review the last commit" | mukade ask codex --effort high --ephemeral --json
```

The prompt reaches the harness on stdin, intact. `--json` prints the answer with its session ID (continue it with `--session`), the model the harness reports, the tokens and cost it counted. `--ephemeral` keeps nothing in the harness's store; an option a harness cannot honour is refused, never dropped; stopping Mukade stops the harness and what it started. Claude Code, Codex, OpenCode, Pi, Hermes Agent, DeepSeek Harness and Antigravity CLI can be asked; the model lists come from Codex, OpenCode and Pi themselves, and Claude Code's documented aliases from Mukade's catalog. [`mukade ask`](docs/usage.md#mukade-ask) · [`mukade models`](docs/usage.md#mukade-models) · [Live record](docs/verification/ask-and-models-live.md)

## Desktop app

`mukade-ui.exe` browses every installation's sessions and reads them, then hops, exports, imports or resumes them in a terminal, and runs the chat rooms: who wrote to whom, writing as you, launching agents. Use `--scan <directory>` to discover additional installations. Everything the window does is a request to the `mukade.exe` beside it ([`mukade serve`](docs/usage.md#mukade-serve)): the command line is the one implementation, and the window is a client of it. [Desktop guide](docs/desktop.md)

## Local MCP chat

Start a background server and open a room for running agents. Peers can exchange messages, observers can follow a reduced transcript, and a lead can assign work to workers. Agents can join and check for messages through MCP or the CLI.

```sh
mukade chat start
mukade chat open --name design
mukade chat tools
```

A member may also be remote: `mukade chat remote <endpoint> --room <name>` puts a model reached over an API (OpenAI, Anthropic, OpenRouter, a local OpenAI-compatible server) in the room, with no tools, a reply limit and its key read from an environment variable ([remote members](docs/usage.md#remote-members)).

Use `mukade chat launch <harness> --room <name>` to start Claude Code, Codex, OpenCode, Pi or Antigravity CLI already in a room (for agy, hooks are added to the project's `.agents/hooks.json`), or `mukade chat connect <harness> --dry-run` to preview a permanent MCP setup. Launched Claude Code, Codex, OpenCode and Pi instances have exchanged messages through the server in live tests. Built from source? Chat refuses a data folder inside the clone: copy `release/` out of it, or set `MUKADE_DATA_DIR` first ([why](docs/usage.md#local-chat-between-harness-instances)). [Connection instructions](docs/usage.md#local-chat-between-harness-instances) · [Live test record](docs/verification/2026-11-12-chat-live.md)

## Rust library

```sh
cargo add mukade --git https://github.com/acaprino/mukade.git
```

```rust
use mukade::{HarnessId, HopRequest, hop};
use mukade::hop::SessionRef;
use mukade::roots::StoreRoots;

fn main() -> Result<(), mukade::HopError> {
    let request = HopRequest::new(
        SessionRef::id(HarnessId::ClaudeCode, "SESSION_ID"),
        HarnessId::Pi,
        StoreRoots::from_env(),
    );
    let receipt = hop(&request)?;
    println!("{}", receipt.dest_id);
    println!("{:?}", receipt.resume_command);
    println!("{}", receipt.manifest);
    Ok(())
}
```

The example reads the source and destination store paths from the harnesses' environment variables. The crate also exposes `export`, `import`, and `hop_into` for hosts that manage their own stores. [Host options](docs/usage.md#6-host-and-automation-options) · [Rust API specification](docs/session-interchange-spec.md#12-rust-surface)

### Asking a harness

What `mukade ask` and `mukade models` do is two calls, with no `chat` feature needed:

```rust
use mukade::ask::{ask, AskOpts};
use mukade::models::{list_models, ModelsOpts};
use mukade::{HarnessId, roots::StoreRoots};

let roots = StoreRoots::from_env();
let models = list_models(HarnessId::Codex, &roots, &ModelsOpts::default())?;
let opts = AskOpts { model: Some(models.models[0].spec.clone()), ephemeral: true, ..AskOpts::default() };
let reply = ask(HarnessId::Codex, "Which test is the slowest?", &roots, &opts)?;
println!("{} ({:?})", reply.text, reply.usage);
```

`ask_command` and `parse_answer` build a harness's command and read its output without running anything.
[Design](docs/superpowers/specs/2026-12-08-ask-and-models-design.md)

### Reading a session of any size

No session is too large to read. Through `mukade::reader::Reader`, or the command line:

| you want | call | command |
|---|---|---|
| one session's id, project, title, time, parent | `overview(id, &roots)`: the two ends of its file, constant time | `mukade overview <harness> <id>` |
| the conversation, long texts cut | `read_clipped(id, &roots, 4096)`: a file up to 16 MiB is read whole and clipped; a bigger one is decoded one record at a time and the text is never held | `mukade dump <harness> <id> --clip 4096` |
| every word, in order, for search or export | `read_streamed(id, &roots, &mut on_entry)`: the full entries one at a time | `mukade dump <harness> <id> --stream` |
| the interchange document of a huge session | `wire::DocumentWriter` fed by `read_streamed_with_meta`: the bytes `to_document` gives, one message at a time | `mukade dump <harness> <id>` (whole) |

The clipped read has the entries, ids, kinds and order of the full read; every cut string is a prefix
of the full one. Claude Code, Codex and Pi have their own code; the other harnesses read whole. A
229 MiB session: the whole read peaks at 612 MiB, the clipped one at 70 MiB, the streamed one at 50 MiB.
[Guide](docs/reading-large-sessions.md) · [How it works](docs/architecture.md#reading-a-session-of-any-size)

### The `chat` feature

The local chat service (MCP server and client, HTTP, an async runtime) is the cargo feature `chat`,
on by default. A program that only reads and writes sessions leaves it out, with its dependencies:

```toml
mukade = { git = "https://github.com/acaprino/mukade.git", default-features = false }
```

That leaves `anyhow`, `chrono`, `rusqlite`, `ruzstd`, `serde`, `serde_json`, `toml_edit`, `uuid` and
`windows-sys` (`libc` elsewhere). The `chat` module and the `mukade chat` command need the feature.

The remote members of a room are the feature `remote`, also on by default: it adds
[`genai`](https://crates.io/crates/genai) (pinned exactly) and the operating system's TLS (SChannel
on Windows, Security.framework on macOS, OpenSSL on Linux, so a Linux build needs `libssl-dev` and
`pkg-config`). `default-features = false, features = ["chat"]` keeps the chat service without them.


## Ecosystem

| Project | Role |
| --- | --- |
| **[Shinatama](https://github.com/acaprino/shinatama)** | Desktop workspace for running coding agents in tiled terminals. Mukade started here as a session-interchange library, and Shinatama embeds Mukade's session readers. [Session integration record](https://github.com/acaprino/shinatama/blob/main/docs/mukade-handover.md) |
| **[Muro](https://github.com/acaprino/acaprinoprivate)** | Builds skill packages and session policies for multiple agent hosts. Muro packages the capabilities an agent can use, and Mukade moves the session history between harnesses. |

Both companion repositories are private on GitHub.

## Contributing

Open a [GitHub issue](https://github.com/acaprino/mukade/issues) with the harness, version, command, and a small sanitized fixture if the issue involves a transcript. The [adapter architecture](docs/architecture.md#adding-a-harness) describes where readers, writers, and tests belong.

```sh
cargo test --locked --workspace
```

Against real installs of the six harnesses, each in a folder of its own (`.live/`, gitignored), without touching your stores or calling a model:

```sh
node tests/live/run.mjs
```

[Live tests](docs/live-tests.md): what it installs, how each destination is checked, the options.

[Technical documentation](docs/README.md#technical-reference) · [Verification records](docs/README.md#verification-records)

## License

[Apache-2.0](LICENSE). The [harness marks](docs/assets/branding/harnesses/README.md) belong to their respective owners.
