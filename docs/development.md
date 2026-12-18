# Build and contribute to Mukade

[Architecture](architecture.md) · [Rust and JSON interfaces](usage/automation.md) · [Repository rules](../AGENTS.md) · [Release history](../CHANGELOG.md)

Work on `develop`. The owner's computer uses CI artifacts. The commands below are for a development environment where builds are allowed, such as a cloud workspace. To use the released app, see [installation](usage/getting-started.md#get-it).

## Build the CLI

Use Git and a current stable Rust toolchain supporting edition 2024. On Linux install OpenSSL development headers and `pkg-config`. From a new checkout run the following commands.

```sh
git clone --branch develop https://github.com/acaprino/mukade.git
cd mukade
cargo build --locked -p mukade --bin mukade
target/debug/mukade --identity
```

On Windows run `.\target\debug\mukade.exe`. To build the other command lines use `cargo build --locked -p mukade-chat -p vago -p muro`. Set [`MUKADE_DATA_DIR`](usage/configuration.md#where-its-files-go) to an absolute private folder outside the checkout before starting chat or using endpoint profiles.

The [fixture walkthrough](usage/getting-started.md#try-the-same-conversion-from-a-checkout) converts a Claude Code conversation into a fresh Pi store without signing in to an agent. Add the build directory to PATH or use the full executable path.

### Cargo features

| Feature | What it adds |
| --- | --- |
| `chat` | Shared local room service, MCP clients and launch adapters |
| `remote` | Direct API calls, model registry, remote room members and the encrypted profile vault (`argon2`, `chacha20poly1305`, `zeroize`, `unicode-normalization`). Enables chat and native TLS. |

Both are on by default. Rust clients can disable default features for the session readers and writers. The release builds the main CLI with `--no-default-features` and delegates chat and remote commands to the sibling `mukade-chat`.

### Muro: plugins and projects

Plugins, their sync and plugin projects are Muro's, as harness maintenance is Vago's. `crates/muro-core` is the library (Plugin Management, Plugin Synthesis and `muro --serve`, over the registry and factory crates) and `crates/muro` is the `muro` command line. `mukade` links none of it: `mukade plugins …` and `mukade factory …` run the `muro` beside it, and the desktop sends its plugin requests to `muro --serve`. Build it with `cargo build --locked -p muro`, which also builds `mukade-plugins` and `mukade-synthesis`, the commands of 0.1.13, each limited to its half of the actions. A checkout uses Python 3.10+, Git and curl for the package factory. For a checkout, run package commands from the workspace build directory with Python available. The Windows package includes its own tools in `resources`. See [commands and payloads](usage/plugin-cli.md).

## Run the desktop app

Use Node.js 24 or newer, npm and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform. Ubuntu CI uses `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libssl-dev` and `pkg-config`. Windows uses the MSVC toolchain and WebView2.

Run `npm ci` at the repository root. Read the [Sigrid guidelines](../AGENTS.md) before UI work. Then choose one command.

| Command | Result |
| --- | --- |
| `npm run dev` | Vite with browser sample data from [mock.ts](../apps/desktop/src/mock.ts). Useful for layout and screenshots. |
| `npm run desktop` | Builds the helper programs and starts the Tauri development window against local installations. |
| `npm run build` | Type-checks and builds the frontend. |
| `npm run desktop:build` | Builds a debug desktop executable and the helper programs without bundling an installer. |
| `npm run desktop:release` | Builds optimized binaries with the embedded UI. Distribution resources are assembled separately. |

The first `npm run dev` or `npm run build` uses curl to download the pinned [Potion multilingual 128M weights and tokenizer](https://huggingface.co/minishlab/potion-multilingual-128M/tree/73908c3438cf03b6a01bcb9611d62b23d0726f08) from Hugging Face (about 530 MB). To build offline, run `npm run search:prepare -- /path/to/files` with that revision's `model.safetensors` and `tokenizer.json` in the same directory. The script verifies SHA-256 hashes, quantizes each embedding to 8 bits and caches the 138 MB asset in `apps/desktop/public/search/`. Vite copies it into the desktop frontend. Keep the model [license notices](../apps/desktop/public/search-licenses.txt) with the app.

Do not point test writes at production profiles. An isolated Mukade data folder separates app state. Set individual harness roots as well to isolate session stores and native configuration.

## Verify the affected behavior

The [Verify configuration](../.github/verify.json) defines the lightweight jobs on `develop`. For code changes choose focused checks for the component involved. Examples include `npm test` for the desktop state logic, `cargo test --locked -p mukade --test serve` for host requests and `cargo test --locked -p vago-core` for inventory. The Windows job checks platform-specific Rust code. Use [live tests](live-tests.md) when you need evidence from installed harnesses.

Review documentation by reading it. Exercise examples against fixtures or a private local endpoint. Keep historical [verification notes](verification/) specific to the tested build, platform and provider.

## Packaging and releases

The [release configuration](../.github/release.json) lists the Windows programs, bundled factory resources, tools and desktop guide. `build-release.bat --no-install` stops after preparing `release\`. Without that option the script also installs to `D:\Software\Mukade` unless `--target` selects another directory. On POSIX, `sh build-release.sh` assembles the programs, guide and license. The Windows package includes private tools that the POSIX script expects on the system.

A push to `develop` runs Verify. A manually started release workflow there produces a development pre-release. The owner handles the version change, changelog and `develop` to `main` release pull request according to [the repository process](../AGENTS.md). Published tags stay fixed.
