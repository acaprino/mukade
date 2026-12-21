#!/usr/bin/env sh
# Build Mukade and assemble the portable package in ./release (build-release.bat for Windows):
#   release/mukade-ui        the desktop app (Tauri, the UI embedded)
#   release/mukade           the command line of sessions and hops
#   release/mukade-chat      the swarm chat's and the remote endpoints', release/vago finds the harnesses
#   release/mukade-plugin-cli             plugins, their sync and plugin projects (Mukade's), with mukade-plugins and
#                            mukade-synthesis, the commands of 0.1.13
# All sit in one folder: they share release/mukade-data (exports, manifests, the chat service).
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$SCRIPT_DIR"

command -v npm >/dev/null || { echo "npm is required (Node.js 24+)"; exit 1; }
command -v cargo >/dev/null || { echo "cargo is required (Rust)"; exit 1; }

echo "[1/4] Frontend dependencies"
npm ci

echo "[2/4] Command lines (mukade, mukade-chat, vago, mukade-plugin-cli; release profile)"
cargo build --release --locked -p mukade --bin mukade --no-default-features
cargo build --release --locked -p mukade-chat -p vago -p mukade-plugin-cli

echo "[3/4] Desktop app (mukade-ui, the UI embedded)"
(cd apps/desktop && npx tauri build --no-bundle --features custom-protocol)

echo "[4/4] Copy to release"
mkdir -p release
# Only the programs are replaced: release/mukade-data, if it is there, is the user's and stays.
for program in mukade mukade-chat vago mukade-plugin-cli muro mukade-plugins mukade-synthesis; do
  cp "target/release/$program" "release/$program"
done
cp target/release/mukade-ui release/mukade-ui
cp docs/desktop.md release/README-desktop.md
cp LICENSE release/LICENSE

printf '\nOK. Ready:\n  %s/release/mukade-ui\n  %s/release/mukade\nData: %s/release/mukade-data (made on first use)\n' \
  "$SCRIPT_DIR" "$SCRIPT_DIR" "$SCRIPT_DIR"
