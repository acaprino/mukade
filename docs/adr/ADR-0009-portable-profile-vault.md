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
    - src/cli/chat.rs
    - src/ask.rs
    - src/bin/mukade.rs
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
every computer. Mukade is portable by default: its data folder travels beside the executable,
on another computer or a USB stick. The owner asked for profiles pre-configured in encrypted
files inside Mukade, portable with it (2026-12-18), and chose a passphrase to open them.

## Decision

Add `<data dir>/endpoints.vault`, beside `endpoints.json`. It holds whole profiles and, for each,
an optional key. The file is JSON: a header (`mukade.endpoints-vault/1`, Argon2id with its
memory, passes, lanes and salt, XChaCha20-Poly1305 and a nonce) and the sealed profiles. The
passphrase in `MUKADE_VAULT_PASSPHRASE` is stretched with Argon2id (64 MiB, 3 passes, 1 lane)
into the key that seals the profiles; the header is the associated data. Every save draws a new
salt and nonce. Nothing is bound to a computer or an account, so the file opens wherever the
passphrase is given.

`mukade endpoints add --vault [--key-stdin]` writes a profile into the vault, the key read from
standard input. With the passphrase set, `Endpoints::load` merges the vault's profiles with
`endpoints.json`'s, so every command that takes `--endpoint` sees them. A name lives in one file
only. Without the passphrase the vault stays sealed and the plain profiles work as before.
`endpoints.json` never takes a key, and a key is never printed or serialized with a profile.

`mukade` reads the passphrase and takes it out of its own environment first thing in `main`, so
no harness, MCP server or other program it starts inherits it.

Three exactly pinned RustCrypto crates enter under the `remote` feature: `argon2`,
`chacha20poly1305` and `getrandom` (already in the lockfile).

## Consequences

A vault copied with the portable folder opens on any computer with the same passphrase, and a
lost passphrase loses the keys in it. Its strength is the passphrase's: a new vault takes at
least 12 characters. A process that sets the passphrase in its environment exposes it to what
can read that environment. Changing the passphrase, and a prompt that reads it from the terminal,
are not part of this decision. Older binaries ignore the vault.
