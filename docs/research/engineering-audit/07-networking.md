# 07: Multiplayer, networking and online services

Agent 07, engineering audit of 2026-12-01, `main` at 6044416. Read-only. No cargo builds. Line numbers are relative to the repo root.

Scope: `crates/net` (game.rs and its modules), `server` (with `axcenity-bots`), `relay`, `steam`, `collab`, `collab-server`, `teamwork`, `save` (multiplayer persistence) and `usage`, plus the networking architecture doc, MP0–MP7, SH0–SH5 (ADR-0054), R19 O1–O9, the Collaborate/Team Create docs and teamwork.md.

Related prior work, checked so this file doesn't repeat it: the audit at `8f4c2420` (`docs/engineering/audit/TECHNICAL_DEBT_REGISTER.md`, SEC-/BUG-/PERF- IDs) and its plan (`docs/engineering/remediation/REMEDIATION_PLAN.md`, REM-/REC- IDs). I re-checked each networking item from that audit against 6044416 and give its current state below. Many are still open, one is partly fixed, and one is mostly stale.

## Summary

**Verdict.** For a free engine, the netcode architecture is unusually complete and well reasoned. Many cheat-resistance and validation checks are real code with tests: server authority, diff replication driven by `revised_since`, per-player motion budgets with priority by distance, distance streaming, MP6a prediction with reconciliation, lag compensation, replays, MP3 budgets, flags and kicks, encryption by default (netcode connect tokens issued over a TLS 1.3 token port), a self-hostable relay with hole punching, UPnP/PCP/NAT-PMP port mapping, and optional Steam loaded at run time. The core weakness is that none of it has run between two real computers yet. Everything was proven in-process, on one container's loopback, or across network namespaces on one Linux kernel, and Steam only against a fake backend. Collaborate is the one networked system that has run on two real machines (LAN/Tailscale, same home network).

**Strongest parts.** Server authority with stated trust boundaries (`docs/architecture/networking.md:117`). Per-kind message budgets that Roblox lacks (`crates/net/src/limits.rs`). Secure by default, with TOFU and pinned join links. A fully self-hostable stack (`axcenity-server`, `axcenity-relay`, `axcenity-collab`) with no proprietary service required, and Steam as an optional layer (ADR-0054). Real-process operational tests: kill -9 and restart, churn, floods, cheat bots (`crates/server/tests/operations.rs`). A NAT lab (`scripts/nat-lab.sh`).

**Top 3 problems.**
1. **Player identity is self-asserted (EA07-1, P0).** `UserId` comes from the client's `Hello`. It is replicated to every player, keys server saves and authorizes `ConsoleService`. Anyone can therefore take over another player's saved data or admin console. With `steam.also_direct`, a UDP player can even claim a Steam player's account ID.
2. **Silent data loss in multiplayer persistence (EA07-2, EA07-3, P0/P1).** A non-finite number in player data makes that player's file unreadable. The next read silently resets it to empty, and the next write overwrites it. Separately, two servers of one game on one machine write the same `players/<UserId>.json`, because `--data` moves only the certificate.
3. **Nothing has been validated across real networks (EA07-10, P1), and self-hosting is not shippable (EA07-12, EA07-13, P1).** The server, relay and collab server are not in releases. The server has no SIGTERM handling, health check or structured logs. Network emulation works only on the loopback, so real-process tests ran at about 0 ms latency.

## Inventory

| Subsystem | Status | Key files | Note |
|---|---|---|---|
| Transport (renet 2 + netcode over UDP, loopback, Steam link) | 1 | `crates/net/src/transport.rs:65-85`, `:352`, `:777` | Reliable-ordered and unreliable channels, 5 MiB each, 60 KB per tick. IPv4 only (`networking.md:21`). |
| Encryption and server identity (MP4) | 2 | `crates/net/src/secure.rs`, `transport.rs:706-735, 802-844` | netcode ChaCha20-Poly1305 via connect tokens; TLS 1.3 token port; self-signed certificate with TOFU or pinned link. Downgrade and brute-force gaps (EA07-6). |
| Join handshake | 2 | `crates/net/src/handshake.rs:300-385`, `session.rs:216-410` | Good refusal wording. Hello fields have no bounds (EA07-7). |
| Player identity (UserId) | 3 | `session.rs:365-373`, `crates/save/src/identity.rs` | Self-asserted except on Steam (EA07-1). |
| Replication (snapshot + diff, `revised_since`) | 1 | `crates/net/src/replicate.rs`, `game.rs:1462-1535` | Exact-equivalence tests against a full comparison (PI-12). Snapshot is one reliable message (EA07-14). |
| Motion (quantized, budgeted, prioritized) and smoothing | 1 | `crates/net/src/motion.rs` | 24 KB/s per player budget; fixed 0.1 s interpolation delay. |
| Interest management | 2 | `crates/net/src/streaming.rs`, `docs/architecture/streaming.md` | Distance streaming with Atomic/Persistent models (Roblox parity). No per-player visibility filter (EA07-21). |
| Authority: client-moved characters with server checks (Phase 66, MP3b) | 2 | `crates/net/src/ownership.rs`, `movement.rs` | Speed, wall, flight and strikes. Seat claims unchecked (EA07-4). |
| Client prediction + server reconciliation (MP6a) | 4 | `crates/net/src/predict.rs`, `predict_tests.rs` | Characters only, opt-in (`CharacterAuthority = "Server"`). Measured only on one machine. MP6b/6c planned (EA07-20). |
| Lag compensation, replays (Phase 81) | 1 | `crates/script/src/lag.rs`, `crates/net/src/replay.rs` | Raycast only. Hand check open. |
| RemoteEvents/RemoteFunctions | 3 | `crates/script/src/remote.rs:148-163, 488-500` | Budgeted per player, but the unanswered-invoke queue is unbounded and `InvokeClient` has no timeout (EA07-5). |
| Validation: budgets, flags, kicks (MP3) | 1 | `crates/net/src/limits.rs`, `session.rs:242-310` | Tested with flood and cheat bots over UDP. |
| Dedicated server | 2 | `crates/server/src/main.rs` | Headless, tick rates, `--stats` JSON. No signal handling, health check or admin console (EA07-12). Not shipped (EA07-13). |
| Listen server / player hosting (SH1) | 1 | `game.rs:706-848`, `docs/research/player-hosted-multiplayer.md` | `GetJoinInfo`, relay in project. |
| LAN discovery | 3 | `crates/net/src/discovery.rs:55-90`, `game.rs:762` | Always on, answers any source (EA07-9). Two-computer check unticked. |
| Relay + hole punching (MP5a) | 3 | `crates/relay/src/lib.rs`, `crates/net/src/relayed.rs` | Works in the NAT lab. Concurrency and abuse issues (EA07-8). Protocol unversioned (EA07-17). |
| Port mapping (MP5b) | 4 | `crates/net/src/port_map/` | Fake routers and miniupnpd in namespaces only. Paul's router has no UPnP. |
| Steam (SH2–SH5) | 4 | `crates/steam/src/{ffi,real,fake}.rs`, `crates/net/src/game/steam_lobby.rs` | Fake backend only. Real SDK never loaded (EA07-11). |
| Persistence (SaveService player data on servers) | 3 | `crates/save/src/lib.rs:186-270, 488-497` | Local JSON per server, flushed every 1 s, atomic rename. Data-loss paths (EA07-2, EA07-3). No cross-server store (EA07-15). |
| Reconnect / rejoin (MP2) | 4 | `game.rs` (`Rejoining`), `rejoin_tests.rs` | kill -9 tested on one machine. Pulled cable and sleep/wake never tested for games. |
| Network diagnostics | 2 | `editor/src/play/multi.rs`, `transport.rs:478-484`, `server/src/stats.rs`, `server/src/bots/` | Profiler Network section, Play emulation. Emulation is loopback-only (EA07-10). |
| Server observability | 2 | `crates/server/src/stats.rs`, `main.rs:710-714` | Good `--stats` JSON lines (PI-1b). Logs are untimestamped free text. |
| Session management / matchmaking | 6 | — | Join links, codes, Steam lobbies and LAN only. Public matchmaking deliberately deferred (MP §4). |
| Collaborate (collab, collab-server) | 2 | `crates/collab/`, `crates/collab-server/` | Most hardened subsystem (C10 budgets, fuzz tests, two-machine runs). Path traversal from a malicious host is still open (EA07-16). |
| Teamwork board | 1 | `crates/teamwork/` | Plain files carried by Collaborate/Git. No network code. |
| `usage` | 1 | `crates/usage/` | Editor Profiler sampler. Not server telemetry; the server uses `memory-stats` and `/proc` instead. |
| Online services (R19 O1–O9) | 5 | `docs/research/online-services.md` | Design only. O1/O2 need no website. |
| `game.rs` / `Network` structure | 3 | `crates/net/src/game.rs:113-238` | 2,416 lines, about 45 fields (EA07-19). |

