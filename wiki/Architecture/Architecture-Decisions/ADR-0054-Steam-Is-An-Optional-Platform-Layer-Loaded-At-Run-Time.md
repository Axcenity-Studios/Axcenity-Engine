---
title: "ADR-0054: Steam is an optional platform layer loaded at run time, and a transport for player-hosted games"
type: adr
adr: 54
adr_status: Accepted
date: 2026-11-30
supersedes:
superseded_by:
affects: [net, player, steam]
source: [crates/net/src/transport.rs]
docs: [docs/research/player-hosted-multiplayer.md, docs/architecture/networking.md]
tags: [adr, networking, steam, platform]
---

# ADR-0054: Steam is an optional platform layer loaded at run time, and a transport for player-hosted games

- **Status:** Accepted (Paul asked on 2026-11-30 for player-hosted games that work well with Steam; the design is D2 and D3 of `docs/research/player-hosted-multiplayer.md` and can be changed by him)
- **Date:** 2026-11-30
- **Affected systems:** the network transport, the player, `NetworkService`, Build Game

## Context and problem

Player-hosted games are already the engine's model: single-player, Play and `--host` are listen servers ([ADR-0010](ADR-0010-Listen-Server-Replicas-And-Network-IDs.md)), secured and reachable through port mapping, hole punching and a self-hostable relay ([ADR-0026](ADR-0026-Secure-Game-Connections-And-Relay.md)). A Steam game expects more: the player's Steam account as their identity, lobbies, invites, "Join Game" from the friends list, and Valve's relay network (Steam Datagram Relay) so that no player opens a port and no developer runs a relay. The Steamworks API is Valve's C++ library under Valve's SDK agreement, not an open-source license, which developers download and ship with their Steam games. Axcenity's player is one binary that every game uses.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| Load Valve's library at run time with a small hand-written binding of the flat C functions used | One player binary; games without Steam unchanged; no Valve file in Axcenity's repository or releases | Axcenity owns ~40 signatures and a few struct layouts, checked against the SDK headers by a test |
| The `steamworks` crate, linked at build time | Mature and typed | A Windows executable linked to `steam_api64.dll` won't start without it, so every game needs it or a second player binary behind a feature; Valve's SDK and binaries enter the dependency tree and releases |
| `renet_steam` | renet's own Steam transport | Built on the `steamworks` crate, same costs; tied to renet's releases |
| Host-less peer-to-peer mesh | No host to lose | Every device trusts every other, so server validation and prediction stop working; lockstep would need cross-machine determinism (ruled out by policy) |

## Decision

Steam is an optional platform layer in a new crate, `axcenity-steam`, which loads the developer's copy of Valve's library at run time (`libloading`) when the project names a Steam App ID, and otherwise isn't touched. Under Steam, a player-hosted game's connections are renet over Steam Networking Sockets peer-to-peer (direct or through Steam Datagram Relay), found through Steam lobbies, with the host taking each player's `UserId` from the Steam account on the connection.

## Reasons

- The listen server stays the one authority, so MP3's validation, MP6a's prediction, Scripts and saves work the same over Steam.
- renet is transport-agnostic, so only `transport.rs` gains a link; replication, motion budgets and the handshake don't change.
- Steam encrypts and authenticates its connections and names the account on each, which is stronger than the install id a device states in `Hello`.
- Loading at run time keeps the engine free of Valve's binaries and keeps games that don't use Steam exactly as they are.

## Consequences

- The binding must follow Valve's flat interface versions; a library without them is refused with why, and moving to a newer SDK means checking the layouts again (the test does it when the SDK headers are present).
- The token port, port mapping and relay aren't used on Steam; a game hosted under Steam listens on Steam only unless `steam.also_direct` is set.
- Real Steam can't run in the cloud: a fake backend tests the logic there, and hand checks need two Steam accounts on two computers.
- Revisit if Axcenity ships its own platform layer for other stores (the same seam would take it), or if Valve's licence or the steamworks crate changes so that linking costs nothing.

## Implementation references

- Plan: `docs/research/player-hosted-multiplayer.md` phases SH2 (the crate), SH3 (the transport), SH4 (lobbies and invites), SH5 (Project Settings and Build Game), all built
