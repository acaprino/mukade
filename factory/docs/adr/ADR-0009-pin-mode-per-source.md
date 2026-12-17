---
adr_id: ADR-0009
version: 1
title: Pin mode per source (release, head, static)
status: Proposed
author: Alfio Caprino
scope:
  paths:
    - muro/sources.py
    - sources.json
  modules: []
  domains:
    - factory
    - release
governs_symbols: []
depends_on: []
created_from_task: pin-mode-per-source
proposed_on: 2026-11-10
proposed_at_sha: 2e0fa680e6efd66d29d2d088294d39baf7fcc761
accepted_on: null
accepted_at_sha: null
last_verified_sha: null
retired_on: null
retired_reason: null
supersedes: []
superseded_by: null
changes: []
---

# ADR-0009: Pin mode per source (release, head, static)

<!-- adr-header:start -->
Version 1 · Proposed 2026-11-10 by Alfio Caprino
<!-- adr-header:end -->

## Context and Problem Statement

Until now the gate required every pinned commit to equal the upstream HEAD.
GenOffice commits many times a day, so `--check-sources` and `--build` broke
within hours of each re-pin, and each re-pin pulled in whatever commit happened
to be on top.

Owner decisions of 2026-11-10: "solo release pubblicate", "no HEAD di commit a
caso", and, for the upstreams that publish no release, "ogni intake ha una
modalità, o release o head commit, o static version", and `head` for the four
upstreams without a release. The modes and their assignment are the owner's;
the field names and the checks are implementation choices, and this text is not
separately approved.

## Decision Drivers

- A source must not change because an upstream pushed an unrelated commit.
- What a pin means must be visible in the manifest, not inferred.
- The exact commit stays the unit that is verified, licensed and packaged.

## Decision

Every source declares `pin`, one of:

- `release`: the commit is the one a published tag points to. The entry also
  carries `release`, the tag name. The gate asks the remote for that tag, peels
  an annotated tag, and fails unless it resolves to `commit`.
- `head`: the commit equals the upstream HEAD, as before. For a source that is
  deliberately followed commit by commit.
- `static`: the commit is a reviewed snapshot that follows nothing. The gate
  only requires that the commit exists and can be fetched.

`pin` is mandatory and never defaulted. `release` is required with
`pin: release` and refused with the other modes. `commit` remains a full SHA in
every mode; a tag never replaces it, so a tag moved upstream fails the check
instead of changing the package.

An upstream that publishes releases is pinned in `release` mode. An upstream
with no release or tag is pinned in `head` mode. `static` is available for a
source the owner wants frozen; no source uses it today.

## Verified Interview Examples

- **EX-001** (release): tag `v1.0.0` on the first commit, HEAD one commit later,
  entry pinned to the first commit with `release: v1.0.0`. Expected: accepted.
- **EX-002** (wrong commit): same tag, entry pinned to HEAD. Expected: "is not
  release v1.0.0".
- **EX-003** (unknown tag): `release: v9.9.9`. Expected: "release v9.9.9 not
  found".
- **EX-004** (head moved): `pin: head` on the first commit. Expected: does not
  match HEAD.
- **EX-005** (static): `pin: static` on the first commit. Expected: accepted.
- **EX-006** (undeclared): no `pin`. Expected: "pin must be one of release,
  head, static".

## Rejected Alternatives

- **RA-001**: keep HEAD for everything and re-pin often. Rejected by the owner.
- **RA-002**: remove the upstreams that publish no release. Not chosen: the
  owner asked for a mode per intake instead.
- **RA-003**: require the newest release. Rejected: a new upstream release would
  break the build again; adopting it is a reviewed re-pin.
- **RA-004**: ask the hosting service whether the tag is a published release.
  Rejected: the gate stays standard-library Git and host-neutral. Git proves the
  tag and its commit; that the tag is a published, non-draft release is checked
  at intake and written in the verification record.

## Enforceable Invariants

- **INV-001**: a source without a valid `pin` fails the check.
- **INV-002**: in `release` mode the remote tag must resolve to the pinned
  commit; a missing, malformed or moved tag fails closed.
- **INV-003**: in `head` mode the pinned commit must equal the upstream HEAD.
- **INV-004**: in every mode the pinned commit must exist and license,
  selection and packaging are read from it.

## Consequences

