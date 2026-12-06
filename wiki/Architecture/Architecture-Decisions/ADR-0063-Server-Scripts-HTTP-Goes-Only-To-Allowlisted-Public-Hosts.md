---
title: "ADR-0063: Server Scripts' HTTP goes only to allowlisted, public hosts"
type: adr
adr: 63
adr_status: Accepted
date: 2026-12-06
supersedes:
superseded_by:
affects: [fetch, script, server, net, shield, project, editor]
source: [crates/fetch/src/lib.rs, crates/fetch/src/fetcher.rs, crates/fetch/src/address.rs, crates/script/src/http_out.rs, crates/server/src/http_out.rs, crates/net/src/game/enforcement.rs]
docs: [docs/architecture/http.md, docs/architecture/shield.md]
tags: [adr, security, multiplayer, scripting]
---

# ADR-0063: Server Scripts' HTTP goes only to allowlisted, public hosts

- **Status:** Accepted. Paul chose "Start Tier 1 and 2 as proposed" for the Roblox parity order on 2026-12-06. RP-05 proposed "server-only HTTP requests with a project allowlist, timeouts and size caps (Shield logs them)", with a security review before merge.
- **Date:** 2026-12-06
- **Affected systems:** fetch (new), script, server, net, shield, project, editor

## Context and problem

Self-hosted games need webhooks and their own back ends (RP-05). An HTTP request from a game server is a server-side request forgery path: it can reach the panel, the LAN, or a cloud metadata service. It is also a way to send data out. Roblox lets any server request any public URL. Axcenity servers run on the developer's own machines and networks, so the default has to be stricter.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| Any public URL (as Roblox) | Nothing to configure | Data can go anywhere; a compromised or malicious script is unconstrained |
| Allowlist by URL prefix | Fine-grained | Easy to get wrong (encoding, path tricks); hosts are what the network sees |
| **Allowlist by host, public addresses only after DNS, private only by listed IP** | Matches what can be enforced at the connection; a name can never reach the LAN | Developers list each host; a LAN service is listed by IP |
| HTTP in the script runtime (every host) | Works in the editor's Play | The player would link an HTTP client and make requests from players' devices |

## Decision

- **A new `fetch` crate** (`ureq`, no engine dependencies) holds the checks:
  - `Rules` parses `multiplayer.http_allow` and checks method, URL, host and port, headers and body.
  - `GuardedResolver` refuses private addresses after DNS. The connection uses only the addresses it checked.
  - Caps: 10 s, 1 MB out, 4 MB in, 16 in flight, 500 a minute.
  - No proxy, and no redirects followed.
  - `Fetcher` runs the requests on worker threads.
- **The script runtime knows only an `HttpBackend` trait**. Only the dedicated server provides one. The player, the editor's Play and ClientScripts can't make requests.
- **Every request is Shield evidence**, made or refused (`shield.script.http`), with the URL's query cut.
- **Scripts call** `HttpService:Request`, `Get` and `Post`. These are own names, without Roblox's `Async` suffix.

## Consequences

- Webhooks and back ends work from a dedicated server once their host is listed. Paths and redirects within an allowed host are the developer's responsibility.
- Playtesting HTTP needs a local dedicated server (`axcenity-server <project>`), not the editor's Play. A backend in the editor's Play, with the same `fetch` checks, can be added later.
- The player stays free of an HTTP client.

## Implementation references

- `crates/fetch/src/lib.rs`, `address.rs`, `fetcher.rs`, `tests.rs`
- `crates/script/src/http_out.rs`, `http_out_tests.rs`, `http.rs`, `sides.rs`
- `crates/server/src/http_out.rs`, `template.rs`, `main.rs`, `tests/http_requests.rs`
- `crates/net/src/game/enforcement.rs` (`record_script_http`), `crates/shield/src/lib.rs`, `catalogue.rs`
- `crates/project/src/lib.rs` (`Multiplayer::http_allow`), `crates/editor/src/app/settings/multiplayer.rs`
