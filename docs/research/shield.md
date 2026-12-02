# Axcenity Shield: audit and security design (Phase 0)

Paul's brief of 2026-12-01 asks for **Axcenity Shield**, a built-in multiplayer security and anti-cheat subsystem, in phases 0 to 11, with a review after each. This file is **Phase 0**: the audit of what the engine has today, the threat model, the trust boundaries of each hosting model, and the proposed design. **Paul approved it on 2026-12-01** with every recommendation in §9 (Q1: peer-to-peer means the P2P transports under one host; Q2: host migration stays out of Shield; Q3–Q8 as recommended). The decision is [ADR-0057](../../wiki/Architecture/Architecture-Decisions/ADR-0057-Shield-Is-A-Policy-Layer-Over-The-Existing-Server-Authority.md).

Audited at `f48c8b9` (main, 2026-12-01). File references are to that commit.

## 1. Summary

- **Most of Shield's foundation already exists, scattered.** Multiplayer readiness (MP3, MP4, MP6a), R21 and the engineering audit (EA07) built rate budgets (`net::limits`), movement checks with strikes (`net::ownership`, `net::movement`), player identity (`net::identity`), secured connections (`net::secure`), message size and depth bounds, flags (`Players.PlayerFlagged`) and kicks. What's missing is the layer above them: one place that owns the thresholds, lets developers configure them and declare legitimate mechanics, records structured evidence, and decides enforcement. **Shield should be that layer, not a second set of checks.**
- **The engine is already server-authoritative in the way that matters most.** Replication goes one way (server to players). A joined device can send the server only: its character's and owned parts' motion, numbered moves (MP6a), NetworkEvent/NetworkFunction calls, Ability activations, chat, console lines and stream requests (`handshake::Message`, `game.rs` `receive`). A modified client can't create Instances, change properties, give itself items or damage anyone directly. **The real attack surface is the motion it reports, the arguments it puts in NetworkEvents, and the volume of what it sends.**
- **Peer-to-peer and host migration don't exist, by an earlier decision.** "Peer-to-peer" today means the *transport*: Steam P2P sockets, hole-punched UDP and the relay. Authority is always one server: `axcenity-server` or a player's game acting as a listen server ([player-hosted-multiplayer.md](player-hosted-multiplayer.md) D1 rejected a host-less mesh). When a listen server's host leaves, the game ends. **The brief's peer-to-peer and host-migration items need a decision from Paul** (§9, Q1 and Q2). My recommendation is to treat peer-to-peer as "P2P transport with one player as the host" and to leave host migration out of Shield.
- **A player-hosted game can't be protected from its host.** The host runs the server in their own process and can change anything. Shield on a listen server protects the host and other players from *clients*. It can't stop the host cheating, and the docs will say so plainly.
- **Identity is the weakest link for enforcement.** A `UserId` is proved per server by an Ed25519 key, trust on first use (`net::identity`). A banned player who deletes `player-key.p8` gets a new `UserId`. Steam IDs are stronger. Bans are only as strong as the identity behind them; Shield will record how each player's identity was proved and say so.
- **Proposed shape**: one new crate, `crates/shield` (`axcenity-shield`): pure logic (policy, events, evidence, detection, enforcement decisions), depending only on `serde`. It doesn't know about Instances, sockets or Lua. `net` asks it for decisions where today it uses constants. A `ShieldService` game system in `gameplay` gives server Scripts the API. The server and the player own one `Shield` each (no global state). Telemetry and ban files are written on a thread of their own.
- **The Standard profile is exactly today's behaviour.** Existing games keep the same thresholds and kicks, so Phase 1 to 4 can land without changing any game.

## 2. Architecture audit

### 2.1 What exists, by area

| Area | Where | What it does | Shield's use |
|---|---|---|---|
| Transport | `net/src/transport.rs` | renet 2.0.1 channels over UDP (`renet_netcode`), an in-memory loopback, or Steam Networking Sockets (`Link::Steam`, `SteamListen`) | Unchanged. Shield sits above it |
| Secured connections | `net/src/secure.rs`, ADR-0026 | TLS token port on the game port, certificate pinned by fingerprint (join links) or trust on first use (`known-servers.json`); then netcode's encrypted, authenticated packets with its replay window; 30 tokens a minute per IP | Session authentication and replay protection are already here in secured mode. Shield records which mode a session is in and can require it |
| Unsecured modes | `--host --lan`, `axcenity-server --insecure`, editor Play, the loopback | No tokens, no verified identity | Profiles decide whether these are allowed |
| Handshake | `net/src/handshake.rs` | `Hello` (protocol, class-defaults fingerprint, game, version, password, `UserId`, rejoin key), bounds (`MAX_HELLO_BYTES` 4096, name 32 chars, password 128 bytes), `admit`, `MaxPlayers` | Protocol version validation exists. Phase 7 adds a game-content hash here |
| Identity | `net/src/identity.rs` (R21.3, EA07-1) | Per-install Ed25519 key; proof signed over the server certificate's fingerprint and the `UserId`; per-server `KeyStore` (trust on first use); Steam accounts on Steam; unverified players can't run console commands | Every security event carries the player's identity and how it was proved. Bans key on verified identities |
| Sessions and rejoin | `net/src/session.rs`, `game.rs` | `Host`, `Join`, rejoin keys (MP2), 60 s of rejoin tries | Reconnect tests in Phase 4 |
| Rate budgets | `net/src/limits.rs` (MP3a) | Token buckets per player for bytes, remote calls, chat, console, stream requests and datagrams; a drop flags the player | Becomes Shield's network rate policy: the same buckets, budgets from the profile |
| Malformed input | `handshake.rs`, `wire.rs`, `MAX_TABLE_DEPTH` 32, `decode_fuzz_tests.rs` (R21.20) | Unreadable, server-only and too-deep messages dropped and flagged; 100,000 damaged copies per decoder in tests | Phase 4 extends the fuzzing to Shield's new messages |
| Reliable backlog | EA07-14 | Big updates split into 1 MiB parts; snapshot over 48 MiB refuses the player | Memory bounds on the sending side already exist |
| NetworkFunction backlog | `script/src/remote.rs` (EA07-5) | At most 32 unanswered questions per function per player; more flags the player | A Shield network rule |
| Character motion | `net/src/ownership.rs` (`CharacterCheck`, Phase 66), `net/src/movement.rs` (MP3b) | Per packet: speed from the Avatar's `WalkSpeed`/`RunSpeed` plus 15%, jump from `JumpHeight`, never more than 30 units at once; through walls (anchored parts, Terrain); too long in the air; seats out of reach; moves the server made itself recognised (`applied`), SplineFollower carriers allowed; refused moves are corrected and cost strikes (40, 4 a second forgiven), out of strikes flags once a second | Phase 2's movement validation. These checks already read game state, so a script that raises `WalkSpeed` or teleports a character is legitimate today. Shield makes the constants a policy and adds developer exceptions (flight, dashes, custom movers) |
| Owned assemblies | `ownership.rs`, `script/src/ownership.rs` | A device moves the assemblies it owns (`SetNetworkOwner`, Auto, VehicleSeat); the server holds them still and places them where the owner says, at most 400 units a second | Phase 2 physics validation. Owned parts have no wall check today |
| Server-moved characters | `net/src/predict.rs` (MP6a, ADR-0029) | `Players.CharacterAuthority = "Server"`: numbered moves from input, paid from a real-time allowance (0.5 s ahead at most); the device can't place its character at all | The strongest movement protection. Enhanced and Strict profiles recommend or require it |
| Abilities | `gameplay/src/ability.rs` | Activation over the network names an Ability; the server checks it's the player's, its cost, cooldown and tags | Already server-authoritative. Shield records refused activations |
| Health and damage | `gameplay/src/health.rs` | `TakeDamage`, `Heal`, `Died` on the server; a client changing its replica's Health changes nothing on the server | Damage authority exists. What's missing is validating the *claims* that make a server script deal damage (hits) |
| Tools and inventories | `gameplay/src/tool.rs`, `tool_system.rs` | Inventories are Instances on the server; `Activated` fires on the device from its input; the game sends a NetworkEvent if the server should act | No item can be made by a client. Duplication and economy exploits come from game scripts trusting NetworkEvent arguments |
| Lag compensation | `script/src/lag.rs` (Phase 81) | `workspace:Raycast` with `CompensateFor`, one second of history | Phase 2 hit validation uses it |
| Kicks and flags | `game.rs` `flag`, `KICK_FLAGS` 5 a minute, `--kick-flags`; `Player:Kick`; `Players.PlayerFlagged(player, reason)` | Flags carry a reason string; kicks after 5 in a minute | Phase 5 and 6 turn flags into structured events and kicks into an enforcement policy. `PlayerFlagged` stays |
| Console | `script` `ConsoleService.AllowedUserIds` | Only verified players on the list may run commands | Admin overrides in Phase 6 use the same rule |
| Chat | `script/src/chat.rs` | Budget, `filter_chat` | Out of scope (moderation of words, not cheating) |
| Replays | `net/src/replay.rs` | Server-side recording of the world, exact playback | Phase 5's harness can store the world beside recorded inbound messages |
| Lua sandbox | `script/src/sandbox.rs`, `docs/scripting/sandbox.md` | Allowlisted environment per script, read-only libraries, no bytecode, memory limit, watchdog; two interpreters, client and server | Server Scripts are the developer's code. ClientScripts on a player's device are untrusted by definition. Shield's API is server-side only |
| Game packaging | `project/src/packed.rs` (`.axgame`), `docs/project/export.md` | A versioned archive with zstd checksums; build report has a hash of the game file; Mac apps signed ad hoc; nothing else signed | Phase 7: content hash in the handshake and an optional developer signature |
| Engine release signing | `crates/release`, `crates/updater` (minisign) | The engine's own release manifests are signed and verified | Pattern for signed Shield rule updates (Phase 10) |
| Logging and telemetry | `server/src/output.rs` (`--log-format json`, `event` field for join, leave, kick, flag, refusal), `server/src/stats.rs` (`--stats`), `server/src/health.rs` (`--health`), the player's `latest.log` | Line logs; no stored evidence | Shield writes events through the same output and into its own files |
| Audit log pattern | `collab/src/audit.rs` (C10) | JSON lines in the host's data folder, rotated at 1 MiB, last 500 in memory | Copied in shape for Shield's enforcement history |
| Data folders | `platform` crate, `axcenity-server --data` | Server keys, saves, replays and certificate live outside the project | Bans and evidence go here, never in the project |
| Frame order | `sim` `Schedule`, `docs/architecture/frame-loop.md` | `Network::receive` first, `Network::send` last; the server's steps in `axcenity_sim` | Shield's checks run inside `receive`; its per-frame detection step goes after scripts |
| Bots | `server/src/bots/` | Headless players over real UDP; `--cheat speed|noclip|fly|seat`, `--flood tokenless|silent|junk|spam|deep`, `--churn` | Exploit simulation for every phase |
| Tests | `net` (about 170 unit tests in 24 test files), `server/tests/*.rs` (real binary), `relay` tests, `scripts/nat-lab.sh` | — | Shield's tests follow the same split: pure unit tests in `shield`, integration tests in `net` and `server/tests` |