`--check-sources` and `--build` no longer fail because a release-pinned
upstream moved. They still fail when one of the four `head` sources moves,
until its diff is reviewed and it is re-pinned. Nothing tells the owner that a newer release
exists: updating is a deliberate re-pin with a reviewed diff. A `static` source
can fall arbitrarily far behind. Supersedes the sentence of ADR-0006 that the
pinned commit must equal the remote HEAD.

Moving to releases took two sources back to older content: GenOffice from an
unreleased commit to `v0.12.852` (skill 2.68.0) and UI UX Pro Max to `v2.15.0`,
80 commits behind the commit reviewed on 2026-11-09. See the verification
record of 2026-11-10.

## Confirmation

Run `python -m pytest -q tests/test_pin_modes.py` and
`python muro_build.py --check-sources`.

## Amendment of 2026-12-04: an upstream without releases is held, not followed

On 2026-12-04 the release of two packages built with Muro stopped at the gate because a source that follows its
upstream's head had a new upstream commit: one package at two sources, the other at one, whose selected files had not
changed at all. Six packages hold 34 sources: 19 pinned to a release, 3 held at a commit and 12 that followed a head.
Of the 12, 11 come from 10 repositories that publish no release or tag; in the thirty days before, three of those
repositories had 179, 178 and 39 commits and the other seven from 0 to 3. The twelfth has releases, but its newest is
132 commits behind the commit the package was harmonized on and lacks a script the package runs.

Owner, 2026-12-04: "io farei non il pin sulle head, ma sulle release più recenti, se ci sono sistemi di release per
tutti"; asked what to do where there is none, "Static tutte e 12"; then "Lo metterei anche come best practice in
muro, in generale questo." The rule is the owner's; its wording here and the option below are implementation choices,
not separately approved.

1. **An upstream that publishes releases is pinned to one**, the newest non-draft, non-prerelease tag. Unchanged.
2. **An upstream with no release or tag is held**: `pin: static` at the commit the intake read. It moves by the
   re-pin procedure of AGENTS.md when the owner asks, not when the upstream pushes.
3. **So is an upstream whose newest release lacks what the package uses.** The capability's `## Sources` line says
   why the source is not on that release; it goes back to `pin: release` when a release holds those files.
4. **`head` is for a source the owner asks to follow commit by commit**, knowing that each upstream commit stops
   `--check-sources`, `--build` and the release of a store until the pin is moved, also when no selected file changed.

This replaces the sentence of the Decision that an upstream with no release or tag is pinned in `head` mode, and the
one that no source uses `static`. The three modes, their checks and the invariants are unchanged.

`muro init`, `muro absorb` and the `init_package` tool take `--static` (`static`): the commit that is the upstream
HEAD now, written with `pin: static`. Without a release tag and without an option they still refuse, and the refusal
names `--static` first. More than one of `--release`, `--static` and `--head` is refused; before, `--head` silently
won over `--release`. The contract the desktop gives its agent says the same in one clause.

Cost per task: none at run time, since the pin mode is read only when a package is checked and built. A build asks
the remote one question less for a held source (that the commit exists, not where the head is).

Holding gave up two things: `muro baseline` reported a held source as `frozen` and said nothing of its upstream, and
`muro repin` and the desktop's Move pin refused a held source, so its update was a whole change run. The owner was
told and asked whether to close both ("Ok", the same day):

5. **`muro baseline` says where the upstream of a held source is.** The row stays `frozen` and the exit code stays
   `0`: a held source is never behind. The note says whether the upstream is still at the held commit; when it is
   not, `upstream` names its HEAD and the JSON row carries `upstream_commit`, the whole commit. An upstream that
   cannot be read leaves the row as it was. It does not count the commits between the two: that needs the history,
   which this command never downloads.
6. **A held source moves to a commit that is named**, by the same comparison as any other pin (ADR-0040): `muro
   repin <id> --to <full commit>` moves it with no AI when every selected file, the license and the NOTICE are byte
   for byte the same and no unread file appeared, and says why otherwise. With no commit named it stays: nothing,
   in the factory or in the desktop, moves a held source by itself. In the desktop, Move pin is on for a frozen
   input, its field cannot be left empty, and Check for updates fills it with the latest commit of the upstream for
   the person to accept or replace; a move that is not mechanical is the AI run of the re-pin procedure, as for any
   input.

Cost of these two: one `git ls-remote` for each held source in each `baseline` report, where there was none (the
desktop asks for a report when the Move pin dialog opens and before a change run). Nothing at run time of a plugin.

Results and what was not run: `docs/verification/2026-12-04-sources-held-not-followed.md`.
