---
adr_id: ADR-0009
version: 1
title: Endpoint profiles and their keys may be sealed in a portable vault opened by a passphrase
status: Proposed
author: Alfio Caprino
scope:
  paths:
    - src/chat/remote/vault.rs
    - src/chat/remote/profile.rs
    - src/passphrase.rs
    - src/cli.rs
    - crates/mukade-chat/src/main.rs
    - src/cli/chat.rs
    - src/ask.rs
    - src/bin/mukade.rs
    - src/chat/remote/prompt.rs
    - apps/desktop/src-tauri/src/main.rs
    - Cargo.toml
  modules:
    - "mukade::chat::remote"
    - "mukade::cli::chat"
  domains:
    - remote-members
    - dependency-policy
governs_symbols:
depends_on:
  - ADR-0007
  - ADR-0008
created_from_task: remote-profile-vault
proposed_on: 2026-12-18
proposed_at_sha: d447ce75eecdd7848105dc665f62c4d5f50b4a2d
accepted_on: null
accepted_at_sha: null
last_verified_sha: null
retired_on: null
retired_reason: null
supersedes:
superseded_by: null
changes:
---

# ADR-0009 — Endpoint profiles and their keys may be sealed in a portable vault opened by a passphrase

<!-- adr-header:start -->
Version 1 · Proposed 2026-12-18 by Alfio Caprino · awaiting acceptance
<!-- adr-header:end -->

## Context

A profile in `endpoints.json` names the environment variable that holds its key, never the key.
Pre-configuring a set of remote profiles therefore means setting one variable per provider on
every computer. Mukade is portable by default: its data folder travels beside the executable to
another computer. The owner asked for profiles pre-configured in encrypted files inside Mukade,
portable with it (2026-12-18), and chose a passphrase to open them.

## Decision

Add `<data dir>/endpoints.vault`, beside `endpoints.json`. It holds whole profiles and, for each,
an optional key. The file is JSON: a header (`mukade.endpoints-vault/1`, Argon2id with its
memory, passes, lanes and salt, XChaCha20-Poly1305 and a nonce) and the sealed profiles. The
passphrase in `MUKADE_VAULT_PASSPHRASE` is stretched with Argon2id (64 MiB, 3 passes, 1 lane)
into the key that seals the profiles; the header is the associated data. The passphrase is
stretched in Unicode composed form (NFC), so that the same passphrase typed on macOS, Windows or
Linux opens the same vault. Every save draws a new salt and nonce. Nothing is bound to a computer or an account, so the file opens wherever the
passphrase is given. An open accepts only bounded Argon2id parameters, and a save that would pass
the 64 KiB read limit of the data folder's files is refused, the old file kept.

`mukade endpoints add --vault [--key-stdin]` writes a profile into the vault, the key typed in a
terminal that does not show it (the echo is turned off with termios or the console mode, no
dependency) or read from a pipe or a file. A `--replace` without a new key keeps
the sealed one only for the same protocol and base URL. With the passphrase set,
`Endpoints::load` merges the vault's profiles with `endpoints.json`'s, so every command that
takes a profile sees them, and a wrong passphrase stops them all. A name lives in one file only:
an add refuses a name the other file holds, and a plain add needs the passphrase while a vault
exists. Without the passphrase the vault stays sealed and the plain profiles work as before.
Removing the last vault profile deletes the file. `mukade endpoints passphrase` seals the vault
again under a new passphrase of at least 12 characters, typed twice without showing it or piped
as one line; a copy made before keeps the old one. `endpoints.json` never takes a key, and a key
is never printed or serialized with a profile. A change opens the vault leniently, as
`endpoints.json` is for a change, so that a profile that no longer checks can be replaced or
removed.

`mukade` and `mukade-chat` read the passphrase and take it out of their environment first thing
in `main` (`mukade::passphrase`), in every build. The release `mukade`, built without `remote`,
hands it only to the `mukade-chat` it forwards a command to. No harness, MCP server, chat service
or other program they start inherits it; a stdio MCP server is denied it again for a library
caller. The desktop window, which opens no vault, takes it out of its environment too. Keys, the
passphrase, the derived key and the opened profiles are held in buffers wiped when dropped
(`zeroize`).

Two exactly pinned RustCrypto crates, `argon2` and `chacha20poly1305`, enter under the `remote`
feature with `getrandom` 0.4.3 (rust-random's, already in the lockfile), `zeroize` 1.9.2 (already
their dependency) and `unicode-normalization` 0.1.26. Debug builds optimize
`argon2` and `blake2`, so that tests open a vault in milliseconds.

## Consequences

A vault copied onto another computer opens there with the same passphrase, and a lost passphrase
loses the keys in it. Like the rest of the data folder, it opens only from a private folder on a
local disk with file permissions, owned by the account that runs Mukade: a USB stick formatted
FAT32 or exFAT is a way to carry it, not a place to use it. Its strength is the passphrase's: a
vault takes at least 12 characters. A process that sets the passphrase in its environment
exposes it to what can read that environment before Mukade takes it out, such as the shell that
set it. Wiping is best effort: a copy the operating system, the terminal or a serializer makes is
out of its reach. Ctrl-C while a hidden prompt waits can leave the terminal's echo off in a shell
without line editing (`stty echo` brings it back). Older binaries ignore the vault; a vault
written by a newer Mukade with profile fields an older one does not know does not open there.
