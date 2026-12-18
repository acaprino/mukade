#!/usr/bin/env sh
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$SCRIPT_DIR"

# The command lines (the workspace's default members: mukade, vago and muro, which runs
# `mukade plugins` and `mukade factory`). The desktop app builds with npm (docs/desktop.md).
cargo build --release --locked
printf '\nBuild done:\n  %s/target/release/mukade\n  %s/target/release/muro\n' "$SCRIPT_DIR" "$SCRIPT_DIR"
