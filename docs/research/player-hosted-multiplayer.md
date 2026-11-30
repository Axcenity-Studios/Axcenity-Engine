# Player-hosted multiplayer and Steam

Paul's request of 2026-11-30: many games don't need a dedicated server and are hosted on one player's computer, so check that this works well, research peer-to-peer or client hosting, and make it work well with Steam. This document is the audit, the decisions and the phases SH0–SH5.

- **Status:** all phases built: SH0 (this plan and [ADR-0054](../../wiki/Architecture/Architecture-Decisions/ADR-0054-Steam-Is-An-Optional-Platform-Layer-Loaded-At-Run-Time.md)), SH1, SH2/SH3 (one PR), SH4 and SH5, one PR each in merge order ([§5](#5-phases)). Left: the hand checks ([§7](#7-hand-checks)).
- **Date:** 2026-11-30
- **Engine:** `main` at `dbd9ea2`
- **Relies on:** [ADR-0010](../../wiki/Architecture/Architecture-Decisions/ADR-0010-Listen-Server-Replicas-And-Network-IDs.md) (listen servers), [ADR-0026](../../wiki/Architecture/Architecture-Decisions/ADR-0026-Secure-Game-Connections-And-Relay.md) (secure connections and the relay), [multiplayer-readiness.md](multiplayer-readiness.md) (MP0–MP6a), [networking.md](../architecture/networking.md), the [development policy](../development-policy.md).

## 1. Summary

- **Player hosting already exists and is the engine's main model.** Single-player, editor Play and `--host` are all a *listen server*: the hosting player's device runs the server's World and plays in it, and everyone else joins it ([ADR-0010](../../wiki/Architecture/Architecture-Decisions/ADR-0010-Listen-Server-Replicas-And-Network-IDs.md)). A game's own scripts host with `NetworkService:Host()`. The multiplayer readiness work made this safe on the internet: encrypted connections (MP4), port mapping, hole punching and a self-hostable relay with join codes (MP5), validation (MP3), reconnecting (MP2) and prediction (MP6a). Nothing here needs a dedicated server.
- **Peer-to-peer in the sense of "no host" is not recommended.** In a mesh every device would trust every other device's state, so MP3's validation and MP6a's prediction stop working, and the usual fix (deterministic lockstep) is ruled out by the policy. What players call "peer-to-peer" in Steam games (Valheim, Deep Rock Galactic, Lethal Company) is a player host reached over Steam's peer-to-peer connections, which is exactly a listen server over another transport.
- **The gaps are on the way to the host, not in hosting.** A built game has no console, so the hosting player never sees the join link or code that the log prints; a game can't carry its own relay address; and there's no Steam: no Steam identity, no lobbies or invites, no "Join Game" from the friends list, and no use of Steam's free relay network (Steam Datagram Relay), which solves NAT for every player without Axcenity running anything.
- **Recommendation:** keep the listen server; add Steam as an optional platform layer that the player loads at run time from the developer's own copy of Valve's library ([D2](#d2-steam-is-loaded-at-run-time-from-the-developers-own-library)); carry renet over Steam Networking Sockets ([D3](#d3-steam-networking-sockets-as-a-transport-for-renet)); use Steam lobbies for invites and joining friends ([D4](#d4-lobbies-invites-and-joining-from-the-friends-list)). Games that aren't on Steam keep join links, codes and the relay, now visible to scripts ([SH1](#5-phases)).

## 2. Where things stand

| Item | What exists (`dbd9ea2`) | Gap |
|---|---|---|
| Hosting by a player | `NetworkService:Host(port?, password?)`, `axcenity-player --host`, the editor's Play with several clients. The host's own player is a loopback connection to its own server. Secured, port mapped, on the relay with `--relay`. | None in the model. |
| Telling friends how to join | The host's log prints the join link (`axcenity://join/<address>#<fingerprint>`), the router's outside address and the relay's join code. | Scripts can't read any of them, so a built game can't show them in its menu. MP4 and MP5 both left "copy join link" and "copy join code" in the player's UI. |
| Reaching a host behind a router | Port mapping (UPnP, PCP, NAT-PMP), hole punching, relaying, all through `axcenity-relay`, which someone must run on a public address. | A game can only name a relay with `--relay`; the project can't carry one, so a built game's players never get a code. Axcenity runs no public relay (policy). |
| Identity | `Player.UserId` is a random number per install (`user-id.txt`), and a player's device says it in `Hello`. | Nothing checks it. On Steam it should be the Steam account, checked by Steam. |
| Steam | Nothing: no Steamworks binding, no Steam settings, no lobby, invite or rich presence. Build Game makes per-OS installers that a developer could upload to Steam by hand. | Everything in §3. |
| Host leaving | The game ends for everyone (`ConnectionFailed`), as in most player-hosted games. | Host migration isn't built ([§4](#4-what-stays-pauls-call)). |

## 3. Decisions

[ADR-0054](../../wiki/Architecture/Architecture-Decisions/ADR-0054-Steam-Is-An-Optional-Platform-Layer-Loaded-At-Run-Time.md) records D2 and D3. Each can be changed by Paul; the phases follow them until he does.

### D1. The host stays a listen server; no host-less peer-to-peer

| Option | For | Against |
|---|---|---|
| **A. Listen server (a player's device is the server)** | Built and tested; one authority, so validation, prediction, saves and Scripts work as on a dedicated server; the same game runs on `axcenity-server` unchanged | The host's upload carries every player; the game ends when the host leaves |
| B. Mesh: every device sends its own state to every other | No host to lose | Every device trusts every other (no MP3 checks); Scripts have no server side; N² connections; NAT per pair |
| C. Deterministic lockstep (inputs only) | Tiny bandwidth, no authority | Needs cross-machine determinism, which the policy rules out; one slow device holds everyone back |

**Chosen: A.** "Peer-to-peer" on Steam means each player connects to the host through Steam's network, which [D3](#d3-steam-networking-sockets-as-a-transport-for-renet) adds.

### D2. Steam is loaded at run time from the developer's own library

The Steamworks API is a C++ library from Valve (`steam_api64.dll`, `libsteam_api.so`, `libsteam_api.dylib`) with a flat C interface (`steam_api_flat.h`). It is under Valve's Steamworks SDK Access Agreement, not an open-source license: developers download it from Valve and ship it with their Steam game.

| Option | For | Against |
|---|---|---|
| **A. Load Valve's library at run time (`libloading`), with a small binding of the flat functions Axcenity calls** | One player binary for every game; a game without the library (or not started from Steam) runs exactly as today; Axcenity's repository and releases carry no Valve file; the developer supplies the library they agreed to Valve's terms for | Axcenity owns about 40 function signatures and 6 struct layouts; they're checked against the SDK's headers by a test that runs where the SDK is present |
| B. The `steamworks` crate (steamworks-rs), linked when building | Mature, typed, widely used | Links the library at build time: on Windows the executable won't start without `steam_api64.dll` beside it, so every game would need it, or a second player binary behind a cargo feature; `steamworks-sys` carries Valve's SDK and binaries into the dependency tree and the engine's releases |
| C. `renet_steam` | renet's own Steam transport | Built on B, with the same costs; follows renet's releases |

**Chosen: A.** The binding lives in a new crate, `axcenity-steam` (`crates/steam`), which depends on nothing but `libloading` (ISC, already in the lock file through wgpu). It targets these flat interface versions, those of the Steamworks SDK packaged with steamworks-rs 0.12 (`SteamNetworkingSockets` v012, `SteamNetworkingUtils` v004, `SteamMatchmaking` v009, `SteamFriends` v018, `SteamUser` v023, `SteamUtils` v010, `SteamApps` v008), and refuses a library without them with why. It uses manual callback dispatch (`SteamAPI_ManualDispatch_*`), called once a frame on the main thread, so nothing runs on Steam's threads. A **fake backend** in the same crate (several "Steam accounts" in one process) lets every test run in the cloud without Steam.

When Steam starts:

- **The project names its App ID** (`steam.app_id` in `axcenity.json`; an App ID isn't a secret). Without one, Steam is never loaded.
- **The player looks for the library beside its executable** (a built game) or in the folder `AXCENITY_STEAM_SDK` names (development). Run from a project folder, it sets `SteamAppId` in its own environment so Steam knows the game without a `steam_appid.txt`. A built game started outside Steam asks Steam to start it (`SteamAPI_RestartAppIfNecessary`) unless it's a development build.
- **Steam isn't running, or the library is missing:** the log says why once and the game plays without Steam: hosting and joining fall back to addresses, links and codes.
- **The editor never starts Steam** (it would show as playing the game). Testing on Steam runs the player on the project folder.

### D3. Steam Networking Sockets as a transport for renet

renet is transport-agnostic: a connection is fed packets and asked for packets to send. Today that's netcode over UDP or the in-memory loopback (`transport.rs`). A Steam connection becomes a third link:

- **The host** opens a peer-to-peer listen socket (`CreateListenSocketP2P`, virtual port 0) and accepts connections as their status callback arrives. Each becomes a renet connection with an id of its own; renet's packets go both ways as unreliable, unbuffered Steam messages, and renet keeps its own channels, reliability and budgets, so nothing above the transport changes.
- **A player** connects to the host's SteamID (`ConnectP2P`). Steam finds the route: a direct path when one opens, otherwise **Steam Datagram Relay**, Valve's relay network, which Steam games use at no cost. No ports are opened or forwarded, and no Axcenity relay is needed.
- **Security:** Steam encrypts and authenticates these connections and tells the host which Steam account is on each, so the token port (MP4) isn't used on Steam. The `Hello` handshake still runs inside, so versions, passwords and `MaxPlayers` refuse with today's wording.
- **Identity:** on a Steam connection the host takes `UserId` from the connection, not from `Hello`: the Steam account ID (the 32-bit part of the SteamID64, which fits a Luau number exactly; a SteamID64 doesn't). Saves therefore follow the Steam account. `DisplayName` is the player's Steam name.
- **A game hosted under Steam listens on Steam only** by default: no UDP game port, no router mapping and no firewall prompt. A project setting (`steam.also_direct`) also opens the UDP port, for LAN parties or players without Steam.

### D4. Lobbies, invites and joining from the friends list

A **Steam lobby** is how friends find a host. Hosting under Steam creates one (friends-only by default; `steam.lobby` "FriendsOnly", "Public" or "InviteOnly"), with `MaxPlayers` members, and puts the game's name, version and network protocol and the host's SteamID in its data. Then:

- `NetworkService:InviteFriends()` opens the Steam overlay's invite dialog for the lobby.
- A friend who accepts an invite, or picks **Join Game** in their friends list (the host's rich presence `connect` is `+connect_lobby <lobby>`), joins automatically: in a running game through Steam's join-request callbacks, or by starting the game with `+connect_lobby <lobby>`, which the player reads from its arguments.
- Joining a lobby checks its data first, so another game or version is refused with the handshake's wording before any connection; then it connects to the host's SteamID ([D3](#d3-steam-networking-sockets-as-a-transport-for-renet)). Leaving the game leaves the lobby; the lobby ends with the host.

`NetworkService:Join` also takes `steam:<SteamID64>` (a host directly) and `steam-lobby:<id>`.

### D5. What scripts get, with and without Steam

- `NetworkService:GetJoinInfo()` returns what other players join with, for a menu to show: `{ Address, PublicAddress, Link, Code, SteamLobby }` (each `nil` when it doesn't apply), and `NetworkService.JoinInfoChanged` fires when one of them arrives (the router's answer and the relay's code come a moment after hosting).
- `NetworkService.SteamRunning` (read-only): whether this device is on Steam.
- `NetworkService:InviteFriends()`: Steam's invite dialog (an error without Steam).
- `axcenity.json` gains `multiplayer.relay` (a relay a game carries, used when `--relay` isn't given) and a `steam` section (`app_id`, `lobby`, `also_direct`).
- Blocks gain "invite Steam friends" (SH4).

## 4. What stays Paul's call

- **Host migration** (another player becomes the host when the host leaves). Collaborate does this for editing (Collaborate 2.0), but for a game it means moving the server's whole state, including running Scripts, to another device. Most player-hosted games end the session instead; this plan keeps that.
- **A public relay for games that aren't on Steam.** Steam games get Valve's. The policy keeps Axcenity from running one.
- **Steam dedicated servers** (`ISteamGameServer`, the server browser) for `axcenity-server`. Not needed for player-hosted games.
- **A public lobby browser** (`NetworkService:FindSteamGames()`, like `FindLanGames`), achievements, stats, Workshop and voice chat. They fit the same crate when asked for.

## 5. Phases

One PR per phase against `main`, opened in merge order. Each updates `docs/architecture/networking.md`, `wiki/Engine-Systems/Networking.md` and this file's status.

| Phase | What | Tested where |
|---|---|---|
| SH0 | This plan and ADR-0054 | — |
| SH1 | **Join info for scripts, a relay in the project.** `NetworkService:GetJoinInfo()`, `JoinInfoChanged`, `multiplayer.relay` in `axcenity.json`. | Cloud |
| SH2/SH3 | **Steam loaded at run time, and games over Steam** (one PR: the crate was written with its networking). `crates/steam`: finding and loading the library, `SteamAPI_InitFlat` with its error, manual dispatch, the user's SteamID and name, rich presence, launch arguments, Networking Sockets; the fake backend; layout checks; the `steam` project section (`app_id`, `also_direct`); the player starting Steam. The Steam link in `transport.rs`, hosting and joining over Steam, UserId from the connection, `steam:<id>`. | Cloud (two fake accounts in one process); **PC and Mac** with Steam and two accounts |
| SH4 | **Lobbies and invites.** Lobby with data, the overlay and `InviteFriends`, join requests in a running game and `+connect_lobby` at start, rich presence `connect`, the lobby check, `steam-lobby:<id>`, `SteamRunning`. | Cloud (fake); **PC and Mac** |
| SH5 | **Shipping on Steam.** Project Settings' Steam section, Build Game copying the library from the SDK folder named in the editor's settings (never a project), development builds, the guide, the hand-check list. | Cloud; **PC** builds and runs one |

**Hand checks:** [§7](#7-hand-checks).

## 6. Results

### SH1: join info and a relay in the project (cloud container, 2026-11-30)

[networking.md](../architecture/networking.md#lua-and-blocks). `NetworkService:GetJoinInfo()` and `JoinInfoChanged`; `multiplayer.relay` in `axcenity.json` for the player and `axcenity-server` when `--relay` isn't given.

| Test (`net` `tests.rs`) | Result |
|---|---|
| A secured host over UDP; a LocalScript listening to `JoinInfoChanged` | Fires on the first frame with the network address and port and the join link with the fingerprint; a second game joins with that link; stopping fires it again with everything nil |
| A LAN host | An address, no link |
| A host on a relay | `Code` is the code as people read it (`K7Q-M2P`), `Link` goes through the relay |
| Hosting in memory (single-player, Play) | Nothing |

### SH2/SH3: games over Steam (cloud container, 2026-11-30)

[networking.md](../architecture/networking.md#steam). `crates/steam` (the flat C API through `libloading`, every `unsafe` line in `ffi.rs`), `Server::start_steam`, `Client::join_steam`, `steam:<SteamID64>`, `steam.app_id` and `steam.also_direct` in `axcenity.json`, the player starting Steam before its window.

| Test | Result |
|---|---|
| `net` `steam_tests.rs`: Alice hosts on fake Steam, Bob joins with `steam:<her id>` | Both see "Alice" and "Bob"; Bob's UserId on the host is his account ID, taken from the connection (his device sent 0); no UDP port; `GetJoinInfo().Link` is `steam:<id>` |
| Joining an account that isn't hosting | `ConnectionFailed`: "Nobody is hosting on that Steam account." |
| `MaxPlayers` 1 | Refused with the handshake's "The game is full" |
| The host stops | Bob is told "The server closed the connection." and doesn't try to rejoin |
| A player leaves; a connection cut by Steam | Gone from the host's Players; the cut one rejoins the same host |
| `also_direct` | One host takes Bob over Steam and Carol (no Steam) over UDP |
| `steam` `tests.rs` | Library found beside the game, in an SDK folder or its `redistributable_bin/<platform>`; no library and a file that isn't one each say why |

Found on the way: the UDP socket's `send_packets` takes every connection's packets from renet and drops those that aren't its own, so a host with both Steam and UDP players lost the Steam ones' packets. `Server::flush` now sends Steam's and the loopback's first.

Not run in the cloud: loading Valve's real library (`sdk_tests.rs`, with `AXCENITY_STEAM_SDK` set). The struct layouts were checked against the `steamworks-sys` 0.12 crate's bindgen layout tests for Windows, Linux and macOS instead. That run, and real Steam between two computers, are hand checks (above).

### SH4: lobbies and invites (cloud container, 2026-11-30)

[networking.md](../architecture/networking.md#steam). A host on Steam makes a friends-only lobby naming the game, version and host; rich presence `connect` lets friends Join Game; `InviteFriends()` and the "invite Steam friends" block open the overlay's invite dialog; `steam-lobby:<id>`, invites accepted in a running game and `+connect_lobby <id>` at start join through the lobby; `NetworkService.SteamRunning`.

| Test | Result |
|---|---|
| `net` `steam_tests.rs`: Alice hosts; a LocalScript waits for `JoinInfoChanged` | The link becomes `steam-lobby:<id>`; the lobby's data names "Castle" and Alice; her `connect` is `+connect_lobby <id>`; `InviteFriends()` opens the dialog for it |
| Bob joins `steam-lobby:<id>` | Enters the lobby, then joins Alice; his own `connect` points at the same lobby |
| Alice stops (Bob doesn't rejoin) | Both leave the lobby, which ends; neither shows a game to join |
| Bob, hosting his own game, accepts Alice's invite | Stops hosting and joins Alice |
| A lobby of "Tower", then of version 2.0 | Refused with why, before any connection (the host never sees Bob) |
| A lobby that's gone; `steam-lobby:castle`; no Steam | Each says why |
| `steam` `tests.rs`, `player` `watch.rs` | `+connect_lobby` lines and arguments; the fake lobby's owner, data, full and gone |

Not checked in the cloud: Valve's real lobby calls and callback offsets, the overlay, and Steam starting the game from an invite. These are the hand checks.

### SH5: shipping on Steam (cloud container, 2026-11-30)

[export.md](../project/export.md), [networking.md](../architecture/networking.md#steam), the guide `documentation/learn/multiplayer.md`. Project Settings > Multiplayer and Steam (relay, App ID, "Also host by address"); Settings > External tools > Steamworks SDK; Build Game copying the target's library and writing `steam_appid.txt` for Development builds; the player starting a build with that file where it is.

| Test | Result |
|---|---|
| `editor` `build_game.rs`: a game on Steam built for Windows, macOS and Linux from a fake SDK folder | Each target gets its own library beside the executable (`Contents/MacOS` on a Mac); Development writes `steam_appid.txt` with the App ID (`Contents/Resources` on a Mac), Release doesn't; with no SDK the build finishes with a note naming the setting |
| `editor` settings `multiplayer.rs` | The App ID typed is a whole number or nothing; anything else says why and isn't saved |
| `project` `tests.rs` | The relay and Steam are saved in `axcenity.json` and taken out when unset |
| `steam` `tests.rs` | Each system's library is found in an SDK's `redistributable_bin/<system>` |
| `editor` docs tests | The new guide reads, its sample opens and the learning path still covers the engine |

Not checked in the cloud: a real build on Windows started from Steam, which is the last hand check.

## 7. Hand checks

On Paul's PC (Windows) and Mac, with two Steam accounts (one signed in on each), App ID 480 ("Spacewar", Valve's test app) until the game has its own, and the Steamworks SDK downloaded from partner.steamgames.com. Nothing here needs benchmarks.

1. **The SDK's library binds.** On the PC, `AXCENITY_STEAM_SDK=<sdk folder> cargo nextest run -p axcenity-steam` runs `sdk_tests.rs`: every function the crate calls is in Valve's library, and Steam starts (or says why). Do the same on the Mac.
2. **Settings.** In the editor, Settings > External tools > Steamworks SDK: Browse to the SDK; the page says it found Windows', macOS' and Linux' libraries. Project Settings > Multiplayer and Steam: type 480; `axcenity.json` gets `"steam": {"app_id": 480}`.
3. **Steam starts.** Run the `part` sample with `steam.app_id` 480 from the editor's folder on each computer: the log says `Steam: signed in as <name> (account <id>), App ID 480`. With Steam closed it says `warning: playing without Steam: Steam isn't running…` and the game still plays.
4. **Host and join by invite.** Host on the PC (`--host`); the log says "Steam lobby ready". From a block or script call `InviteFriends()` (or Shift+Tab, View Friends, Invite); accept on the Mac: it joins and both play. No Windows Firewall prompt on the PC.
5. **Join Game from the friends list.** With the PC hosting, the Mac's friends list shows Join Game on the PC's account; it joins.
6. **Start from an invite.** Close the Mac's game; invite again; accepting starts it and it joins (`+connect_lobby`).
7. **Refusals.** Change the Mac's copy's version in `axcenity.json` and join: refused with "Version mismatch…" before connecting. Quit the host: the Mac says "The server closed the connection."
8. **Also by address.** With `"also_direct": true`, a third copy without Steam joins the PC by address while the Mac is in over Steam.
9. **A built game.** File > Build Game for Windows with the Development profile: `steam_api64.dll` and `steam_appid.txt` are beside the game, and it starts by double-click and signs in. Build Release: no `steam_appid.txt`; double-clicking asks Steam to start the game (with App ID 480 Steam starts Spacewar, which is expected).