### 2.2 Gaps the audit found

1. **Constants, not policy.** Every threshold above is a `const` (`TOLERANCE` 1.15, `TELEPORT_DISTANCE` 30, `ASSEMBLY_SPEED` 400, `STRIKES` 40, `KICK_FLAGS` 5, each budget in `limits::budget`). The only knobs are `--kick-flags` and `Players.CharacterAuthority`.
2. **No developer exceptions.** A game with flight, a grappling hook or a jetpack must either move the character from the server (which works today because server moves are recognised) or turn flags off. There is no "this player may fly for 5 s" or "this mover may go 200 units a second".
3. **Flags are strings.** `PlayerFlagged(player, reason)` and a log line are all a detection leaves. No category, rule, observed and expected values, severity, confidence, or stored evidence.
4. **Kicks only.** No bans, no warnings, no restrictions, no audit history, no reversal.
5. **NetworkEvent arguments aren't checked by the engine.** In engines with this scripting model, trusting a NetworkEvent's arguments ("BuyItem(price)", "Damage(target, 9999)") is the most common exploit class. The engine bounds their size and rate but not their meaning.
6. **Owned parts have only a speed check**, no wall check.
7. **No game-content check.** A player's device runs its own unpacked copy of the game, including ClientScripts. The server doesn't know whether it matches.
8. **No peer-to-peer authority model and no host migration** (by decision, see §1).
9. **Identity can be re-made at will** outside Steam, so a durable ban needs Steam or a future account (R19).
10. **Axcenity Hub doesn't exist yet.** [online-services.md](online-services.md) (R19) is a design for an optional website and one `online` client crate; nothing is built.

## 3. Dependency map

Today's crates that Shield touches, and where the new pieces go (dashed: new).

```mermaid
flowchart TB
  core[core<br/>World, Instances]
  physics[physics<br/>queries, raycasts]
  script[script<br/>Luau runtime, NetworkService, Players]
  gameplay[gameplay<br/>Health, Tools, Abilities]
  net[net<br/>transport, handshake, limits,<br/>ownership, movement, identity]
  steam[steam]
  sim[sim<br/>frame schedule]
  server[server<br/>axcenity-server, bots]
  player[player]
  editor[editor]
  project[project<br/>axcenity.json, .axgame]
  shield[[shield<br/>policy, events, evidence,<br/>detection, enforcement]]:::new
  shieldsvc[[gameplay::ShieldService<br/>Luau API]]:::new

  script --> core
  gameplay --> script
  net --> script & core & physics & steam
  net -.-> shield
  shieldsvc -.-> shield
  gameplay --- shieldsvc
  sim --> script & gameplay
  server --> net & sim & project
  player --> net & sim & project
  editor --> net & sim & project
  server -.-> shield
  player -.-> shield
  editor -.-> shield
  project -.->|shield.json schema| shield
  classDef new stroke-dasharray: 5 5
```

`shield` depends on `serde` and `serde_json` only (both already in the workspace). It doesn't depend on `core`, `net` or `script`, so it builds and tests in seconds, the dedicated server's no-window rule holds, and nothing can form a cycle. `net` gives it facts (how far a character moved, in how long, whether the path went through a wall) and gets decisions back.

## 4. Hosting models as they really are

| Model | How it runs today | Who holds authority | What the transport proves |
|---|---|---|---|
| **Dedicated server** | `axcenity-server`, headless, secured by default (`--insecure` to turn off), optionally behind the relay | The server process, run by the developer or whoever they give the game to | Secured: server identity by certificate fingerprint, each packet encrypted and authenticated with a replay window, players' `UserId` proved by key (or by Steam) |
| **Player-hosted** | A player's game with `NetworkService:Host`, `--host`, Steam lobbies; the host's own player is a loopback connection to its own server | The host player's process | Same as dedicated when secured or over Steam. `--host --lan` is unsecured |
| **"Peer-to-peer"** | Not a separate model. Steam P2P sockets, hole punching and the relay are ways to *reach* a player-hosted server | Still the one host | Same as player-hosted. There is no message from one client to another: everything goes through the host |

