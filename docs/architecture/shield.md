# Axcenity Shield

The engine's multiplayer security layer ([ADR-0057](../../wiki/Architecture/Architecture-Decisions/ADR-0057-Shield-Is-A-Policy-Layer-Over-The-Existing-Server-Authority.md); plan and audit: [research/shield.md](../research/shield.md)). It is built in phases. This file says what is there now.

## What it is

- **`crates/shield`** (`axcenity-shield`): plain logic with no engine dependencies. It holds a game's **policy**, records **security events** as evidence, runs **rules** registered with it, and decides **actions** (Phase 1: kicks).
- **One `Shield` per host.** `net::Network` owns one (`Network::shield`, `shield_mut`). The dedicated server, a player hosting, and the editor's Play each have their own. There is no global state.
- **The engine's network checks report to it.** MP3's budgets (`net::limits`) and the movement checks (`net::ownership`, `net::movement`) take their numbers from the policy. Every flag (budgets, unreadable or server-only messages, MP3b's movement checks, seats, NetworkFunction backlogs) is recorded with its rule (`net/src/shield_rules.rs`). Shield then decides whether the player is kicked. `Players.PlayerFlagged(player, reason)` fires as before, with the same reasons.

## The policy: `shield.json`

An optional file at the project's root. Build Game packs it with the game (`project::SHIELD_FILE`), so the dedicated server and a player hosting read the same file. Without it, a game uses the **Standard** profile, which is exactly what the engine did before Shield.

```json
{
  "format_version": 1,
  "profile": "Standard",
  "revision": 3,
  "network": { "budgets": { "remote": { "per_second": 480, "burst": 1200 } } },
  "movement": { "teleport_distance": 60, "owned_part_walls": true },
  "enforcement": { "kick_after_flags": 5, "flag_window_seconds": 60 },
  "evidence": { "keep_events": 1000, "retention_days": 14 },
  "rules": { "game.dash": { "enabled": false } }
}
```

- `format_version` is required (1). A newer one is refused, with a message saying to update Axcenity.
- `profile`: `Basic`, `Standard` (the default), `Enhanced`, `Strict` or `Custom`. The developer's own fields always win over the profile's.
  - **Basic** never kicks for flags. Budgets still drop what's over them, because they keep the server safe.
  - **Standard**: MP3's budgets and 5 flags in 60 s kick.
  - **Enhanced** and **Strict** keep owned parts out of walls (`movement.owned_part_walls`) and add `requirements` (secure connections; Strict also verified identities and server-moved characters). Phase 1 doesn't enforce requirements yet. A host that loads such a policy says so in its log, so the policy never claims more than it does.
  - **Custom** is Standard's numbers, marked as the developer's own.
- `revision`: the developer's own number for this version of the policy. Every event records it.
- `network.budgets.<kind>`: `bytes`, `remote`, `chat`, `console`, `stream` and `datagram`, each `{ per_second, burst }`. Both must be positive and finite, and `burst` must be at least `per_second`.
- `movement` (Phase 2a), each optional:
  - `speed_tolerance`: how much faster than its speed a character may seem to go, for bunched packets. 1 to 4; Standard 1.15.
  - `teleport_distance`: the furthest a character goes across or up in one update, in units. Falling doesn't count. Standard 30; an owned part may go twice it.
  - `owned_part_speed`: how fast a part a device owns may go, in units a second. Standard 400.
  - `owned_part_walls`: whether an owned part's path may not go through anchored parts and Terrain, as a character's may not. Off in Basic, Standard and Custom (the engine didn't check it before Shield), on in Enhanced and Strict.
  - `strikes` (1 to 10,000; Standard 40) and `strikes_back_per_second` (Standard 4): refused moves before the player is flagged, and how fast they're forgiven.
- `enforcement`: `kick_after_flags` (0 never kicks) and `flag_window_seconds` (more than 0, at most a day).
- `evidence`: `keep_events` (1 to 1,000,000 kept in memory) and `retention_days` (at most 3650).
- `requirements`: `secure_connections`, `verified_identity`, `server_moved_characters`.
- `rules.<name>.enabled`: turns a rule off by name.
- **A typo is an error, not a default.** Unknown fields, profiles and traffic kinds are refused, and so are values out of range.
  - `axcenity-server` doesn't start, and says which field is wrong.
  - The player and the editor's Play say why in the log or Output, and host with Standard.
- The server logs the profile when the file changes anything. `--kick-flags n` still overrides `kick_after_flags`, after the file is read.

## Events and evidence

Each event (`SecurityEvent`, one JSON line with `to_json`) has these fields:

- a number;
- the session ID (random per hosting session), with how the session is hosted (`dedicated`, `listen`, `editorplay`) and reached (`secured`, `steam`, `unsecured`, `loopback`) on `Shield::session`;
- the player: connection, `UserId`, name, and how their identity was proved (`host`, `steam`, `key` or `unverified`; `net::Host::identity_of`);
- the category, the rule's name and version (`net.rate.remote@1`), severity and confidence;
- the game clock and the wall clock, which the host gives Shield: checks never read a clock themselves;
- observed and expected values, where the check has them (Phase 2 adds them for movement);
- the game state around the event;
- the outcome (`reported`, `rejected`, `allowed`), the policy's revision, and when the event may be deleted.

The newest `keep_events` stay in memory (`Shield::evidence`: `recent`, `for_user`, `evicted`). A host can write events elsewhere through a `ThreadSink`. Its thread takes events from a bounded channel. If the sink falls behind, events are dropped and counted (`sink_dropped`), and the check never waits.

## Movement exceptions (Phase 2a)

A game with a jetpack, a dash or a ghost power lets one player do more for a while, rather than loosening the policy for everyone:

- `Network::allow_movement(world, player, MovementAllowance { speed, fly, through_walls }, seconds)` (Rust now; `ShieldService:AllowMovement` in Phase 8):
  - `speed` lets the character go that many units a second when it's faster than its controller's.
  - `fly` lets it stay in the air and climb as fast as `speed` (or a jump's launch). When the exception ends it falls from where it was, and hovering is refused again.
  - `through_walls` lets its path, and its owned parts', go through anchored parts and Terrain.
  - Exceptions granted together add up (the faster speed, and whatever either allows). Each lasts more than 0 and at most a day.
- `Network::expect_teleport(world, player, seconds)` lets the character go further than `teleport_distance` once, within at most 60 seconds. It stands where it arrived. A second teleport is refused.
- Both are recorded as `Info` events (`shield.allow-movement`, `shield.expect-teleport`, with the exception's values), so evidence explains a move they let through. They never count towards a kick. A player who leaves loses them.
- The host's own player isn't checked, so an exception for them does nothing. Anything that isn't a Player is an error.

Each movement flag's event says what was seen: `observed` is the distance in one update against `teleport_distance`, the distance or rise against what was left of the character's allowance, or the height against a jump's arc. `context` has the path's `from` and `to`, the owned `part`, or the claimed `seat`.

## Rules

`Shield::register(Box<dyn Rule>)` adds a check for claims of one category. Names are lowercase dotted words of at most 64 characters (`game.dash`), each with a version of 1 or more. A name can be registered once. `Shield::check(at, player, claim)` runs every enabled rule of the claim's category, in the order they were registered:

- The first rule that refuses the claim decides the answer.
- Every refusal is recorded as an event.
- A rule that returns an error lets the claim through. Its error is recorded as `shield.rule-error`, and it never counts towards a kick.

`settings_for_unknown_rules` lists policy settings that name no registered rule, which is probably a typo. The engine's own checks don't register as rules: they need the World and physics, so they stay in `net` and call `Shield::report` instead.

## Enforcement (Phase 1)

A finding above `Info` counts against its player. Shield's own notes about rules don't count. Reaching `kick_after_flags` within `flag_window_seconds` kicks the player and starts the count again. A player who leaves is forgotten. Phase 6 replaces this with the full enforcement policy: warnings, restrictions, bans, history and reversals.

## Tests

- `cargo test -p axcenity-shield`: policy files, invalid policies, profiles (`standard_profile_is_todays_behaviour` pins every Standard number), events and their JSON, evidence, rules, enforcement, telemetry and start-up.
- `net`: `shield_rules` (every flag reason has its own rule), `shield_movement_tests` (Phase 2a: the policy's teleport distance, tolerance and owned-part speed decide; a jetpack, an expected teleport and a ghost exception let a character through and run out; owned parts kept out of walls by policy; evidence with what was seen), `movement` (strikes from the policy) and `multiplayer_tests` (a game's policy changes the remote budget and when flags kick; every flag is evidence; an unenforced requirement is logged).
- `crates/server/tests/shield.rs` runs the real server with a policy and with a damaged one. `tests/operations.rs` kicks `axcenity-bots --cheat teleport` as well as MP3b's cheats.
