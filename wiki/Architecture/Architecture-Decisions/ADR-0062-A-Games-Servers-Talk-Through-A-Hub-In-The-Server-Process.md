---
title: "ADR-0062: A game's servers talk through a hub in the server process"
type: adr
adr: 62
adr_status: Accepted
date: 2026-12-06
supersedes:
superseded_by:
affects: [hub, script, server]
source: [crates/hub/src/lib.rs, crates/hub/src/tcp.rs, crates/script/src/hub_service.rs, crates/server/src/template.rs, crates/server/src/main.rs]
docs: [docs/architecture/hub.md, docs/architecture/database.md]
tags: [adr, multiplayer, servers]
---

# ADR-0062: A game's servers talk through a hub in the server process

- **Status:** Accepted (Paul chose "Start Tier 1 and 2 as proposed" for the Roblox parity order on 2026-12-06; RP-03 proposed cross-server messages, presence and a shared memory store "served by the server's own hub process (no cloud needed)")
- **Date:** 2026-12-06
- **Affected systems:** hub (new), script, server

## Context and problem

A game with several servers (a multi-room server, a Pterodactyl fleet) has no way for one server to tell the others anything: a global announcement, a player-finder ("which server is my friend on?"), a match's open seats, a ban everywhere at once (Roblox parity RP-03). `DatabaseService` (ADR-0061) lasts but isn't a channel: polling it for news is slow and hammers the file. Self-hosted games shouldn't need a cloud service.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| Poll `DatabaseService` | Nothing new | Seconds of delay, a write per message, nothing leaves when a server dies |
| A separate hub program | Clean split | One more thing to install and keep running on every panel |
| A message broker (Redis, NATS) | Proven, fast | A service to run; a new dependency and protocol for one feature |
| A hub inside `axcenity-server` | Rooms share it with no setup; one flag makes it serve other servers; no new dependencies (std TCP, `serde_json`) | The server running it is the one place it lives; no encryption on the wire |

## Decision

A new `hub` crate with no engine dependencies: `Hub` (topics, presence with its setter and expiry, a publish budget per server) joined in-process by each room (`Hub::connect`) and, with `--hub`, over TCP (`Hub::listen`; JSON lines after a shared secret of at least 12 characters, compared in constant time). Other servers join with `--hub-join`; `HubClient` reconnects by itself, subscribing again and setting its own presence again. Presence is mirrored to every server, so reads never wait; messages are fire and forget. Scripts reach it as `HubService` (own names: `Publish`, `Subscribe`, `SetPresence`, `RemovePresence`, `GetPresence`, `GetAllPresence`, `PresenceChanged`), Scripts only.

## Consequences

- A multi-room server's rooms talk to each other with no flags; servers on several computers need one `--hub` server reachable from the others on a private network or tunnel (the wire isn't encrypted; the secret only proves membership).
- If the server running the hub stops, the others lose messages and presence until it's back (each keeps trying every 2 s). A hub that moves to another server is later work.
- The memory store (RP-03b: `GetSortedMap`, `GetQueue`) lives in the same hub, in memory only: it's gone when the hub's server stops, which is why lasting data stays in `DatabaseService`. Its calls are the one place servers wait on the hub (request IDs answered by `Event::Reply`; a lost connection is `Event::Lost`). `DatabaseService` over the hub for servers on several computers can follow behind `store::Backend`.

## Implementation references

- `crates/hub/src/lib.rs`, `tcp.rs`, `memory.rs`, `tests.rs`, `memory_tests.rs`
- `crates/script/src/hub_service.rs`, `hub_service_tests.rs`, `hub_memory.rs`, `hub_memory_tests.rs`
- `crates/server/src/template.rs` (`HubLink`), `crates/server/src/main.rs` (`--hub`, `--hub-join`, `--hub-secret`, `--hub-name`, `AXC_HUB_*`), `packaging/server/egg-axcenity-server.json`