The brief asks not to assume transport support means secure hosting support. It doesn't here: the transport is peer-to-peer, the authority isn't.

## 5. Trust boundaries

### 5.1 Dedicated server

```mermaid
flowchart LR
  subgraph untrusted[Untrusted: each player's computer]
    c1[Player device<br/>replica World, ClientScripts,<br/>unpacked game files]
  end
  subgraph transport[Transport: authenticated, encrypted when secured]
    tls[TLS token port<br/>identity proof]
    nc[netcode packets<br/>replay window]
  end
  subgraph trusted[Trusted: the server operator's machine]
    net[net: decode, bounds, budgets,<br/>motion checks]
    sh[Shield: policy, events,<br/>detection, enforcement]
    world[World, Scripts, physics, saves]
    data[(data folder: keys, bans,<br/>evidence, saves)]
  end
  c1 --> tls --> net
  c1 --> nc --> net
  net --> sh
  net --> world
  sh --> data
  world -->|one-way replication| nc
```

Everything right of the transport is trusted. Everything a player's device says is a claim: Shield's job is to check claims and keep evidence.

### 5.2 Player-hosted (listen server)

```mermaid
flowchart LR
  subgraph untrusted[Untrusted: joining players]
    c1[Player device]
    c2[Player device]
  end
  subgraph hostbox[Host player's computer: trusted by the host only]
    hp[Host's own player<br/>loopback, never checked]
    net[net + Shield]
    world[World, Scripts]
  end
  c1 --> net
  c2 --> net
  hp --> world
  net --> world
  world -->|replication| c1 & c2
```

Two boundaries: the host checks joining players exactly as a dedicated server does, but the joining players have to trust the host completely. The host's process can change the World, read server-only storage, turn Shield off and edit any evidence it keeps. Shield on a listen server can still help the *other* players by keeping its evidence on their side where it concerns them (Phase 3, "evidence preservation where supported"), but nothing a client keeps can prove the host cheated, because the host decides what the world is.

### 5.3 Peer-to-peer (transport) under one host

Same as 5.2. Relays and Steam's network only carry bytes: netcode's encryption is end to end, and the relay never sees the game (`crates/relay/CLAUDE.md`). The extra boundary is the relay or Valve's network, which can drop or delay packets but can't forge or read them in secured mode.

### 5.4 Host-less mesh (not built; for Q1)

If Paul chooses a real host-less mode, every device runs the simulation and trusts every other. Signed messages prove *who* said something, not that it's true. The only checks possible are cross-checks between peers (do two observers agree on where a player was?) and reputation, and a group of cheaters can out-vote an honest player. This would also need a second networking mode beside the server model, which the brief's rule 5 ("do not duplicate networking infrastructure") and D1 of the player-hosted plan both argue against.

## 6. Threat model

### 6.1 What we protect

Game state on the authority (positions, health, inventories, currencies, scores), the fairness of a match, the server's availability, players' identities and saved data, and the evidence and ban records themselves.

### 6.2 Who attacks