## Findings

### EA07-1: Player identity is self-asserted, so saves and the admin console can be taken over
- **Status:** 3
- **Evidence:**
  - `crates/net/src/session.rs:365-373` takes `user_id` from `Hello` and overrides it only when `steam_id_of(id)` is set.
  - `crates/net/src/game.rs:1938-1951` authorizes `Message::Console` by `ConsoleService.AllowedUserIds` (`crates/script/src/console_service.rs:10`).
  - Saves are keyed by UserId: `crates/save/src/lib.rs:15-16, 181-183`.
  - `Player.UserId` is an ordinary Player property, replicated to every device (`docs/architecture/networking.md:3, 44`), so an attacker doesn't even need to guess it.
  - The docs admit it: "Nothing checks it" (`docs/research/player-hosted-multiplayer.md:24`, `docs/research/multiplayer-readiness.md:222`).
  - With `steam.also_direct` (`networking.md:147`), a UDP player can send a Steam player's 32-bit account ID as their UserId and receive that player's `players/<UserId>.json`.
- **Impact:** Any player can load or overwrite another player's persisted progress, and can run server console commands if they copy an admin's UserId from the Players list. This is the open-internet threat MP4 was meant to close. Collaborate already solved the same problem with Ed25519 device keys (`crates/collab/src/identity.rs:116-165`).
- **Recommendation:** Reuse Collaborate's device-key identity for game players; don't build a second identity system.
  - Move `collab::identity` into `net`, or a small shared module (collab already depends on `net`).
  - Have each install keep a keypair beside `user-id.txt`.
  - In `TokenRequest` (over TLS), sign the server certificate's fingerprint plus a server nonce.
  - On first sight, the server records the public key for that UserId (`players/<UserId>.key`, TOFU per server). A later join claiming the same UserId with another key gets a fresh UserId and a log line.
  - On a Steam host, refuse UDP UserIds below 2³², or keep a separate namespace, so a UDP player can't take a Steam account's ID.
  - Unsecured LAN games can't prove anything: expose `Player.UserIdVerified`, and have SaveService per-player data and `ConsoleService` refuse unverified players unless the game opts in.
- **Acceptance:**
  1. A net test: client B joins with client A's UserId (read from its replica). B gets a different UserId, A's file is untouched, and B's console line is refused.
  2. A Steam + also_direct test: a UDP player claiming a fake Steam account's ID is refused that ID.
  3. Existing UserIds keep their saves on the first join after upgrade (TOFU).
  4. `PROTOCOL_VERSION` raised.
- **Priority:** P0. **Size:** M. **Extends:** SEC-003 / REM-P0-06 (still open at 6044416), C12 identity seam.
- **Compares:** Roblox and s&box take identity from platform accounts (Roblox auth, SteamID). Unity UGS Authentication and Unreal EOS/OnlineSubsystem are proprietary services. A keypair TOFU per server gives Axcenity authenticated identity with no account service, which is a real differentiator.

### EA07-2: Multiplayer player data is silently wiped by a non-finite number or a damaged file
- **Status:** 3
- **Evidence:**
  - `to_properties` doesn't filter non-finite numbers (`crates/save/src/lib.rs:525-530`), and `to_json` writes `json!(n)`, which is `null` for NaN/Inf (`crates/save/src/state.rs:120`).
  - Reading `null` fails (`state.rs:108-112`). The first read of a player's file swallows every error with `.ok()` and `unwrap_or_default()` (`lib.rs:192-197`), so the player starts empty.
  - Once anything changes, `flush_players` writes that empty-plus-new data over the old file (`lib.rs:223-270`).
  - The prior BUG-001 fix covers only world state and attributes (`state.rs:276, 337`), not player data.
  - Writes are temp-and-rename without fsync (`lib.rs:490-497`).
- **Impact:** One `SetPlayerData(player, "Ratio", kills/deaths)` with `deaths = 0`, or any truncated file, permanently erases that player's saved progress with no error.
- **Recommendation:**
  - Make `SetPlayerData` / `set_player_value` raise a script error for non-finite numbers and vector components, matching the world-state rule.
  - On an unreadable player file: rename it to `<UserId>.damaged-<time>.json`, log an error naming the file, and refuse to write that player's data this run (the player gets empty data that isn't persisted, plus a `SaveService` warning).
  - fsync the temp file before the rename on the server.
- **Acceptance:**
  1. `SetPlayerData(p, "x", 0/0)` raises an error.
  2. A file containing `null` or truncated JSON is kept as `.damaged-*`, the original is never overwritten, and the test checks the bytes are unchanged.
  3. The existing two-player coins test still passes.
- **Priority:** P0. **Size:** S. **Extends:** BUG-001 / REM-P0-12 (partly fixed).

