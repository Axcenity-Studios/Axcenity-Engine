---
title: "ADR-0061: Lasting game data goes behind a store seam, with SQLite first"
type: adr
adr: 61
adr_status: Accepted
date: 2026-12-06
supersedes:
superseded_by:
affects: [store, script, server]
source: [crates/store/src/lib.rs, crates/store/src/sqlite.rs, crates/store/src/worker.rs, crates/script/src/database.rs, crates/server/src/main.rs]
docs: [docs/architecture/database.md, docs/architecture/saves.md]
tags: [adr, persistence, multiplayer]
---

# ADR-0061: Lasting game data goes behind a store seam, with SQLite first

- **Status:** Accepted (Paul chose "Start Tier 1 and 2 as proposed" for the Roblox parity order on 2026-12-06; RP-02 proposed "a DataStore-style API ... SQLite by default and an optional Postgres or HTTP back end")
- **Date:** 2026-12-06
- **Affected systems:** store (new), script, server

## Context and problem

SaveService keeps one server's player files: scalar values, no tables, no atomic update, no session lock, nothing shared between servers, no ordered data (engineering audit EA07-15, Roblox parity RP-02). A self-hosted game with several servers (rooms, a Pterodactyl fleet) needs profiles that two servers can't overwrite, session locks, history and leaderboards, without a hosted service.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| Extend SaveService's JSON files | No new crate | No transactions between processes; every feature (versions, locks, rankings) rebuilt by hand |
| SQLite behind a `Backend` trait | One file, transactions across processes on one computer, readable with any SQLite tool, bundled (no system library), works on every target | Not across computers on its own |
| Postgres or an HTTP service first | Across computers | A service to run before a single-player game can keep anything |

## Decision

A new `store` crate with no engine dependencies: `Backend` (records with versions and a short history, leases, rankings), `Sqlite` as the default (WAL, one `BEGIN IMMEDIATE` transaction per call) and `Worker` (a thread per store; `submit`/`poll`). Scripts reach it as `DatabaseService` (own names: `GetStore`, `GetRanking`; `Get`, `Set`, `Update`, `Increment`, `Remove`, `GetVersions`, `Lock`, `Unlock`; `GetTop`), Scripts only, each call pausing the script. `Update` writes naming the version it read and goes round again on a conflict, so no update is lost. The file is `store.sqlite3` in the save folder unless the server's `--store` names one to share.

## Consequences

- Servers on one computer share data now; servers on several computers need a networked backend (Postgres, or the server hub of RP-03) behind the same trait, which scripts won't notice.
- `script` (and so the player and server) links SQLite (bundled `rusqlite`, already in the workspace for the toolbox).
- Values are JSON: no Instances or Vector3s in a store (as Roblox's data stores).
- SaveService is unchanged; moving its player files onto the store is a later step (AE-11.2).

## Implementation references

- `crates/store/src/lib.rs`, `sqlite.rs`, `worker.rs`, `tests.rs`
- `crates/script/src/database.rs`, `database_tests.rs`
- `crates/server/src/main.rs` (`--store`, `AXC_STORE_PATH`), `crates/server/src/template.rs`