| Adversary | Can | Can't (with secured connections) |
|---|---|---|
| **A1 Modified client** (memory editor, edited game files, a script injector) | Send any well-formed message the protocol allows; lie about its motion; fire any NetworkEvent it can reach with any arguments; read everything replicated to it (wallhacks, ESP) | Change server state directly; read ServerScripts or ServerStorage; impersonate another player's verified identity |
| **A2 Custom network client** (a bot written against the protocol) | All of A1, faster; malformed and oversized packets; floods | Same |
| **A3 Network attacker** (on path) | Drop, delay, replay packets; flood the port | Read or forge packets (netcode AEAD + replay window); steal a session (keys per connection). On `--insecure`/`--lan`: can do both |
| **A4 Malicious host** (player-hosted) | Anything to the game they host | Affect other servers, or verified identities elsewhere (proofs are bound to the server's fingerprint) |
| **A5 Ban evader** | Make a new key (new `UserId`) outside Steam | Reuse a Steam account that's banned |
| **A6 Third-party script** (a Toolbox model with a server Script) | Run as server code: anything a Script can | — (a supply-chain problem, not an anti-cheat one; Q7) |
| **A7 Insider / mistaken admin** | Mass-kick or ban by a bad rule or a typo | — after Phase 6's safeguards |

### 6.3 Threats, what stops them today, and what Shield adds

| Threat | Adversary | Today | Gap | Shield phase |
|---|---|---|---|---|
| Speed hack, teleport | A1, A2 | `CharacterCheck` speed and 30-unit cap, corrections, strikes | Fixed tolerances; small speed-ups under 15% pass by design | 2 (policy, exceptions), 5 (statistical detection over time) |
| Noclip | A1, A2 | `movement::through_wall` | Owned assemblies unchecked | 2 |
| Fly | A1, A2 | `IN_THE_AIR` | No legit-flight exception | 2 |
| Vehicle or owned-part abuse | A1 | 400 u/s cap | No wall check, no per-game limits | 2 |
| Forged NetworkEvent arguments (damage, purchase, duplication) | A1, A2 | Size, depth and rate bounds only | Meaning unchecked | 2 (argument schemas, hit validation, ledger), 8 (API) |
| Firing too fast, ignoring cooldowns | A1 | Abilities checked; NetworkEvents by rate budget only | Per-action cooldowns are each game's code | 2 |
| Wallhack / ESP (reading replicated state) | A1 | Streaming limits what is sent when on | Everything replicated is readable | Out of reach for a non-invasive design; streaming and interest management are the only real fix (noted, not in Shield) |
| Aimbot / triggerbot | A1 | — | Input looks legitimate | 5 (statistical rules a game can opt into; low confidence, never alone for bans) |
| Malformed / oversized packets | A2 | Bounds, fuzzing | New messages must keep it | 4 |
| Floods, slot holding | A2, A3 | Budgets, tokens, 30 tokens/min/IP, kick after flags | Per-IP abuse detection across connections | 4 |
| Replay of packets | A3 | netcode replay window (secured) | Unsecured modes | 3, 4 (profiles refuse unsecured joins) |
| Spoofed identity | A2 | Key proof, TOFU per server, Steam | Unsecured modes; re-made keys | 3, 6 (identity strength recorded on every ban) |
| Version / protocol mismatch | A2 | `PROTOCOL_VERSION`, class defaults | — | 4 (recorded as events) |
| Edited game files | A1 | — | No check | 7 (hash in handshake, signed builds; evidence only) |
| Cheating host | A4 | — | Can't be fixed without a trusted server | 3 (documented limit; a profile can refuse to run ranked modes on a listen server) |
| Ban evasion | A5 | — | No bans | 6 |
| Mass false enforcement | A7 | — | — | 6 (rate caps on enforcement, evidence thresholds, dry run) |
| Evidence tampering | A4, A7 | — | — | 5, 6 (append-only files with a hash chain on dedicated servers; can't stop the machine's owner) |

## 7. Proposed design

### 7.1 Crate and modules

The brief's seven logical modules become **modules of one crate**, not seven crates. The workspace's convention is one crate per system (`net`, `relay`, `steam`, `collab`), split only where a dependency boundary needs it (`render-types`, `blocks-runtime`). Seven crates would add seven `Cargo.toml`s, seven hakari entries and cross-crate visibility rules for code that is a few thousand lines and has one dependency.

| Brief's module | Where | Contents |
|---|---|---|
| shield-core | `crates/shield/src/{lib,policy,event,evidence,context}.rs` | `Shield`, `Policy` (versioned), `Profile`, `Category`, `Severity`, `Confidence`, `SecurityEvent`, `Evidence`, `PlayerRef` (connection, `UserId`, how identity was proved), `SessionRef` (hosting model, secured or not), `Decision`, `ShieldError`, rule registration |
| shield-authority | `crates/shield/src/authority/` (envelopes, limits, ledger) + `net` (facts from the World) | Movement envelopes with exceptions, part and force limits, cooldowns, argument schemas, item and currency ledger checks |
| shield-detection | `crates/shield/src/detection.rs` | Scores per player and category with decay (what `Strikes` and "5 flags a minute" are today), thresholds, cooldowns, rule versions |
| shield-network | `crates/shield/src/network.rs` + `net` | Budgets (today's `limits::budget` table moves here), protocol and session checks as events |
| shield-integrity | `crates/shield/src/integrity.rs` + `net::handshake` | Content hashes and signature checks as evidence (Phase 7) |
| shield-enforcement | `crates/shield/src/enforcement.rs`, `bans.rs` | Policy from events to actions, ban records, audit history, reversals, mass-action caps |
| shield-telemetry | `crates/shield/src/telemetry.rs` | A bounded channel to a writer thread; JSON-lines files with retention; a `Sink` trait for the server's log output and, later, the Hub |

`net/src/limits.rs`, the constants in `ownership.rs`/`movement.rs` and `game.rs`'s `flag` keep their place but read their numbers from the `Shield` they're given, and report through it.

### 7.2 The central interface

```rust
// crates/shield/src/lib.rs (sketch; names settled in Phase 1 with tests first)
pub struct Shield { policy: Policy, rules: Rules, detection: Detection,
                    enforcement: Enforcement, telemetry: Option<Telemetry> }

impl Shield {
    pub fn new(policy: Policy) -> Result<Shield, ShieldError>;          // validated
    pub fn check(&mut self, at: Moment, who: &PlayerRef, claim: &Claim) -> Decision;
    pub fn report(&mut self, at: Moment, event: SecurityEvent);          // a check made elsewhere
    pub fn step(&mut self, at: Moment) -> Vec<Action>;                   // decay, enforcement due
    pub fn status(&self, who: &PlayerRef) -> PlayerStatus;
}

pub enum Decision { Allow, Correct(Correction), Reject(Reason) }        // + events recorded
pub enum Claim { Moved { .. }, PartMoved { .. }, Remote { .. }, Hit { .. },
                 Transfer { .. }, Datagram { bytes }, Custom { rule: RuleId, .. } }
```

- **No global state**: the host that runs a server (`axcenity-server`, the player while hosting, the editor's Play) owns one `Shield`, as it owns one `Network`. Tests make as many as they like.
- **Synchronous and deterministic checks**: `check` does no I/O and takes the host's clock as an argument, so the same inputs always give the same decision (the replay harness in Phase 5 depends on this). It runs on the frame thread because it must answer before the move is applied.
- **Isolation from the simulation**: everything slow (files, the Hub) goes through `telemetry`'s bounded channel to a thread. A full channel drops and counts, never blocks. Detection keeps fixed-size state per player.
- **Graceful when parts are missing**: no `shield.json` means the Standard profile; telemetry that can't open its folder logs once and keeps checking; a rule that errors is reported and treated as Allow (fail open for the game, never crash a match), and the error is an event of its own.

### 7.3 Configuration

`shield.json` at the project root (packed into the game, so the dedicated server and listen hosts read the same file; thresholds aren't secrets), with `format_version`, the profile, per-category overrides and rule switches. Project Settings edits it (Phase 9). The server adds `--shield-profile`, `--shield-dry-run` and `--shield-data` (defaulting into `--data`). A bad file refuses to start a server with a clear message (a silent fallback could quietly weaken a game) and is shown in the editor's Asset Check.

### 7.4 Profiles

Profiles set defaults; a developer's own policy and exceptions always win (the brief's requirement).

| Profile | Meaning |
|---|---|
| **Basic** | Protocol, bounds and rate budgets only; movement checks correct but never kick |
| **Standard** (default) | Exactly today's numbers and the 5-flags-a-minute kick, so no existing game changes |
| **Enhanced** | Standard, plus: unsecured joins refused except on a LAN, structured evidence stored, game-content hash asked for, server-moved characters recommended (a warning when `CharacterAuthority` is `Client`) |
| **Strict** | Enhanced, plus: unverified players refused, `CharacterAuthority = "Server"` required, ranked or "strict" sessions refuse to run on a listen server, bans need evidence from two independent rules |
| **Custom** | Whatever `shield.json` says |

### 7.5 Evidence and events

Each event carries what the brief lists: session ID, player (connection, `UserId`, identity strength: Steam, key-verified, unverified), category, rule ID and version, time (game clock and UTC), game-state context (positions, the Instance involved, the relevant properties), observed and expected values, severity, confidence, and retention (keep until, or forever while a ban cites it). `Players.PlayerFlagged(player, reason)` keeps firing with the same reason strings; the new `ShieldService.PlayerDetected(player, evidence)` carries the whole record.

### 7.6 Enforcement

Detection and enforcement are separate: rules make events, the enforcement policy turns accumulated events into actions (log, notify admins, warn, restrict an action, quarantine, kick, temporary ban, permanent ban). Safeguards: a permanent ban needs high-confidence evidence from at least two independent rules (never a client integrity result alone); a cap on enforcement actions per minute per server, past which Shield stops acting and alerts; dry-run mode that records what it would have done; every action in an append-only history with who or what decided it; bans expire, can be reversed with a reason, and say how the player's identity was proved.

### 7.7 Luau API (Phase 8 sketch, adapted to Axcenity's names)

`game:GetService("ShieldService")` (like `NetworkService`, `SaveService`, `ReplayService`). Server Scripts: `SetProfile`, `AllowMovement(player, limits, seconds)`, `ExpectTeleport(player)`, `ProtectEvent(networkEvent, schema)`, `ValidateHit(...)`, `RecordTransfer(...)`, `GetEvidence(player)`, `Warn/Restrict/Kick/Ban` through the enforcement policy, `PlayerDetected` and `ActionTaken` signals. ClientScripts get nothing that changes anything (a read-only "am I restricted" at most). Turning Shield off or editing evidence is not in the Luau API at all; those are `shield.json` and the server's command line, so a Script can't lower protection at run time below what the file allows.

## 8. Existing systems that need changes

| System | Change | Phase |
|---|---|---|
| `Cargo.toml` (workspace) | Add `axcenity-shield`; `cargo hakari generate` | 1 |
| `net/src/limits.rs` | Budgets from `Shield`'s policy; drops reported as events | 1, 4 |
| `net/src/ownership.rs`, `movement.rs` | Constants from policy; exceptions; owned-part wall check; events with observed and expected values | 2 |
| `net/src/game.rs` (`flag`, kicks) | Flags become events; kicks through enforcement; `Network` holds a `Shield` handle | 1, 5, 6 |
| `net/src/handshake.rs` | Content hash and Shield handshake fields (`#[serde(default)]` in the JSON greeting so old engines still get a reason); `PROTOCOL_VERSION` bump | 4, 7 |
| `net/src/session.rs` | Bans checked at admission; identity strength exposed | 3, 6 |
| `script` (`network.rs`, `remote.rs`) | Hook for NetworkEvent argument schemas before handlers run | 2, 8 |
| `gameplay` | `ShieldService` game system | 8 |
| `server/src/main.rs`, `output.rs` | Flags above; events in the JSON log; dry run | 1, 5, 6 |
| `server/src/bots/cheat.rs` | New cheats per validation category (forged hits, teleports with exceptions, duplication) | 2 onwards |
| `project` | `shield.json` schema, packed with the game | 1 |
| `editor` | Project Settings > Multiplayer > Security; a Security panel with live events, dry run and simulated exploits | 9 |
| `editor/src/build_game` | Content hash in the build report (exists) written into the game for the handshake; optional developer signing key | 7 |
| Docs and wiki | `docs/architecture/shield.md` topic file, Learn guide, Networking wiki page, ADR-0057, changelog | every phase |

Nothing in `render`, `physics`, `core`'s data model or the Lua sandbox needs to change.

## 9. Open questions

Each has my recommendation. Q1 and Q2 change what the brief delivers, so they were Paul's: he approved all eight recommendations on 2026-12-01.

1. **Q1. What does "peer-to-peer" mean for Shield?** (a) The existing P2P transports with one player as host: Shield's peer items become authenticated peers (exists), sequence and replay checks (netcode has them; Shield records failures), and documented limits. (b) A new host-less mode where every device simulates. **Recommend (a)**: (b) is a second networking model, against D1 of the player-hosted plan and the brief's own rule 5, and it can't be made secure without a trusted party.
2. **Q2. Host migration.** It doesn't exist for games. Building it means moving the server's whole state, including running Scripts, to another device. **Recommend**: out of Shield's scope; Shield's Phase 3 defines what it would need (evidence and bans handed over, a new host re-checked) so it's ready if host migration is built later as its own project.
3. **Q3. One crate or seven.** **Recommend one crate** with the seven modules (§7.1).
4. **Q4. On by default?** **Recommend on, with Standard equal to today's behaviour**, so no game changes when Phase 1 lands and every game gets the evidence and configurability as they arrive.
5. **Q5. Bans for unverified players.** Unsecured games can't identify anyone. **Recommend**: bans need a verified identity; for unverified players only session kicks and per-address cool-downs.
6. **Q6. Hub.** Axcenity Hub isn't built; R19 plans one optional `online` crate for all services. **Recommend**: Phase 10 defines Shield's side (export format, signed rule bundles verified with the same minisign scheme as engine releases) and waits for the website before any hosted part.
7. **Q7. Third-party server scripts** (Toolbox models with Scripts). They're the developer's code once inserted, so Shield can't sandbox them from itself. **Recommend**: out of scope; note that only `shield.json` and the server's command line can lower protection.
8. **Q8. Wallhacks.** A non-invasive design can't stop a client reading what it's sent. **Recommend**: out of scope for Shield; mention streaming as the mitigation.

## 10. Phase plan as PRs

| Phase | PRs (each with tests first) | Tested where |
|---|---|---|
| 0 | This file, ADR-0057 | — |
| 1 | `shield` crate: types, policy parsing and validation, events, evidence, registration, profiles (Standard = today); `net` reads budgets and constants from it; `shield.json` | Cloud |
| 2 | 2a movement and owned parts (exceptions, owned-part walls); 2b NetworkEvent schemas, cooldowns, hit validation with lag compensation; 2c item and currency ledger checks; bots cheats for each | Cloud (bots over real UDP) |
| 3 | Hosting profiles, session identity strength, listen-server limits, refusing unsecured joins by profile | Cloud; PC and Mac for a two-computer Steam check |
| 4 | Network events, per-address abuse, protocol events, fuzzing of every new message, reconnect cases | Cloud |
| 5 | Detection scores, cooldowns, rule versions, evidence files, the replay harness | Cloud |
| 6 | Enforcement policy, bans, history, reversals, caps, dry run | Cloud |
| 7 | Content hash, signed builds, handshake | Cloud; PC for a built game |
| 8 | `ShieldService`, definitions, docs | Cloud |
| 9 | Editor Security section | Cloud screenshots; PC look |
| 10 | Export format and signed rule bundles; hosted parts wait for the website | Cloud |
| 11 | Measurements with bots at 8, 32 and 64 players on S10k and the crowd scene; adversarial pass | Cloud and PC |

## 10a. Phase 1 as built (2026-12-01)

Phase 1 landed as planned: the `shield` crate, `net` reading its budgets and kick count from the policy and reporting every flag, and `shield.json` packed with a game and read by the dedicated server, the player and the editor's Play. What it does now: `docs/architecture/shield.md`. Differences from section 7:

- `TELEPORT_DISTANCE`, the speed tolerance and strikes stay constants in `net::movement`: Phase 2 moves them into the policy with the movement rules that use them, and with tests that change them.
- Enhanced and Strict profiles parse and validate, but their `requirements` aren't enforced until Phase 3 (section 10e). A host that loads one logs each requirement it doesn't enforce yet.
- The engine's own checks report with `Shield::report` (they need the World and physics); `Shield::check` and registered rules are for game and later Shield rules.
- Rule names in a policy that no rule has are listed by `Shield::settings_for_unknown_rules`; hosts don't warn about them yet, since no game rules can register before Phase 8.

## 10b. Phase 2a as built (2026-12-01)

Movement and owned parts, as planned in section 10. What it does now: `docs/architecture/shield.md` ("Movement exceptions").

- `shield.json`'s `movement` section holds what were constants: the speed tolerance, teleport distance, owned-part speed, strikes and how fast they're forgiven. Standard keeps every old number.
- The audit's gap 2 (no developer exceptions): `MovementAllowance { speed, fly, through_walls }` for a set time, and one expected teleport, per player. Both are recorded as evidence and never count against a player. Their Luau API is Phase 8, so for now they're reachable from Rust (`Network::allow_movement`, `Network::expect_teleport`).
- The audit's gap 6 (owned parts had only a speed check): `movement.owned_part_walls` checks an owned part's path with the character's wall check. It's on in Enhanced and Strict and off in Standard, because Standard is the old behaviour. A game turns it on with one line.
- Every movement flag's event now says what was seen against what was allowed, with the path, part or seat.
- `axcenity-bots --cheat teleport` jumps 40 units ten times a second and is kicked.
- Not done here: a bot that owns a part and drives it through a wall needs a game that gives a bot a part (`SetNetworkOwner`). The owned-part wall check is tested on `CharacterCheck` directly instead.
- Found while building: a device that teleports only now and then (twice a second, say) is corrected every time but never flagged, because Standard forgives 4 strikes a second. It gains nothing, since each teleport is put back. A game that wants such a device flagged lowers `strikes_back_per_second`.

## 10c. Phase 2b as built (2026-12-01)

NetworkEvent schemas, cooldowns and hit validation with lag compensation. What it does now: `docs/architecture/shield.md` ("Network events", "Hits").

- Schemas live in `shield.json` rather than only in a Luau API, so a game is protected without writing code. Phase 8's `ProtectEvent` will add to them at run time.
- An event is named by its full name, and the engine's own names apply: `SharedStorage.Shop.Buy`, not `ReplicatedStorage`. A schema naming nothing in the game is warned about.
- A cooldown is a bucket of 2 that refills one per cooldown. Network jitter can bring two fires together, but a stream is held to the cooldown's pace.
- Hits on a player's character are judged against `Shield`'s per-frame history. The rewind is half the measured round trip plus `motion::DELAY`, capped by `hits.max_rewind_seconds`. Other targets are judged where they are, with room for their speed. There is no line-of-sight check yet.
- Refused hits and events flag at most once a second. Only flags are kept as evidence, as for budgets.
- Cost: each hosting frame records one position per player and drops gone targets. With no `events` in the policy, delivering a message costs one emptiness check.
- Not done: line of sight for hits; checking server-to-client messages. Bots for forged hits and wrong arguments come with Phase 8's Luau API, which games will call.

## 10d. Phase 2c as built (2026-12-01)

Item and currency ledger checks. What it does now: `docs/architecture/shield.md` ("Currencies and items").

- The ledger watches the World rather than asking games to call a ledger API. A modified client can't write a server's values, so a forged gain or copy always comes from a game Script believing an event. Watching the balances and items catches it whichever event the game trusted, and works from `shield.json` with no code. Phase 8's Luau API adds `AllowGain` at run time.
- Checks run in `Network::send`, before anything is sent, so no device is sent a refused balance or a copy. `send` now takes the World mutably to put balances back and destroy copies.
- A currency is a Player attribute or a Value in the stats Folder, the two places games keep one. A gain over the rate is cut to what was allowed. A balance over `max` is cut to it. Spending is never limited.
- `starting_seconds` covers a save that loads a moment after the balance appears. Only the first gain in it is free; the bot test found that letting every gain through for 10 seconds gave a forger 10 free seconds.
- Items need a game-chosen id attribute (a serial). Copies are found by id among what players hold; the one held before stays.
- `axcenity-bots --cheat forge` fires every NetworkEvent in SharedStorage with a million and the first Tool it holds. On a game that believes both, it's held back and kicked within seconds, while honest bots are untouched.
- Cost: with no `ledger`, one emptiness check a frame. With one, a lookup per player and currency, and a walk of each player's and character's descendants for items.
- Not done: copies outside players' hands; a currency kept somewhere other than the two places above; trades between two players checked as one exchange (each side's balance is checked on its own).

## 10e. Phase 3 as built (2026-12-01)

Hosting requirements: the `requirements` that Enhanced and Strict carried since Phase 1 are enforced. What it does now: `docs/architecture/shield.md` ("Hosting requirements").

- The decision is pure (`Requirements::check_join` on `JoinFacts { link, verified }`), so every case is tested without sockets. `net::transport::Server::link_of` says how a connection came: Steam, the host's own process, secured (directly or relayed, both with a token), or unsecured from the local network or further.
- The check runs in `Host::greet`, after `identity::identify` and before a stale connection is dropped or the Welcome is sent, so a refused player never touches the game or another player's session.
- A relayed player's address is private (`fd61:7872::/32`) but stands for anyone, so it's the internet, not the local network.
- The host's own process always joins, so editor Play and `--host` keep working under Strict.
- `server_moved_characters` sets `Players.CharacterAuthority` rather than refusing a game that doesn't, since MP6a's server movement already exists and needs nothing else from the game.
- Refusals are Info evidence with outcome Rejected: kept for the host, never a step towards a kick.
- The "not enforced" log line from Phase 1 is gone; a host now logs what its profile requires, and an unsecured host warns when its profile will refuse players.
- Not done here: the two-computer Steam check (PC and Mac). Listen-server limits beyond these requirements (a host can still change its own world) stay a documented limit of player hosting.

## 10f. Phase 4 as built (2026-12-01)

Network abuse and protocol events. What it does now: `docs/architecture/shield.md` ("Network abuse").

- The audit found handshake refusals were only log lines, unsecured UDP had no per-address limit (only the secured token port did), and leaving cleared a player's flags, strikes and ledger. A cheater could leave and rejoin every few seconds and never reach 5 flags; with the ledger, each rejoin also gave a fresh free "starting" gain. `axcenity-bots --cheat rejoin` showed it: never kicked before this phase, kicked within seconds after.
- Refused joins carry a rule (`handshake::Refusal::rule`) and are kept as Info evidence with the address. Silent connections are now logged and kept too.
- The cool-off decision is pure (`AddressGuard` in `shield`); the host owns one and asks it at each new connection and each refusal. Standard keeps the old behaviour (no cool-off); Enhanced and Strict turn it on.
- Carry-over is keyed by a proved UserId only. Keying by address would let one cheater taint a household or a test machine's honest players, and an unproved UserId can be claimed by anyone.
- Decoders were already fuzzed (`decode_fuzz_tests`, R21.20). This phase adds end-to-end fuzzing through a hosted game, and a damaged `shield.json`.
- Cost: one map lookup per new connection, and per refusal; nothing per frame. Carry-over is one map operation per join and leave.
- Not done: the token port doesn't consult the cool-off (it has its own per-address limits); a cool-off isn't shared between servers or kept across a restart (Phase 6's bans are where that belongs).

## 10g. Phase 5 as built (2026-12-01)

Detection and evidence files. What it does now: `docs/architecture/shield.md` ("Detection and evidence files").

- The audit found flags throttled in three places with three copies of "1 second" (`session.rs`'s `FLAG_EVERY`, `movement.rs`'s, and `game.rs`'s `event_flags` for events, the ledger and hits), every rule written as `RuleId::new(name, 1)` at its call site, a `ThreadSink` no host used, and replays nothing checked.
- Throttling is now one decision, `Shield::flag_due`, keyed by player and reason as before (so Standard flags exactly as often), with the interval from the rule's setting. The session only collapses a frame's flags; movement strikes keep their one count across a player's moves so Standard's pace is unchanged.
- The score is weighed and kept in `shield` (`score.rs`), never read by enforcement, so no profile's kicks change. A half-life rather than a window: a score says how much and how recently, a window only how many.
- Versions are data (`catalogue.rs`), so raising one is one line. The pin test in `net` fingerprints what each rule counts, including the movement checks' constants, so a change that isn't paired with a raised version fails.
- Evidence files go through the existing telemetry thread; the only new I/O is in `telemetry.rs` (written through, bounded by a 64 MiB file cap and a 4,096-event queue). Retention removes only `shield-*.jsonl` files, by last write.
- The replay harness reuses `Playback` and `CharacterCheck` as they are. A recording holds the server's world, not the device's claims, so what it can show is the moves a policy would refuse between recorded positions; Run, the game's exceptions and server-made moves aren't recorded (documented as limits).
- Cost: one map lookup per flag (flags are at most a few a second a player); one `pow` per counted event; a file line per event on the telemetry thread. Nothing per frame.
- Not done: a player-hosted game doesn't write evidence files yet (the editor's Play and the player keep evidence in memory); the score isn't shown to Scripts; the replay harness checks characters, not owned parts or the server-moved characters of `CharacterAuthority = "Server"`.

## 10h. Phase 6 as built (2026-12-01)

Enforcement policies and bans. What it does now: `docs/architecture/shield.md` ("Enforcement and bans (Phase 6)").

- The audit found one enforcement rule (`kick_after_flags` in `flag_window_seconds`), the address cool-off kept by the host's `AddressGuard` but not seen by the token port (so a cooled-off address still got tokens), no notion of a ban anywhere, and evidence files nothing read back.
- The ladder is data (`enforcement.steps`): each step is a penalty taken at a number of flags (of one category, if it says) or a risk score, once a window. `kick_after_flags` stays a separate rule, so Standard, Basic and Custom (no steps) decide exactly as before; the pin test and `standard_still_kicks_a_spammer_at_its_fifth_flag_and_bans_no_one` hold that.
- Safeguards are in `Shield`, not the host, so every host gets them: a ban needs a proved identity (key, Steam or the host's own player) or it becomes a kick; a ban for good needs High or Certain flags from two different rules or it becomes a kick; a cap on actions a minute holds the rest back with one note a minute; a dry run decides and records everything and does nothing.
- Every action, by policy or by hand, is a `shield.action` event in the evidence with what decided it and the events it counted; lifting a ban is one too. A ban is never deleted: lifting it records who, when and why.
- Bans are a JSON file in the server's data folder, written atomically (a `.writing` file, then a rename). One that doesn't read stops the server, because an empty list would let every banned player back in. The token port and the host share one `TurnAway` (a mutex held for one lookup), so a banned or cooled-off address gets no token and a banned UserId is refused at its join, both with why.
- History reads the evidence files on a console thread, filtering lines by UserId before parsing, at most 1 GiB, so a big folder can't stall the server.
- Cost: one window scan of a player's flags per flag (a few a second at most), a mutex lookup per token request and per join, a file write per ban change. Nothing per frame.
- Not done: a player-hosted game (the editor's Play and the player) keeps bans in memory only and has no console for them; Scripts can't read or make bans yet (Phase 8); a ban by UserId on an unsecured server is not enforceable (the UserId isn't proved), so the console refuses it and suggests the address; an address range ban is only as good as the player's address (VPNs, shared addresses).

## 10i. Phase 7 as built (2026-12-01)

Content hash, signed builds, handshake. What it does now: `docs/architecture/shield.md` ("Game content and signed builds").

- The audit found the handshake checking protocol, class defaults, game name and version, and nothing about the game's files; Build Game's report hashing the game file (which differs between a project folder and a build, since builds can leave texture sources out and set the console); `ring` already in `net` for player keys (Ed25519, SHA-256), and `sha2` already in the workspace; a packed game's format with no room for a signature.
- The hash covers what a game runs, not the bytes it ships: scripts (block scripts as their Lua), the world and levels, the manifest without `developer_console`, data and UI files. So a host running from a project folder and a player running a cooked Release build agree, which a hash of the `.axgame` couldn't. Media is left out on purpose (cost and cooked-only builds); the report says so.
- `Hello.content` is a defaulted JSON field, so older engines join older and newer hosts as before: a `PROTOCOL_VERSION` bump would have refused every older engine for an optional field. The check sits with the other requirements (`Requirements::check_join` refuses, `note_join` notes), after the connection and identity checks.
- Signing uses `ring`'s Ed25519 as player keys do; the developer key lives beside the player key, never in a project. The signature is one file added to the packed game after packing (`project::add_to_game`), outside what the hash covers.
- A signature requirement in `shield.json` would ride inside the files it vouches for, so the requirement is the operator's: `axcenity-server --require-signed-by <key>`. The player only warns, because it has nothing better to compare with.
- Cost: hashing the scripts and data once at load (text files; milliseconds for the samples); one string compare per join.
- Not done: the editor's switch for signing (Phase 9); media in the hash; a server checking a player's signature (it would be the device's claim, like the hash).

## 10j. Phase 8 as built (2026-12-01)

`ShieldService` for server Scripts. What it does now: `docs/architecture/shield.md` ("Scripts: ShieldService").

- The audit found `Network::allow_movement`, `expect_teleport`, `allow_gain`, `validate_hit`, `restrict_player` and `ban` with no Script callers; services that change the host queue requests in Lua app data for the host's network step (`NetworkService`, `ReplayService`); side-only APIs refused by `sides::check`; `Players.PlayerFlagged` fired from `Network::flag_with`, the one place ladder actions are carried out.
- One implementation: the service queues `ShieldRequest`s and the host calls the existing `Network` methods. Orders go to a new `Shield::order`, which builds the same `Decided` the ladder does (by `script`) and runs `carry_out`, so the identity, two-rule, cap and dry-run safeguards are the ladder's code, not a copy. The proposal's "through the enforcement policy and its safeguards" is read that way: a Script decides the step, Shield decides whether it may be taken.
- `ValidateHit` judges against the host's position history, which lives in `Network`, so it can't answer inside the call: it pauses the script until the frame's network send, as `FindLanGames` and `RequestStreamAroundAsync` do. The proposal had it synchronous.
- Standing is shared into the Scripts' interpreter rather than read live (the interpreter can't reach `Network`), only once a Script has asked for the service, and then on new evidence or once a second: zero cost for games without it, and at most a player count of small copies a second for games with it.
- ClientScripts get nothing, not even the read-only `IsRestricted` the proposal allowed: it would mean replicating a player's restriction to their device, and their own device learning it gains them nothing a ClientScript needs.
- Nothing that lowers protection exists in the API; unknown members and any assignment are errors that say so.
- Not done: a Script's own rules registered with Shield (custom rule IDs from Luau); a Script reading other sessions' history.

## 10k. Phase 9 as built (2026-12-02)

The editor's Security section. What it does now: `docs/architecture/shield.md` ("The editor's Security section").

- The audit found the project's settings in Settings > This project (`app/settings.rs`, one section a system, saved as typed), Build Game's profiles readable but never written by the editor, and `Policy::parse` as the only checker of `shield.json`. The section is a page of its own beside This project, because the policy has more to it than a section of that page holds in a 260-point column.
- One checker: the editor never builds a `Policy` itself. `PolicyDraft` writes the setting into the file's JSON and `Policy::parse` reads the whole file back; the editor shows whatever it refuses. Writing into the JSON (not `Policy::to_json`) keeps the profile's defaults as defaults, so a developer's file stays small and a later profile change still applies where they set nothing.
- "Nothing in it can silently weaken a check" is `weakened(before, after)`: it compares the two policies the change makes, not the change, so a profile switch, a removed step and a hand-edited number are judged the same way. Tightening says nothing.
- The proposal's "schemas and cooldowns": an event's argument kinds and optional marks are edited as words, and limits stay in the file and survive edits that keep the kind. A full schema editor would be most of the page for something few events need.
- Signed builds went on this page, not the Build Game menu: it's a security choice, and the menu has no room for a switch on each profile.
- Deviation: the evidence view during Play reads the play server's in-memory evidence, not a file: the editor's Play doesn't write evidence files.
- Not done: editing budgets, movement numbers, rules' settings and argument limits on the page; following a running server's evidence file.

## 10l. Phase 10 as built (2026-12-02)

Exports and signed rule bundles. What they do now: `docs/architecture/shield.md` ("Exports and signed rule bundles").

- The audit found:
  - bans keyed by UserId with how it was proved;
  - key-proved UserIds that are trust-on-first-use per server (`net/src/identity.rs`);
  - evidence in `shield-*.jsonl` files;
  - minisign already used for release manifests (`minisign-verify`, with `minisign` as a dev-dependency);
  - an Ed25519 developer key for builds.

  Bundles use minisign, as Q6 recommended. The developer key stays for games: a bundle is an operator's or a community's, signed offline with the minisign tool they may already use for releases.
- Deviation: only Steam bans are imported. The proposal said "only bans of proved identities", but a key proves a UserId only on the server that saw it, so a `Key` ban from elsewhere could fall on someone else here. Address bans stay out too: addresses change hands.
- A bundle may only tighten (your answer to Phase 9's question). `RuleBundle::apply` reuses `weakened`, so the loosening rules are those the Security page already uses, and there's no flag to let a bundle loosen.
- Exports aren't signed. The SHA-256 of each part in the manifest catches damage and a careless edit. Anyone writing a whole new file could make one, so `bans import` stays a console command the operator types, with a list of what it took and left out.
- Deviation: `history` doesn't read exports. Another server's evidence names its own UserIds, which for key-proved players aren't this server's.
- The Security page's bundle view reads a bundle the developer picks with a key they type. It shows what a server would do, since in the editor there's no server running a bundle.
- Not done:
  - downloading bundles and uploading exports (they wait for the Hub);
  - reputation shared between games;
  - a rollback check on bundles. An older bundle still only tightens.

## 10m. Phase 11 as built (2026-12-02)

Measurements and the adversarial pass. What they do now: `docs/architecture/shield.md` ("What Shield costs and what it stops"); numbers: `docs/benchmarks.md` ("What Shield costs").

- The audit found:
  - `axcenity-bots` with its `--cheat` and `--flood` modes;
  - `scripts/net-scale.py`;
  - `--stats` with each step's time but nothing for Shield's checks, which run inside the Network step;
  - S10k and the crowd scene from `axcenity-test`. The crowd scene is the graphics reference scene, whose players get no character, so the harness plays a copy where they do.
- Shield's time is a timer around the checks it governs (`Network::take_shield_time`), printed by `--stats` (`shield_ms`). No `--shield-cost` flag was needed.
- `scripts/shield-cost.py run` checks both targets. `pass` runs the adversarial table. Both are standard-library Python, like `net-scale.py`.
- Found and fixed, each with a test:
  - **A slow or hitching game falling off a map was flagged and kicked**, under every profile, Standard included. The engine steps a frame at most 0.1 s, so such a game falls slower than the server's clock. Paul chose to let games down to 2.5 frames a second fall: the fall after a jump's top counts at a quarter of the server's clock (`SLOWEST_FALL`). Hovering is moved back after about 1.3 s instead of 0.75 s.
  - **An honest player who reached a seat a moment after another player took it was flagged at once.** A seat in reach that someone else holds now costs one strike, so it's never a flag alone. A seat out of reach or `Disabled` still flags at once.
- The cloud container (4 vCPUs) can't play 64 bots and a server at once: at 64 the bots' own frames starve, and frame times swing by 50% between identical cases. Its numbers show no honest flags at any size, and Shield's own checks at about 0.6 ms a frame at 8 players and 2 ms at 64. The two targets are checked on Paul's PC (16 cores).
- Strict moves players' characters on the server (MP6a). That, not Shield's checks, is most of what Strict costs. The run's "Strict-client-moved" case keeps Strict's checks with devices moving their characters, to tell the two apart.
- The desktop run (64 players, three repeats a profile) found two more honest-bot flags in the crowd scene, both fixed with tests: characters thrown sideways far below the map (`movement::below_the_world`) and a stalled server's bunched moves (`ownership::LONGEST_STALL`). It also found Strict far over the 5% target at 64 players, all of it server-moved characters; that is Paul's call, not a Shield change.
- Paul chose to make server-moved characters cheaper. A `perf` profile of a Strict server at 32 players put half its frame in the players' motion senders, so two cuts there (each sends exactly what it did): one read of a moved part a frame for every player (`motion::MotionStates`), and ordering only the parts a player's budget can pay for. In the container, at 32 players, S10k's Strict frame fell from 44 to 55 ms to 24 to 26 ms, and Standard's from 44 to 18 to 24 ms. `server_load_bench.rs` times a host with 64 in-process players: at 60 frames a second Strict costs what Standard does, so the desktop's gap is frames running over while each player's moves pile up. The desktop re-run decides the 5% target.
- The desktop re-run after those cuts (64 players, three repeats): the crowd's Strict frame equals Standard's (11.6 ms each, was +85%); S10k's Strict is +68% (37.2 against 22.1 ms, was +270%). One honest bot was kicked "through a wall" in the crowd: its body slipped into the Beacon, a ball at chest height between the heights its controller's walking probes look at, so nothing stopped it on its device, while the server checked its root's path. The wall check now also needs the path at one of those heights to go through (`movement::character_through_wall`, rule version 2), with a test that a wall the probes meet is still refused. The server tests then caught the `noclip` bot slipping through: it sinks feet first, so once its root reached the floor every probe was under it. The probes look sideways only, so the up and down part of the root's path still decides alone (a test sinks through the floor).
- PR #753 also made server-moved characters' raycasts cheaper (each part's own state kept between rays, by its revision) and query filters (ancestors looked up instead of a set of descendants). The desktop re-run on it (64 players, three repeats, median frames): S10k Standard 13.7 ms (was 22.1), Strict 15.6 (was 37.2, now +13%), Strict-client-moved 13.6; crowd Standard 9.1 (was 11.6), Strict 10.1 (+11%), Strict-client-moved 8.9. Strict's p99 on S10k fell from 54 to 110 ms to about 26. Strict is still over the 5% target.
- That run kicked one more honest bot "through a wall" in the crowd: the server had its root a little way inside the Spotlight, a lamp between its feet and its head, and refused every fall out of it, so it was held there until kicked. The wall check now follows the controller in both directions (rule version 3): across, the root's path and a level path at one of the walking probes' heights; up or down, over where it went, the feet's path when falling and the head's when rising. A lift or anything else that moved in the last `STILL_FOR` (2 s) is somewhere else on the device by the player's latency (a lift turning back rises into feet the device still has going down: the ping-pong lift test), so for a moving part the root's path alone decides, as before (`movement::StillParts`, by each part's `motion_revision`; a part placed but never moved after, `PLACED_MOVES` at most, stays put from the start). Tests: falling out of a lamp, sinking through the floor, the lift.
- The desktop re-run on #756 and #760 (the motion senders went through all 10,000 parts for one player in twenty, as a Strict server on S10k revises a little over one part in nine a frame; now only past half), 64 players, three repeats, median frames: S10k Standard 13.2 ms, Strict 14.2 (+7.7%, was +13%), Strict-client-moved 13.5 (+2.8%); crowd Standard 8.6, Strict 10.2 (+18%), Strict-client-moved 9.4 (+8.9%). No honest bot was flagged. Strict-client-moved does what Standard does plus Shield's checks (about 1 ms), and its three crowd runs spread from 8.8 to 9.7 ms, so a few percent is within this harness's noise. What Strict still costs over Standard is the server stepping every character's controller. Paul accepted that cost (2026-12-02): the speed work for Phase 11 ends here, and the gap is a documented limitation.
- Not done: no new rules. The pass found that under Strict a device's own moves of its character do nothing but leave no evidence; recording them would be a new rule, and is proposed rather than built.

## 11. Limitations Shield will document

- A listen server's host can do anything; Shield protects them from clients, not clients from them.
- Signatures prove who sent something, never that it's true.
- Client integrity results can be faked; they never cause a permanent ban alone.
- Bans are as strong as identity: Steam accounts are strong, per-install keys are not.
- Anything replicated can be read by a modified client.
- Statistical detections (aim, timing) are low confidence by design.
- A falling character is held to a quarter of gravity's pull by the server's clock, so a game as slow as 2.5 frames a second falls unflagged (Phase 11); a cheat can hover at a jump's top for about 1.3 s before it's moved back.
- Under Strict a modified device's moves of its own character have no effect, since the server moves characters, but they leave no evidence either.
- More than 100 units below every anchored part and Terrain, a character's moves across aren't checked (Phase 11: honest characters fell forever and were thrown about); a script that builds anchored parts far below the map should expect the same.
- A server stalling up to a second a frame lets a character go a frame's worth at once (Phase 11).
- Under Strict at 64 players the server moving characters costs 8% (S10k) to 18% (the crowd scene) more than Standard after PRs #745, #753 and #760 (the target is 5%; it was +85 to +270%). That's the server stepping every character's controller, about 1 to 1.6 ms a frame at 64 players; Paul accepted it rather than cut further (2026-12-02).
- Basic and Standard don't compare game content: an edited build plays unseen unless the game asks for Enhanced or Strict.