### EA07-3: Two servers of one game on one machine share player files; `--data` moves only the certificate
- **Status:** 3
- **Evidence:**
  - `--data` "takes the folder the server keeps its certificate in" (`crates/server/src/main.rs:225-231`) and only reaches `set_data_folder` (`main.rs:378`).
  - Saves always go to `axcenity_save::game_folder(name)` (`main.rs:327`), which is the user's data folder or `AXCENITY_SAVE_DIR` (`crates/save/src/lib.rs:595-612`). Replays go there too (`main.rs:391`).
  - There is no lock file. Each server keeps its own in-memory copy and flushes it every second (`crates/script/src/runtime/frame.rs:123-134`).
  - `docs/architecture/saves.md:24` says "in the server's own data for the game", which suggests a separation that doesn't exist.
- **Impact:** Running two instances of a game on one host is the normal way to fill a VPS (PI-1's density goal). A player who moves between them, or rejoins B while A still holds their dirty copy, loses updates (last writer wins). A listen-server host and a dedicated server of the same game on one PC also share the folder.
- **Recommendation:**
  - Make `--data <folder>` the root for the certificate, saves (`<data>/saves/<game>`) and replays, and keep the current default without it.
  - Take an exclusive lock file (`<game folder>/players/.lock` with PID and port) at start. A second server on the same folder refuses with a sentence naming the other process and suggesting `--data`.
- **Acceptance:**
  1. A server test: two `axcenity-server` processes with the same `--data` → the second exits non-zero with the message.
  2. With different `--data`, each writes only under its own folder (file listing checked).
  3. Docs updated.
- **Priority:** P1. **Size:** S. **Extends:** NEW (pairs with O2).

### EA07-4: A client can claim any empty seat in the world, including a VehicleSeat, and so take its vehicle
- **Status:** 3
- **Evidence:**
  - `Owned.seat` is any network ID the device sends (`crates/net/src/ownership.rs:57-82`).
  - `sit` accepts any seat in the Workspace that is empty. It doesn't check distance to the character or the seat's `Disabled` property (`ownership.rs:419-434`).
  - A VehicleSeat's `Occupant` makes its player the owner of the whole assembly (`crates/script/src/ownership.rs:362-368`). The owner then simulates it and places it within `ASSEMBLY_SPEED` (`ownership.rs:257-276`).
  - MP3b's cheat bots (`speed|noclip|fly`) don't cover seats.
- **Impact:** A modified client can take over another player's parked car from across the map, then drive it at up to 400 units per second. Scripts read the forged `Occupant` (`networking.md:76`).
- **Recommendation:** The server accepts a seat claim only when all of these hold:
  - The seat isn't `Disabled`.
  - The character's root is within a reach of the seat (for example the seat's box expanded by 4 units, matching `TOUCH_REACH`-style logic in `crates/character/src/seat.rs:22-24` plus latency slack).
  - The seat is empty.
  
  A refused claim costs a strike, as MP3b refusals do. Add `--cheat seat` to `axcenity-bots`.
- **Acceptance:**
  1. Test: a modified client claims a VehicleSeat 100 units away → `Occupant` stays nil, no ownership is given, and the player is flagged.
  2. A claim 2 units away is accepted.
  3. A `Disabled` seat is refused.
  4. The 24-bot honest run still has 0 flags.
- **Priority:** P1. **Size:** S. **Extends:** MP3b follow-up.
- **Compares:** In Roblox the server performs `Seat:Sit` on touch. The client can only request a seat.

### EA07-5: RemoteFunction calls the server can't answer pile up without bound, and `InvokeClient` never times out
- **Status:** 3
- **Evidence:**
  - An invoke for a RemoteFunction without `OnServerInvoke` is pushed to `unanswered` (`crates/script/src/remote.rs:497-500`).
  - Every `deliver` takes the whole queue and re-tries it (`remote.rs:148-153`). There is no cap and no purge when the player leaves.
  - A server script's `InvokeClient` waits until an answer arrives or the script stops (`remote.rs:455, 459-476`). The docs only say "A player who leaves first never answers" (`docs/scripting/client-server.md:16`).
  - MP3's remote budget (240/s, `networking.md:210`) limits the rate, not the backlog.
- **Impact:**
  - Any RemoteFunction used only for `InvokeClient` (no `OnServerInvoke`) lets an authenticated player add about 240 queued messages a second. After 10 minutes that is about 144,000 re-scanned every frame, which degrades server CPU and memory for everyone.
  - A modified client that ignores `InvokeClient` hangs the calling server coroutine indefinitely.
- **Recommendation:**
  - Cap `unanswered` per remote and per player (for example 32). Drop the oldest and flag the player ("asked a RemoteFunction the server doesn't answer").
  - Purge a player's entries on `PlayerRemoving`.
  - Have a server-side `InvokeClient` raise "no answer from <Player> in N s" after `RemoteFunction.InvokeTimeout` (default 30 s; 0 means forever, for compatibility).
- **Acceptance:**
  1. A net test: a client invokes an `OnServerInvoke`-less function 600 times in 1 s → queue length ≤ 32, player flagged, and server frame p95 within 5% of baseline over 60 s.
  2. A modified client that never answers → `InvokeClient` errors after `InvokeTimeout` and the coroutine is freed.
- **Priority:** P1. **Size:** S. **Extends:** MP3 follow-up.
- **Compares:** Roblox has the same hazard. Its docs warn against `InvokeClient`, and its queue for unhandled functions is bounded. Unreal's Server RPCs have no return value.

### EA07-6: Two secure-connection gaps: unsecured fallback sends the password in plaintext, and the password check runs before the rate limit
- **Status:** 3
- **Evidence:**
  - Plaintext fallback: with `Trust::Remember` and an address not yet in `known-servers.json`, `fallback = true` (`crates/net/src/transport.rs:713-716`). Any TCP connect failure becomes `NoTokenPort` (`crates/net/src/secure.rs:508-515`) and the client connects unsecured (`transport.rs:824-828`), so its `Hello` carries the password in plaintext.
  - Rate limit: the token port checks the password (`admit`) before the per-address limit (`secure.rs:412-423`), so wrong passwords are never counted. Loopback is exempt (`secure.rs:464-466`).
  - Concurrency: `MOST_AT_ONCE` = 64 is global (`secure.rs:49, 311-318`), so 64 slow connections block every join for 5 s at a time.
- **Impact:**
  - An on-path attacker who drops TCP to the token port on first contact downgrades the client and reads the password.
  - A game password can be brute-forced at the token port's full speed.
  - A single address can stall all joins.
- **Recommendation:**
  - Fall back to unsecured only when the address came from a LAN search, is private or loopback (RFC 1918, link-local, 100.64/10 for Tailscale), or the user passed `--lan`. Never send a password unsecured to a public address.
  - Count every token request, failures included, per address before `admit`. Add a separate 5-wrong-passwords-per-minute limit per address.
  - Cap concurrent token connections per address (for example 4).
