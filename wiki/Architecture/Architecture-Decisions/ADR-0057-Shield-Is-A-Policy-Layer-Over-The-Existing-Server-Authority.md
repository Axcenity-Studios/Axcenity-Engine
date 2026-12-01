---
title: "ADR-0057: Shield is a policy layer over the existing server authority"
type: adr
adr: 57
adr_status: Accepted
date: 2026-12-01
supersedes:
superseded_by:
affects: [net, server, player, gameplay, project]
source: [crates/net/src/limits.rs, crates/net/src/ownership.rs, crates/net/src/movement.rs, crates/net/src/game.rs, crates/net/src/identity.rs]
docs: [docs/research/shield.md, docs/architecture/networking.md]
tags: [adr, networking, security]
---

# ADR-0057: Shield is a policy layer over the existing server authority

- **Status:** Accepted (Paul approved the Phase 0 design and its recommendations, Q1 and Q2 included, on 2026-12-01; Phase 0 of `docs/research/shield.md`)
- **Date:** 2026-12-01
- **Affected systems:** networking, the dedicated server, the player and editor Play as hosts, game systems, project settings

## Context and problem

Paul asked for Axcenity Shield, a built-in multiplayer security and anti-cheat subsystem that works for dedicated servers, player-hosted sessions and peer-to-peer games, is configurable per game, explains its detections, keeps client protection non-invasive and needs no hosted service. The engine already has many of the checks (rate budgets, motion checks with strikes, identity proofs, secured connections, message bounds, flags and kicks), but each with its own constants and none with structured evidence, developer configuration or enforcement beyond a kick. Authority is always one server: there is no host-less mode and no host migration ([ADR-0054](ADR-0054-Steam-Is-An-Optional-Platform-Layer-Loaded-At-Run-Time.md), player-hosted plan D1).

## Considered alternatives

| Option | For | Against |
|---|---|---|
| **A policy layer: one `shield` crate of pure logic that the existing checks ask for limits and report to** | No second set of checks; existing behaviour is one profile; testable without the network | The existing checks must be refactored to take their numbers from it |
| A separate anti-cheat pipeline beside `net` | Independent of networking code | Duplicates `limits`, `ownership` and `movement`; two answers for one move |
| Seven crates, one per module of the brief | Matches the brief's names | Seven manifests and hakari entries for a few thousand lines with one dependency; against the workspace's one-crate-per-system convention |
| A host-less peer-to-peer mode with peer cross-checks | No host to trust | A second networking model; every peer trusts every other; can't be made secure without a trusted party |

## Decision

Shield is one new crate, `axcenity-shield`, depending only on `serde` and `serde_json`: policy and profiles, security events and evidence, detection scores, enforcement decisions and a telemetry writer thread. Each host that runs a server owns one `Shield` (no global state). `net`'s budgets, motion checks and flags take their limits from it and report to it; checks are synchronous and deterministic on the frame thread, and everything that writes files or talks to a service goes through a bounded channel to its own thread. The Standard profile is today's behaviour. "Peer-to-peer" means the existing P2P transports with one player as host, and the docs state what a listen server's host can do. Server Scripts reach it through a `ShieldService` game system; nothing a Script can call turns protection below what `shield.json` and the server's command line allow.

## Reasons

- The engine's replication is one-way and its checks already read game state (an Avatar's `WalkSpeed`, server moves), so legitimate mechanics mostly pass already; what's missing is configuration, exceptions and evidence, which is policy.
- A crate with no engine dependencies keeps the dedicated server's no-window rule and can't form a cycle with `net` or `script`.
- One authority per session keeps validation, prediction and saves meaningful in every hosting model.

## Consequences

- `net`'s constants move into the policy; their values stay the Standard profile's, pinned by tests.
- Bans are only as strong as the identity behind them (Steam accounts strong, per-install keys weak); each ban records which.
- A player-hosted game's host can't be checked by anyone; Strict refuses ranked sessions on a listen server instead.
- Revisit if host migration or a host-less mode is ever built, or when the Axcenity website (R19) exists for hosted parts.

## Implementation references

- Plan and audit: `docs/research/shield.md` (phases 0 to 11)
- Existing checks: `crates/net/src/limits.rs`, `ownership.rs`, `movement.rs`, `identity.rs`, `secure.rs`, `game.rs` (`flag`)
