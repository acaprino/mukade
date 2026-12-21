---
adr_id: ADR-0009
version: 1
title: "Seal portable endpoint profiles and keys with a passphrase"
status: Proposed
author: Alfio Caprino
created_from_task: remote-profile-vault
proposed_on: 2026-12-18
proposed_at_sha: d447ce75eecdd7848105dc665f62c4d5f50b4a2d
accepted_on: null
accepted_at_sha: null
scope:
  paths:
    - src/chat/remote/vault.rs
    - src/chat/remote/profile.rs
    - src/chat/remote/prompt.rs
    - src/passphrase.rs
    - src/cli.rs
    - src/bin/mukade.rs
    - crates/mukade-chat/src/main.rs
    - apps/desktop/src-tauri/src/main.rs
  domains: [remote-members, endpoint-storage]
depends_on: [ADR-0007, ADR-0008]
---

# ADR-0009 — Seal portable endpoint profiles and keys with a passphrase

[Proposed](README.md)

## Context

A portable installation can move between computers. Its plaintext `endpoints.json` stores the
name of a key variable. A user who needs to carry the actual credentials can opt into a vault.

## Decision

Store complete profiles and optional keys in `endpoints.vault` alongside the plaintext file.
The [versioned format](../../src/chat/remote/vault.rs) uses NFC-normalized passphrases, Argon2id
(64 MiB, three passes, one lane for production writes) and XChaCha20-Poly1305. Authenticate the
header and draw fresh salt and nonce on each save. Bound parameters on read, require at least
12 characters for new passphrases and refuse writes beyond the private file size limit.

- With no passphrase, use the plain profiles and keep the vault sealed. With a passphrase,
  validate the vault before merging. Fail on a wrong passphrase. A name belongs in only one
  file, so a plain addition also needs access to an existing vault.
- Read keys through hidden input or stdin. A replacement can keep a sealed key only for the same
  protocol and base URL. Removing the last sealed profile removes the vault. Changing the
  passphrase seals the current file again. Older copies retain their original passphrase.
- Remove `MUKADE_VAULT_PASSPHRASE` [at startup](../../src/passphrase.rs). The release dispatcher
  passes it only to the sibling `mukade-chat` for a forwarded command. Keep it out of harness,
  terminal and MCP child environments. The desktop discards it.

## Consequences

Portability depends on a private, permission-preserving local data directory. The passphrase
cannot be recovered from Mukade. Environment exposure before startup and system copies of secret
buffers remain outside the protection of best-effort memory clearing.

See [profile and vault operations](../usage/remote-models.md#keep-profiles-and-keys-in-the-vault).