- **Acceptance:**
  1. A secure test: a typed public address whose TCP port is closed fails with a reason; no UDP packet is sent and no password leaves.
  2. A private-address LAN host is still joined unsecured.
  3. Six wrong passwords in a minute from one address → the sixth is refused as "too many attempts" before `admit`.
  4. 5 connections from one address that never send → the 5th is refused while a different address still gets a token in under 1 s.
- **Priority:** P1. **Size:** S. **Extends:** SEC-004 / REM-P0-07 and SEC-011 / REM-P1-04 (both still open at 6044416).

### EA07-7: The join `Hello` has no size or content bounds
- **Status:** 3
- **Evidence:**
  - `Hello` is read before any budget exists (`crates/net/src/session.rs:228-233`) and is JSON (`networking.md:49`).
  - The name is only trimmed and made unique (`crates/net/src/handshake.rs:390-400`, `session.rs:384-389`). There is no length limit, no control-character or bidi filter, and no limit on password length.
  - The name becomes `Player.Name`/`DisplayName` (replicated to everyone and in every snapshot) and is printed raw into the server log (`log::info!("{} joined…")`, `session.rs:408`).
- **Impact:**
  - A multi-megabyte name is sent to every player and every later snapshot.
  - Newlines forge server log lines (`Player2 was flagged…`).
  - Zero-width and bidi characters let a player look identical to another in chat and leaderboards.
- **Recommendation:**
  - Refuse a `Hello` over 4 KiB.
  - Cap names at 32 characters (grapheme count). Strip control, zero-width and bidi-override characters before `unique_name`. Cap passwords at 128 bytes.
  - Escape names in log lines.
- **Acceptance:** Handshake tests:
  1. A 10 KB name is refused with "That name is too long".
  2. `"Bob\nPlayer2 was flagged"` joins as `BobPlayer2 was flagged` on one log line.
  3. `"Bo\u{200B}b"` beside `Bob` becomes `Bob2`.
- **Priority:** P2. **Size:** S. **Extends:** MP3 follow-up.

### EA07-8: The relay's UDP loop blocks on host TCP writes, writes race each other, spoofed Binds amplify through hosts, and host threads are uncapped
- **Status:** 3
- **Evidence:**
  - Blocking: `bind` runs on the single UDP thread and calls `tell` on a cloned control `TcpStream` with a 1 s write timeout (`crates/relay/src/lib.rs:245-250, 339-388`). `join` threads write the same socket concurrently (`lib.rs:613-636`), with no writer lock.
  - Amplification: `Bind` has no rate limit. Each new source address makes the host spawn a thread that sends 20 `Punch` packets over 2 s to that address (`crates/net/src/relayed.rs:33-35, 224-243`). The source can be spoofed, so a host can be made to flood a victim.
  - Uncapped threads: `FromRelay::Open` spawns a thread per request (`relayed.rs:207-221`).
  - The protocol has only a magic and no version (`crates/relay/src/protocol.rs:20`).
- **Impact:**
  - One host whose control socket stops reading (full send buffer) stalls all relayed traffic on that relay for 1 s per Bind.
  - Interleaved JSON lines corrupt a host's control stream (BUG-002).
  - Hosts can be used as a reflector.
  - The relay is the only internet path for non-Steam games behind CGNAT, so these weaknesses decide whether it is fit for public use.
- **Recommendation:**
  - Give each hosted game a writer thread with a bounded channel (for example 256 lines, drop and log on overflow). The UDP and join threads only `try_send`.
  - Rate-limit `Bind` per source IP (10/s) and per code (64/s).
  - On the host, cap concurrent punch threads (8) and relay-open threads (16). Punch only addresses the relay paired with a TCP join, not every UDP Bind.
  - Add a protocol version byte, see EA07-17.
- **Acceptance:**
  1. Relay test: a host whose control socket never reads, plus 100 Binds/s → relayed `Data` for another game keeps p99 forwarding latency under 5 ms.
  2. Two threads telling one host 1,000 lines each → every line parses.
  3. 1,000 spoofed Binds from distinct addresses → the host starts ≤ 8 punch threads.
  4. `nat-lab.sh cone|symmetric` still 16/16.
- **Priority:** P1. **Size:** M. **Extends:** SEC-009 / BUG-002 / REM-P0-13 / REM-P1-01 (still open).

### EA07-9: LAN discovery is always on, answers any source address, and amplifies about 10×
- **Status:** 3
- **Evidence:**
  - Every `Network::host` binds `0.0.0.0:47801` (`crates/net/src/game.rs:762`), including `axcenity-server`, and there is no flag to turn it off.
  - `LanAnswerer::answer` replies to any sender of the 14-byte question with a JSON answer of about 100–200 bytes (`crates/net/src/discovery.rs:17, 67-90`).
- **Impact:** A dedicated server on a VPS without a firewall becomes a UDP reflection amplifier and leaks the game name, version, player count and password flag to internet scanners.
- **Recommendation:**
  - Answer only when the source is loopback, private (RFC 1918), link-local or CGNAT/Tailscale (100.64/10).
  - Turn discovery off by default on `axcenity-server`, with `--lan-discovery` to enable it. Keep it on for `--host` in the player.
- **Acceptance:**
  1. Unit test: a question from 203.0.113.5 gets no answer, while 192.168.1.5 and 127.0.0.1 do.
  2. `axcenity-server` without the flag doesn't bind 47801 (`headless.rs` checks the port is free).
  3. `find_lan_games_lists_a_game_hosted_on_this_computer` still passes.
- **Priority:** P2. **Size:** S. **Extends:** NEW.

### EA07-10: Proven on one machine, not across real networks, and emulation exists only on the loopback
- **Status:** 4
- **Evidence:** What was actually verified, and where:
  - In-process loopback with emulated latency: prediction (`predict_tests.rs`), lag compensation, 10% loss Play.
  - Real UDP processes on one 4-vCPU container at about 0 ms latency: MP1's 32 bots ("round trip p50 20 ms … loopback; renet's measure rounds to its tick", `docs/research/multiplayer-readiness.md:199`), MP2, MP3b, MP4.
  - Network namespaces on one kernel, without netem: the NAT lab (`multiplayer-readiness.md:97-121`).
  - Fake backend: Steam (`player-hosted-multiplayer.md:136, 157`).
  - `Server::emulate` affects only loopback links. "UDP connections are as the network is" (`crates/net/src/transport.rs:478-484`). `axcenity-bots` has no latency or loss option.
  - Still pending:
    - Two-computer LAN search, unticked (`docs/plans/axcenity-engine-unified-done.md:1930`).
    - G13/MP7, 16–32 clients on real machines (`wiki/Roadmap/Current-Roadmap.md:78`, `multiplayer-readiness.md:182`).
    - MP4's PC–Mac join over Tailscale (`:91`).
    - MP5's real cross-network join and Paul's router (`:107, 124`).
    - MP6a's PC hand check (`:160`).
    - SH hand checks 1–9 (`player-hosted-multiplayer.md:171-184`).
    - A Windows dedicated server: only the Linux headless test (`crates/server/tests/headless.rs`).
    - Collaborate over the internet, a pulled cable, and sleep/wake (`docs/research/team-create.md:258`).
  - Collaborate is the one networked system that passed on two real machines (LAN and Tailscale on the same home network, `team-create.md:248-257`, `docs/research/collaborate.md:162, 206`).
- **Impact:** The claims "secure, NAT-traversing, predicted, 32 players" are true at the loopback and namespace level only. Things one host can't reveal remain untested: real-world MTU and fragmentation, Windows Defender prompts on the TCP token port, consumer-router NAT behaviour, real latency combined with MP3b's strike thresholds (honest players at 150 ms in real processes), Wi-Fi jitter, and laptop sleep (netcode's 15 s timeout plus the 60 s rejoin).
- **Recommendation:**
  - Add `Conditions` to the UDP path, as a shim in `HostSocket` and the client socket: `--emulate <latency>,<jitter>,<loss>` on `axcenity-bots` and `axcenity-server`, so real-process runs reproduce MP6a's numbers. Add optional `tc netem` per namespace in `nat-lab.sh`.
  - Then run, in this order:
    1. G13 on Paul's PC and Mac, LAN.
    2. A relay on a cheap VPS, with host and player on two different ISPs (one on a phone hotspot covers CGNAT).
    3. A pulled cable and sleep/wake for a game client.
    4. SH hand checks 1–9.
- **Acceptance:**
  1. A bots run with `--emulate 150ms,20ms,2%` and `--character-authority server`: 24 honest bots, 60 s, 0 flags; prediction corrections within 2× MP6a's in-process figure.
  2. Each pending hand check above is ticked, with its numbers recorded in `multiplayer-readiness.md` §6 / `player-hosted-multiplayer.md` §6.
  3. A sleep of 30 s gives "Rejoined the game." within 10 s of wake.
- **Priority:** P1. **Size:** M (emulation) plus hand-check time. **Extends:** MP7, G13, SH hand checks, MP6a hand check.

### EA07-11: The Steam backend is unverified against Valve's real library
- **Status:** 4
- **Evidence:**
  - About 40 `unsafe` lines (`crates/steam/src/ffi.rs`).
  - Hand-coded callback offsets, for example `LobbyCreated_t` at 8 or 4 (`crates/steam/src/real.rs:326-340`).
  - Layouts were checked only against `steamworks-sys` bindgen tests (`player-hosted-multiplayer.md:136`). `sdk_tests.rs` has never run with a real SDK.
- **Impact:** A layout or offset mistake on one OS is memory-unsafe or makes lobbies fail. Only the first real Steam session would show it.
- **Recommendation:** Run hand checks 1–9 on Windows and macOS. Run `sdk_tests` on Linux too, since `libsteam_api.so` is freely downloadable with a Steamworks account. Record the SDK version tested.
- **Acceptance:** `AXCENITY_STEAM_SDK=… cargo nextest run -p axcenity-steam` passes on all 3 OSes, and hand checks 1–9 are ticked.
- **Priority:** P1 before any game ships on Steam. **Size:** S. **Extends:** SH2–SH5 hand checks.

### EA07-12: The dedicated server is not operable as a service: no graceful SIGTERM, health check, structured logs or admin console
- **Status:** 5
- **Evidence:**
  - The main loop never checks for a signal (`crates/server/src/main.rs:430-515`), so a SIGTERM skips `disconnect`. Players get only netcode's 15 s timeout. Port mappings stay for up to 30 minutes (`networking.md:136`). The `.axgame` temp folder leaks (`main.rs:297-305`). Player data relies on the 1 s flush, not `forget_player`.
  - Network log lines are bare `eprintln!` text with no time or level (`main.rs:710-714`).
  - There is no HTTP health endpoint and no stdin admin commands, whereas `axcenity-collab` has `status`, `members`, `save` and `quit` (`crates/collab-server/CLAUDE.md`).
  - The O2 design asks for all of this (`docs/research/online-services.md:91, 125`).
- **Impact:** systemd, Docker and Kubernetes stop processes with SIGTERM. Every deploy or restart then shows players a 15 s timeout instead of a message, and anything changed in the last second of player data is lost.
- **Recommendation:** Implement O2's engine side, without any website:
  - Handle SIGTERM/SIGINT (`ctrlc` crate or `signal-hook`, both MIT/Apache): stop accepting, send every player `Refused { reason: "The server is shutting down." }`, `flush_players`, unmap ports, then exit.
  - `--log-format json` (timestamp, level, event, player, reason) for join, leave, flag, kick and refusal.
  - `--health <port>`: plain HTTP `GET /health` returning `{players, frame_p99_ms, uptime}` from the stats already gathered.
  - Stdin commands `status`, `players`, `kick <name> [reason]`, `say <text>`, `quit`, reusing collab-server's reader pattern.
  - A sample Dockerfile and systemd unit under `packaging/server/`.
- **Acceptance:** `crates/server/tests/headless.rs` gains:
  1. kill -TERM with a bot connected → the bot logs "The server is shutting down." within 1 s, the player file is written, and the process exits 0 within 2 s.
  2. `--health` answers 200 with JSON.
  3. `--log-format json` lines parse with `serde_json`.
  4. `quit` on stdin exits cleanly.
- **Priority:** P1. **Size:** M. **Extends:** R19 O2, BUG-004 / REM-P1-03, REC-P2-05.

### EA07-13: Server, relay and collab-server binaries aren't shipped, and Build Game has no server target
- **Status:** 6
- **Evidence:**
  - The release workflow builds only `axcenity-editor`, `axcenity-player` and `axcenity-updater` (`.github/workflows/release.yml:225, 235-236`). `packaging/stage.py:104-117` stages only those.
  - Export docs mention `axcenity-server` running a `.axgame` (`docs/project/export.md:5`), but no build profile produces a server package.
  - The player guide tells developers to "run `axcenity-relay` on any computer" (`documentation/learn/multiplayer.md:45`), which today means installing Rust and building from source.
- **Impact:** The self-hostable stack, Axcenity's main answer to Unity Relay/Lobby and Roblox's cloud, is unreachable for non-Rust users.
- **Recommendation:**
  - Add `axcenity-server`, `axcenity-relay` and `axcenity-collab` (Linux x86_64 and Windows) to release artifacts.
  - Add a "Dedicated server (Linux)" target to Build Game: the server binary, `game.axgame`, a start script and the EA07-12 unit/Dockerfile.
  - Route the Build Game part to the Build Game thread (PR #575).
- **Acceptance:**
  1. A release dry-run plan lists the three binaries.
  2. Build Game → Dedicated server produces a folder where `./start.sh` serves the game and a bot joins it, as a `check-packages.py`-style test.
- **Priority:** P1. **Size:** M. **Extends:** O2 + Game build/export thread.
- **Compares:** Unity has a Dedicated Server build target; Unreal has Server targets; Godot has `--headless` export.

### EA07-14: The join snapshot is one reliable message under a 5 MiB channel cap
- **Status:** 3
- **Evidence:**
  - `CHANNEL_MEMORY` is 5 MiB per channel (`crates/net/src/transport.rs:45, 65-85`).
  - `Server::send` pushes without checking room (`transport.rs:608-611`). renet treats a reliable channel past its memory as an error and disconnects that client.
  - S10k's snapshot is 1.02 MB (`networking.md:49`), so roughly 50,000 parts without `StreamingEnabled` fill it.
  - A script that changes tens of thousands of properties in one frame puts one huge `Update` through the same path (`crates/net/src/game.rs:1528-1534`).
- **Impact:**
  - A large non-streamed world can't be joined, and the message is netcode's generic one.
  - A burst of script edits can disconnect every player at once.
- **Recommendation:**
  - Split snapshots into ≤ 256 KB `SnapshotPart` messages; the replica applies them as they arrive, parents first, which already holds.
  - When an update exceeds a threshold, hold the rest for the next frame (the replicator already tracks what was sent).
  - When a player would overflow, log a plain reason ("the world is too big to send at once: turn on StreamingEnabled").
- **Acceptance:**
  1. Test: a 60,000-part world without streaming (snapshot over 5 MiB) is joined over the loopback.
  2. A script setting 100,000 properties in one frame doesn't disconnect a 2-player session, and every player converges to the server's world within 2 s (compared as in `replication_tests.rs`).
- **Priority:** P2. **Size:** M. **Extends:** NEW (adjacent to PI-7 / PI-12; perf thread owns cost).

### EA07-15: Persistence is a local file per server, with no store shared across servers, no session lock and no history
- **Status:** 2
- **Evidence:**
  - Player data lives in `players/<UserId>.json` on the server's disk only (`crates/save/src/lib.rs:136-140, 255-270`).
  - There is no compare-and-swap, no lease or session lock, no version history and no ordered store for leaderboards.
  - `docs/research/engine-comparison.md:142` says "No cloud storage, by design (no hosting yet)".
- **Impact:** This is fine for one server or listen-server games. A game with several servers, or persistent shards, has no safe way to share progress, and EA07-3 shows what happens on one machine.
- **Recommendation:** Respect "no infrastructure before needed". Don't build a hosted DataStore. Instead:
  - Put the backend behind a trait in `save` (`PlayerStore`: `load`, `update(key, f)` with a version or compare-and-swap, `lease(user_id, server_id, ttl)`), with the local file backend as the default (keep the last 5 versions per player as `.bak`).
  - Document the trait as the seam a self-hostable SQLite or Postgres backend (or a developer's own service) plugs into later (O3/O8).
- **Acceptance:**
  1. Trait plus local backend.
  2. A test: two `Saves` on one folder with leases → the second `lease` fails while the first is held. `update` retries on a version conflict and never loses an increment over 1,000 concurrent increments from two threads.
  3. `.bak` rotation keeps 5 versions.
- **Priority:** P2. **Size:** M. **Extends:** R19 (O3/O8 seam), NEW.
- **Compares:** Roblox DataStores (cloud, `UpdateAsync` and session-lock patterns, versions, OrderedDataStore); Unity Cloud Save. Axcenity should keep the seam open-source and self-hostable.

### EA07-16: The Collaborate client still writes host-supplied paths without checking them
- **Status:** 3
- **Evidence:**
  - `ToClient::Welcome { files, … }` is stored as is (`crates/collab/src/client.rs:1119-1131`).
  - `Mirror::take_theirs` does `self.root.join(path)`, then writes or removes it (`crates/collab/src/mirror.rs:282-312`).
  - `files::check_path` (`crates/collab/src/files.rs:110-129`) is applied to members' uploads and to `Op::FileVersion` (`apply.rs:318`), but not to the Welcome manifest.
- **Impact:** A malicious or compromised host can write `../../.bashrc` or `plugins/x/init.lua` on a member's machine. Paired with SEC-002 (plugins auto-run), that becomes code execution.
- **Recommendation:**
  - Run `check_path` on every key of `Welcome.files` and `Resumed`; refuse the session with a reason on any failure.
  - Assert in `Mirror::take_theirs` that the canonical path stays under `root`.
- **Acceptance:** A `net_tests` case: a host sending `{"../evil": hash}` in Welcome → the client refuses and leaves, no file is created outside the folder, and a `wire_fuzz_tests` entry covers it.
- **Priority:** P0. **Size:** S. **Extends:** SEC-001 / REM-P0-04 (still open at 6044416).

### EA07-17: No written, versioned protocol specs for third-party hosting
- **Status:** 6
- **Evidence:**
  - The relay protocol is defined only in code and carries no version (`crates/relay/src/protocol.rs:20`; the `Host`, `Bind`, `Punch` and `Data` packets and the JSON control lines).
  - The token request, join link (`axcenity://join/…#fingerprint`) and LAN question exist only in Rust and in `networking.md` prose.
- **Impact:** "Optional hosted infrastructure without mandatory proprietary services" needs anyone (a hosting company, a community, Paul later) to be able to run compatible relays, server browsers or token issuers (MP D1's option B) without reading Rust. Without a version, an old host and a new relay fail silently.
- **Recommendation:**
  - Add `docs/protocols/` with relay v1, token port v1, join link v1 and LAN discovery v1 (byte layouts, JSON schemas, limits, error strings).
  - Add a version byte after `AXR` and a `version` field in control lines; a mismatch gets a readable refusal.
- **Acceptance:**
  1. Specs exist and a test round-trips each documented example.
  2. A host speaking relay version 2 to a v1 relay gets "This relay speaks version 1; update the relay or the game", in both logs.
- **Priority:** P2. **Size:** S. **Extends:** R19 §5 (one versioned API), MP5.

### EA07-18: Reuse `axcenity-relay` for Collaborate across NAT, rather than a separate website relay
- **Status:** 5
- **Evidence:**
  - Online-services §4.2 plans "an optional relay for teams that can't reach each other directly … run by the website" (`docs/research/online-services.md:63`, O4).
  - `axcenity-relay` already splices end-to-end TLS TCP for token ports (`crates/relay/src/lib.rs:590-668`).
  - Collaborate is WebSocket over pinned TLS (`crates/collab/CLAUDE.md`).
- **Impact:** Collaborate today needs Tailscale or a forwarded port outside a LAN. One self-hostable binary could serve both games and editing.
- **Recommendation:**
  - Add a `collab` service kind to relay registration. The collab host keeps a control link like a game host; members join by code and get a spliced TCP stream; certificate pinning stays end to end.
  - No website is needed. The same relay serves O4 later.
- **Acceptance:** A `nat-lab.sh collab` mode: the host editor (or `axcenity-collab`) behind router A, a member behind symmetric router B, the member joins by code, and the existing two-editor convergence test passes over it. The relay log shows only byte counts.
- **Priority:** P2. **Size:** M. **Extends:** R19 O4, MP5a.

### EA07-19: `Network` is a god object
- **Status:** 3
- **Evidence:**
  - `crates/net/src/game.rs` is 2,416 lines.
  - `Network` has about 45 fields (`game.rs:113-238`) that mix host-only state (`replicator`, `need_snapshot`, `terrain`, `motion`, `checks`, `driven`, `owned_by`, `flags`, `streams`, `mapper`, `join_code`), join-only state (`smoother`, `predictor`, `owned`, `owned_sender`, `corrections`, `joined_to`, `rejoin_*`), Steam (`steam`, `steam_direct`, `lobbies`) and replays.
  - It sits beside a `Session` enum that already separates Hosting and Joined (`game.rs:106-110`). About 30 `ScriptRuntime` methods are called from it (`docs/research/engine-modernization/phase1-sim.md:225`).
- **Impact:**
  - Host state isn't reset by the type system when a session ends; each `disconnect` must remember every field.
  - Every new feature (MP6b, host migration later) grows the one file, and reviews get harder.
- **Recommendation:** A move-only refactor:
  - Put host-only fields in `HostState` inside `Session::Hosting(Box<…>)` and join-only fields in `JoinState` inside `Session::Joined`.
  - Split `game.rs` into `game/host.rs`, `game/join.rs` and `game/reach.rs` (relay, port map, Steam), following the existing `game/steam_lobby.rs`.
- **Acceptance:**
  1. `Network` ≤ 15 fields, `game.rs` ≤ 1,000 lines, no public API change.
  2. All `axcenity-net` tests pass unchanged. `dump_every_example` output is identical.
- **Priority:** P2. **Size:** M. **Extends:** NEW (organize skill).

### EA07-20: Prediction covers only characters; owned assemblies and projectiles still trust the client
- **Status:** 5
- **Evidence:**
  - MP6a predicts characters only. Owned assemblies remain "the device's" (`networking.md:87`).
  - MP6b (physics bodies) and MP6c (Lua API) are "wait for Paul" (`multiplayer-readiness.md:5, 167, 184`).
  - The default `CharacterAuthority` is `"Client"` (`networking.md:81`).
- **Impact:** For competitive games, vehicles and thrown objects are client-authoritative within 400 units per second. Fine for co-op, not for PvP.
- **Recommendation:** No new plan. Keep MP6b as designed, and gate it on EA07-10's real-latency measurements, since MP6a's own numbers came from one machine.
- **Acceptance:** As MP D3. Add: a vehicle driven at 150 ms in real processes ends within 0.5 units of the server.
- **Priority:** P2. **Size:** XL. **Extends:** MP6b.
- **Compares:** Unreal GAS prediction keys and Mover 2.0; Unity Netcode for Entities predicted ghosts; s&box is host-authoritative with owner simulation, closest to Axcenity's `"Client"` mode.

### EA07-21: No per-player visibility beyond distance streaming
- **Status:** 6
- **Evidence:**
  - Replication filters only server-only services (`World::is_server_only`, `networking.md:55`) and, with streaming, distance (`streaming.md:8-30`).
  - The non-streaming path sends one identical `Update` to every player (`game.rs:1528-1534`).
- **Impact:** Hidden-information games (fog of war, card hands, other teams' positions) must keep such state in ServerStorage and hand-roll RemoteEvents, as on Roblox.
- **Recommendation:** Add an optional `Instance:SetReplicationFilter(players | function)`, or a `ReplicateTo` attribute, applied in `streaming.rs`'s per-peer path. Only if games ask; Roblox parity exists without it.
- **Acceptance:** A part filtered to Player1 never appears in Player2's replica, through a snapshot, updates and motion.
- **Priority:** P3. **Size:** M. **Extends:** NEW.
- **Compares:** Godot `MultiplayerSynchronizer` visibility filters; Unreal `IsNetRelevantFor` and the Replication Graph; Unity NGO `CheckObjectVisibility`.

### EA07-22: Per-peer serialization of the same Update (route to perf)
- **Status:** 3
- **Evidence:** `host.send_to(peer, &message)` serializes the identical `Message::Update` once per peer (`crates/net/src/game.rs:1528-1534`, `session.rs:432`).
- **Recommendation:** Serialize once and send the same bytes to every peer.
- **Acceptance:** Bytes on the wire are unchanged. Network send at 64 players is measured by the perf thread.
- **Priority:** P2. **Size:** S. **Extends:** PERF-004 / REC-P1-02 → **route to the Performance initiative thread (PI-12)**.

### EA07-23: IPv4 only
- **Status:** 6
- **Evidence:**
  - "A server listens on IPv4 (`0.0.0.0`), and joining prefers an address's IPv4 form" (`networking.md:21`).
  - PCP IPv6 pinholes aren't requested (`multiplayer-readiness.md:124`).
- **Impact:** Players behind CGNAT or DS-Lite, which the port-mapping log already warns about (`networking.md:136`), often have working public IPv6. Hosting there would need no relay at all.
- **Recommendation:**
  - Bind dual-stack (`[::]` with `IPV6_V6ONLY` off) for the UDP and token ports.
  - Accept `[v6]:port` in join links.
  - Ask PCP for an IPv6 pinhole.
  - Run a `nat-lab.sh v6` mode.
- **Acceptance:** A bot joins `[::1]:port` and a link with a v6 address. The nat-lab v6 run gets 16/16 direct.
- **Priority:** P2. **Size:** M. **Extends:** MP5b follow-up.

### EA07-24: Fixed 0.1 s interpolation delay
- **Status:** 2
- **Evidence:** `DELAY` is 0.1 s regardless of measured jitter (`networking.md:64, 91`).
- **Impact:** On good links this adds latency. On jittery Wi-Fi, 0.1 s may run dry and stutter. Untested on real networks (EA07-10).
- **Recommendation:** Adapt the delay to 2 × p95 jitter, clamped to 50–200 ms, and expose it in the Profiler's Network section.
- **Acceptance:** With 40 ms jitter the delay goes above 0.08 s, and lag compensation still hits in `lag_tests` (it uses the per-player delay).
- **Priority:** P3. **Size:** S. **Extends:** NEW.

## Production-readiness matrix: passes locally vs. proven across machines

| Claim | Local/loopback evidence | Real machines / internet |
|---|---|---|
| Host and join, replication, RemoteEvents | Unit tests plus real UDP on one container | **None** for games (LAN search check unticked, `docs/plans/axcenity-engine-unified-done.md:1930`) |
| 32 players | 32 bots, one container, loopback RTT (`multiplayer-readiness.md:190-200`) | **G13/MP7 pending** |
| Encryption / TOFU (MP4) | One machine | PC–Mac over Tailscale pending (`multiplayer-readiness.md:91`) |
| Relay, punching, port mapping (MP5) | Namespaces on one kernel, miniupnpd | Real cross-ISP join and Paul's router pending (`:107, :124`) |
| Prediction (MP6a) | In-process emulated 100–200 ms; one-machine bots at about 0 ms | PC hand check pending (`:160`) |
| Validation / cheats (MP3) | Bots over UDP on one machine at about 0 ms | Honest players at real latency never measured |
| Reconnect (MP2) | kill -9 plus restart on one machine | Pulled cable, Wi-Fi drop and sleep/wake never tested for games |
| Steam (SH2–SH5) | Fake backend | All 9 hand checks pending (`player-hosted-multiplayer.md:171-184`) |
| Collaborate | Real sockets on 127.0.0.1, convergence tests | **Passed** on PC plus Mac over LAN and Tailscale on one home network (`team-create.md:248-257`, `collaborate.md:162, 206`). Internet, pulled cable and sleep/wake pending (`team-create.md:258`) |
| Dedicated server on Windows | — | Not run (`headless.rs` is Linux) |

## Optional hosted infrastructure without mandatory proprietary services

What exists already fits the principle. The engine works offline with no account (R19 P1/P2). The three reference servers are open source and self-hostable (`axcenity-server`, `axcenity-relay`, `axcenity-collab`). Steam is a run-time optional layer (ADR-0054). The recommended path, smallest first, with no website required until O3:

1. Make the self-hostable pieces real for non-Rust users: ship the binaries and a server Build Game target (EA07-13), and make the server operable (EA07-12 = O2).
2. Publish open, versioned protocols (EA07-17), so third parties or Paul can run compatible relays, server lists or token issuers. The token format is already netcode's, so D1's option B (an external token service) stays possible.
3. Give identity a proof without an account (EA07-1 keypairs). Accounts (C12/O3) become a second fact about a key, as already designed.
4. Make one relay binary serve games and Collaborate (EA07-18), so "Axcenity Online" can later run the same binary anyone else can.
5. Put persistence behind a trait (EA07-15) that a self-hosted SQLite/Postgres or a later Axcenity service can implement.
6. Defer, as designed: a public matchmaking or server-list service, hosted DataStores and managed hosting (O8/O9). These are Paul's business decisions (MP §4).

## Outdated docs

| Doc | Says | Code / reality |
|---|---|---|
| `wiki/Engine-Systems/Networking.md:72` | "`cargo nextest run -p axcenity-net` (55 tests…)" | `crates/net/src` has about 142 `#[test]` functions plus 2 ignored |
| `docs/architecture/networking.md:25` | Lists `PROTOCOL_VERSION` history up to 14 (MP2) | Current is 17 (`crates/net/src/lib.rs:84`). The wiki (`Networking.md:45`) lists 16 and 17 |
| `docs/architecture/saves.md:24` | Player data is kept "in the server's own data for the game" | Always the user's data folder / `AXCENITY_SAVE_DIR`; `--data` doesn't move it (`crates/server/src/main.rs:327, 378`); see EA07-3 |
| `docs/research/player-hosted-multiplayer.md` D3/D4/D5 (lines about `steam.lobby` "FriendsOnly"/"Public"/"InviteOnly", the network protocol in lobby data, `GetJoinInfo().SteamLobby`) | A lobby-type setting, the protocol in lobby data, a `SteamLobby` field | None exists (no match in `crates/project/src`, `crates/net/src/game/steam_lobby.rs`, `crates/script/src/network.rs`). Built: friends-only, the lobby in `Link`, lobby data `axcenity_game` / `axcenity_version` / `axcenity_host` (`networking.md:148`) |
| `docs/research/engine-modernization-report.md:76, 297, 306` and `docs/research/engine-modernization/phase1-sim.md:241` | "reliable updates are JSON", "netcode runs in Unsecure mode" | postcard since M7, secured since MP4 (`networking.md:49, 121`). These are historical reports but aren't marked superseded |
| `docs/engineering/audit/TECHNICAL_DEBT_REGISTER.md` BUG-005 | `yaw`/`stick` lack `is_finite` | Sanitized in `crates/character/src/predict.rs:79-95`. Only `StreamAround.position` is unchecked (`crates/net/src/game.rs:1977-1984`). The `u32` move wraparound needs about 2.3 years at 60 Hz |
| Same register, BUG-001 | NaN corrupts saves | Fixed for world state and attributes (`crates/save/src/state.rs:276, 337`), not for player data (EA07-2) |
| `docs/research/multiplayer-readiness.md:182` (MP1 row) | "A test joins 32 bots over UDP on one machine" (planned) | `crates/server/tests/bots.rs` joins 12 bots; the 32-bot run is the `net-scale.py` manual run (`:190`). Minor |

## Deliberately not recommended

- **Replacing renet/netcode with QUIC (quinn) or WebRTC.** renet already gives channels, encryption via connect tokens and congestion budgets. The gaps found are around it (identity, ops, validation), not in it. WebRTC matters only for the deferred web platform (AXP thread).
- **Host-less peer-to-peer mesh or deterministic lockstep.** Rejected in player-hosted D1 and by the policy (no cross-machine determinism). The listen server keeps MP3/MP6a's authority.
- **Host migration for games.** It would move running Scripts' state. This is Paul's call (player-hosted §4), most player-hosted games end the session, and Collaborate already does it for editing.
- **An Axcenity-run public relay, matchmaking or DataStore service now.** That is infrastructure before it is needed (policy; MP §4, R19 O3+). The seams are recommended instead (EA07-15, EA07-17, EA07-18).
- **An Unreal-style Replication Graph or Iris.** PI-12 already made the fixed cost a frame about 0.18 ms at 1 player and 1.2 ms at 32 via `revised_since`. Server CPU is the perf thread's (PI-12/PI-13), and per-player filters (EA07-21) are a smaller step if games ask.
- **Linking `steamworks-rs`.** ADR-0054 chose run-time loading for good reasons: one player binary, no Valve files in releases.
- **A second, game-specific identity system or OAuth for players.** Reuse Collaborate's Ed25519 device keys (EA07-1).
- **Raising `MaxPlayers` above 8.** That waits on MP7's real numbers, as MP §4 says.
