# Axcenity Shield

The engine's multiplayer security layer ([ADR-0057](../../wiki/Architecture/Architecture-Decisions/ADR-0057-Shield-Is-A-Policy-Layer-Over-The-Existing-Server-Authority.md); plan and audit: [research/shield.md](../research/shield.md)). It is built in phases. This file says what is there now.

## What it is

- **`crates/shield`** (`axcenity-shield`): plain logic with no engine dependencies. It holds a game's **policy**, records **security events** as evidence, runs **rules** registered with it, and decides **actions** (Phase 1: kicks).
- **One `Shield` per host.** `net::Network` owns one (`Network::shield`, `shield_mut`). The dedicated server, a player hosting, and the editor's Play each have their own. There is no global state.
- **The engine's network checks report to it.** MP3's budgets (`net::limits`) and the movement checks (`net::ownership`, `net::movement`) take their numbers from the policy. Every flag (budgets, unreadable or server-only messages, MP3b's movement checks, seats, NetworkFunction backlogs) is recorded with its rule (`net/src/shield_rules.rs`). Shield then decides whether the player is kicked. `Players.PlayerFlagged(player, reason)` fires as before, with the same reasons, and `ShieldService.PlayerFlagged(player, reason, rule)` with the rule (Phase 8).

## The policy: `shield.json`

An optional file at the project's root. Build Game packs it with the game (`project::SHIELD_FILE`), so the dedicated server and a player hosting read the same file. Without it, a game uses the **Standard** profile, which is exactly what the engine did before Shield.

```json
{
  "format_version": 1,
  "profile": "Standard",
  "revision": 3,
  "network": { "budgets": { "remote": { "per_second": 480, "burst": 1200 } } },
  "movement": { "teleport_distance": 60, "owned_part_walls": true },
  "hits": { "max_rewind_seconds": 0.5, "tolerance": 2 },
  "events": {
    "SharedStorage.Shop.Buy": {
      "args": [
        { "type": "string", "one_of": ["sword", "shield"] },
        { "type": "number", "min": 1, "max": 99, "integer": true }
      ],
      "cooldown_seconds": 0.5
    }
  },
  "ledger": {
    "currencies": { "Coins": { "max_gain_per_minute": 600, "max": 1000000 } },
    "item_id_attribute": "Serial"
  },
  "enforcement": {
    "kick_after_flags": 5, "flag_window_seconds": 60,
    "steps": [
      { "flags": 2, "action": "warn", "message": "Slow down." },
      { "flags": 3, "category": "network", "action": "restrict", "seconds": 30 },
      { "score": 20, "action": "ban", "days": 1 }
    ],
    "dry_run": false, "most_actions_per_minute": 30
  },
  "evidence": { "keep_events": 1000, "retention_days": 14 },
  "rules": {
    "game.dash": { "enabled": false },
    "net.movement.speed": { "flag_every_seconds": 2 }
  }
}
```

- `format_version` is required (1). A newer one is refused, with a message saying to update Axcenity.
- `profile`: `Basic`, `Standard` (the default), `Enhanced`, `Strict` or `Custom`. The developer's own fields always win over the profile's.
  - **Basic** never kicks for flags. Budgets still drop what's over them, because they keep the server safe.
  - **Standard**: MP3's budgets and 5 flags in 60 s kick.
  - **Enhanced** and **Strict** keep owned parts out of walls (`movement.owned_part_walls`), cool off addresses refused too often (`network.cool_off`), and add `requirements` (secure connections and noting players whose game content isn't the host's; Strict also verified identities, server-moved characters and refusing other content). See "Hosting requirements" below. A host that loads such a policy says what it requires in its log.
  - Since Phase 6 both also warn a player at their second flag in a window (still kicked at the fifth) and cap Shield's actions at 30 a minute. **Strict** also bans a proved player for a day when their risk score reaches 15 (about ten Medium flags within minutes: two kicks' worth). No profile bans for good.
  - **Custom** is Standard's numbers, marked as the developer's own.
- `revision`: the developer's own number for this version of the policy. Every event records it.
- `network.cool_off` (Phase 4): `refusals` (0 to 10,000; 0 never cools off), `window_seconds` and `seconds` (each more than 0, at most a day). Off in Basic, Standard and Custom; 10 refusals in 60 seconds turn an address away for 300 seconds in Enhanced and Strict. See "Network abuse" below.
- `network.budgets.<kind>`: `bytes`, `remote`, `chat`, `console`, `stream` and `datagram`, each `{ per_second, burst }`. Both must be positive and finite, and `burst` must be at least `per_second`.
- `movement` (Phase 2a), each optional:
  - `speed_tolerance`: how much faster than its speed a character may seem to go, for bunched packets. 1 to 4; Standard 1.15.
  - `teleport_distance`: the furthest a character goes across or up in one update, in units. Falling doesn't count. Standard 30; an owned part may go twice it.
  - `owned_part_speed`: how fast a part a device owns may go, in units a second. Standard 400.
  - `owned_part_walls`: whether an owned part's path may not go through anchored parts and Terrain, as a character's may not. Off in Basic, Standard and Custom (the engine didn't check it before Shield), on in Enhanced and Strict.
  - `strikes` (1 to 10,000; Standard 40) and `strikes_back_per_second` (Standard 4): refused moves before the player is flagged, and how fast they're forgiven.
- `hits` (Phase 2b): `max_rewind_seconds` (more than 0, at most 2; default 0.5) and `tolerance` (0 to 100 units; default 2). See "Hits" below.
- `events` (Phase 2b): a schema for a NetworkEvent or NetworkFunction, by its full name as `GetFullName` gives it (`SharedStorage.Shop.Buy`, not the old `ReplicatedStorage` alias). See "Network events" below.
- `ledger` (Phase 2c): `currencies.<name>` with `max_gain_per_minute` and `max`, `item_id_attribute`, and `starting_seconds` (0 to 300; default 10). Empty in every profile. See "Currencies and items" below.
- `enforcement`: `kick_after_flags` (0 never kicks) and `flag_window_seconds` (more than 0, at most a day), and since Phase 6:
  - `steps` (at most 32): each `{ flags?, score?, category?, action, seconds?, days?, message? }`. `flags` (1 to 10,000) counts flags within the window, of `category` only when given; `score` (more than 0) is the risk score; with both, both must be reached. `action` is `warn` (with an optional `message`, 1 to 200 characters on one line), `restrict` (needs `seconds`, 1 to 86,400, and `category` `movement` or `network`), `kick`, or `ban` (`days`, more than 0 and at most 3650; left out, for good). A field a step's action doesn't take is refused, and so is `category: "shield"`.
  - `dry_run`: record what would have been done, and do none of it.
  - `most_actions_per_minute` (0 to 10,000; 0 is no cap).
  - None in Standard, Basic and Custom: no steps, no dry run, no cap. See "Enforcement and bans" below.
- `evidence`: `keep_events` (1 to 1,000,000 kept in memory) and `retention_days` (at most 3650).
- `requirements` (Phase 3): `secure_connections`, `verified_identity`, `server_moved_characters`. Off in Basic, Standard and Custom. See "Hosting requirements" below. Phase 7 adds `matching_content`: `"off"` (Basic, Standard, Custom), `"record"` (Enhanced) or `"require"` (Strict); see "Game content and signed builds" below.
- `rules.<name>` (Phase 5): `enabled` (on unless `false`) turns a registered rule off by name; `flag_every_seconds` (0.05 to 3600; 1 unless given, as before Shield) is the least time between two flags the rule raises for the same reason. A name under `net.` or `shield.` must be one of the engine's rules (`shield::ENGINE_RULES`): a misspelt one is refused, since it would quietly change nothing. A game's own rules are named anything else (`game.dash`).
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
- observed and expected values, where the check has them (Phase 2 adds them for movement; since 2026-12-22 a budget run dry, `net.rate.*`, records how many messages or bytes a second the device offered over about the last second, dropped ones too, against the budget's `per_second`: `limits::Limits::rate`);
- the game state around the event;
- the outcome (`reported`, `rejected`, `allowed`), the policy's revision, and when the event may be deleted;
- `score` (Phase 5): the player's risk score once this event counted, on events that count (not information or Shield's own notes). Older lines without it still read.

The newest `keep_events` stay in memory (`Shield::evidence`: `recent`, `for_user`, `evicted`). A host can write events elsewhere through a `ThreadSink`. Its thread takes events from a bounded channel. If the sink falls behind, events are dropped and counted (`sink_dropped`), and the check never waits. `axcenity-server` writes every session's events to a file (Phase 5, below).

## Movement exceptions (Phase 2a)

A game with a jetpack, a dash or a ghost power lets one player do more for a while, rather than loosening the policy for everyone:

- `Network::allow_movement(world, player, MovementAllowance { speed, fly, through_walls }, seconds)` (from Scripts, `ShieldService:AllowMovement`, Phase 8):
  - `speed` lets the character go that many units a second when it's faster than its controller's.
  - `fly` lets it stay in the air and climb as fast as `speed` (or a jump's launch). When the exception ends it falls from where it was, and hovering is refused again.
  - `through_walls` lets its path, and its owned parts', go through anchored parts and Terrain.
  - Exceptions granted together add up (the faster speed, and whatever either allows). Each lasts more than 0 and at most a day.
- `Network::expect_teleport(world, player, seconds)` lets the character go further than `teleport_distance` once, within at most 60 seconds. It stands where it arrived. A second teleport is refused.
- Both are recorded as `Info` events (`shield.allow-movement`, `shield.expect-teleport`, with the exception's values), so evidence explains a move they let through. They never count towards a kick. A player who leaves loses them.
- The host's own player isn't checked, so an exception for them does nothing. Anything that isn't a Player is an error.

Each movement flag's event says what was seen: `observed` is the distance in one update against `teleport_distance`, the distance or rise against what was left of the character's allowance, or the height against a jump's arc. `context` has the path's `from` and `to`, the owned `part`, or the claimed `seat`.

## Network events (Phase 2b)

The engine already limits a message's size, depth and rate (MP3). A schema also checks what it means. This closes the audit's gap 5: "BuyItem(price)" or "Damage(target, 9999)" from a modified client.

- `args` lists each argument in order. More arguments than listed are refused.
- Each argument has a `type`:
  - `any`
  - `boolean`
  - `number`, with `min`, `max` and `integer`
  - `string`, with `max_length` in bytes and `one_of`
  - `vector3`, with `max_length` (1.01 for a direction)
  - `instance`, with `class` (exactly). An Instance the player can't reach arrives as nil.
  - `table`, with `max_entries`
  - `enumitem`, with `enum`
- `optional: true` lets an argument be nil or left out.
- `cooldown_seconds`: no more than one fire per cooldown on average. Two may arrive together, since the network sometimes holds one up.
- A typo in a schema is an error that names the event.
- A schema that names no NetworkEvent or NetworkFunction in the game is logged as a warning when hosting starts, because it checks nothing.
- What happens to a refused message:
  - It never reaches Scripts.
  - A refused NetworkFunction call is answered with an error ("the server refused this call: …"), so the device's `InvokeServer` doesn't wait forever.
  - The player is flagged at most once a second for each reason, as with budgets. The reasons are "sent a network event the game doesn't accept" (`net.event.schema`) and "fired a network event faster than the game allows" (`net.event.cooldown`). The event's `context` names the `event` and gives the `detail` ("argument 2 must be a number from 1 to 99, not 250").
- Events with no schema are accepted as before.
- Server-to-client messages and replies aren't checked.

## Hits (Phase 2b)

`Network::validate_hit(world, scripts, shooter, target, hit, max_range)` (from Scripts, `ShieldService:ValidateHit`, Phase 8) judges a hit a player's device claims:

- A player's device draws other characters where they were a moment ago: half the round trip, plus `motion::DELAY`. Each hosting frame records where every player's character root is (`Shield::record_position`). A hit on a player's character is judged against where it was that long ago, but never further back than `max_rewind_seconds`, so a device can't claim lag it doesn't have.
- The hit may be as far from that position as the character's furthest part corner plus `tolerance`.
- Any other target is judged where it is, with room for how far it moves in that time.
- With `max_range`, the hit must be within that distance of the shooter's character.
- A refused hit returns false. The player is flagged at most once a second ("claimed a hit where its target wasn't", `net.hit.position` or `net.hit.range`). The evidence has the distance against what was allowed, the target, the hit and how far it was rewound.
- Not judged yet: line of sight, and hits on parts a player's device owns.

## Currencies and items (Phase 2c)

A modified client can't change a server's values itself. It can fire a NetworkEvent that a game's Script believes ("collect 1000000", "copy this sword"). The ledger watches what that does. Each hosting frame, before anything is sent, `Network::send` checks every player on another device:

- **Currencies.** A currency named in `ledger.currencies` is a Player attribute of that name, or a Value object of that name in the Player's `scoreboard` Folder (`leaderstats` also works).
  - `max_gain_per_minute`: how much the balance may grow, on average. A minute's worth may come at once. A faster gain is put back to what was allowed.
  - `max`: the most the balance may be. A balance over it is put back to it.
  - Spending is never limited.
  - A balance that isn't a finite number goes back to what it was.
  - `starting_seconds`: the first gain within this many seconds of the balance first showing is the player's starting balance (their save loading), not counted against the rate. Only the first, so "collect a million" straight after joining is still held to the rate.
- **Items.** With `item_id_attribute`, every Instance under a Player or their character that has that attribute (a string or a number) is an item with that id. The id must name one item, like a serial number, not a kind of item.
  - Two items with the same id are a copy. The one held at the last check stays the item; among new ones, the first found does. The copy is destroyed as a Script's `Destroy` would (`ScriptRuntime::destroy`).
  - An item handed to another player, or destroyed and remade, isn't a copy.
- **Exceptions.** `Network::allow_gain(world, player, currency, amount, seconds)` lets a balance grow by `amount` beyond the rate within `seconds` (a purchase, a reward given at once). It's recorded as `shield.allow-gain`, Info, and never counts. Errors for anything but a Player, a currency the ledger doesn't name, an amount that isn't more than 0, or seconds out of range. Scripts call it as `ShieldService:AllowGain` (Phase 8).
- The player whose balance or item it is gets flagged, at most once a second for each reason: "gained currency faster than the game allows" (`net.ledger.gain`), "held more currency than the game allows" (`net.ledger.max`) and "held a copy of an item that already exists" (`net.ledger.duplicate`). Each is Medium severity and Medium confidence, because a game's own bug can hand a player too much. The evidence gives the gain or balance against what was allowed, or the item id with the original and the copy.
- The host's own player isn't checked.
- Limits:
  - Scripts that run in the same frame as the forged gain see it before the check puts it back. A Script that spends it at once keeps what it bought.
  - Only items held by players are compared. Copies lying in the Workspace or in ServerStorage aren't items until a player holds one.
  - Balances are per connection. A player who rejoins starts again with a new starting window.

## Hosting requirements (Phase 3)

A host checks every player who joins against the policy's `requirements`, once it knows who they say they are and before it welcomes them. How they came decides:

| How the player came | `secure_connections` | `verified_identity` |
| --- | --- | --- |
| The host's own process (editor Play, `--host`'s own player) | joins | joins (counts as proved) |
| Steam | joins | joins (Steam proved the account) |
| A secured server (token from the TLS port, directly or through the relay) | joins | joins if their key proved their `UserId` |
| Unsecured, from this computer or a private, link-local or Tailscale address | joins | refused: nothing proves who they are |
| Unsecured from anywhere else, or through the relay | refused | refused |

- `secure_connections` (Enhanced, Strict) refuses unsecured joins from outside the local network. A LAN party with `--host --lan` still works. A relayed player has a private-looking address but could be anyone, so they count as the internet.
- `verified_identity` (Strict) refuses a player nothing proved: an unsecured connection, or an engine with no player key. When both apply, the connection is what's refused.
- `server_moved_characters` (Strict) sets `Players.CharacterAuthority` to `"Server"` when hosting and puts it back if a Script changes it, so players' devices send moves the server runs (MP6a). The host logs it once.
- A refused player is told why and what would work: "This game only takes secured connections from outside the host's local network, and this server isn't secured." or "This game only takes players whose identity is proved: join with its join link or through Steam, with the same Axcenity version."
- The host logs "Refused {name} from {address}: {why} (Shield's {requirement})" and keeps the refusal as evidence: `shield.join.unsecured` (Network) or `shield.join.unverified` (Identity), outcome Rejected, Info. It never counts towards a kick, because the player never got in.
- The host logs what its profile requires when the policy is set ("Shield's Strict profile: refusing unsecured joins from outside the local network, …"). An unsecured host warns when its profile will refuse players: Enhanced "lets in only players on its local network", Strict "refuses everyone who joins over the network".
- Limits:
  - A player key is made on first join and can be made again, so `verified_identity` proves a player is who they were last time on this host, not who they are. Steam proves the account.
  - Requirements apply to joins. A player already in when the policy changes stays.

## Network abuse (Phase 4)

- **Refused joins are evidence.** Every join request a host turns away is kept as an event, Info, outcome Rejected, with the `address` it came from. It never counts towards a kick: nobody got in.

| Rule | Category | When |
| --- | --- | --- |
| `net.join.not-a-request` | Protocol | The first message wasn't a join request. |
| `net.join.too-big` | Protocol | The name, password or request was over its bound. |
| `net.join.mismatch` | Protocol | Another network protocol, other class defaults, another game or version. |
| `net.join.password` | Identity | A wrong or missing password. |
| `net.join.full` | Network | The game was full. |
| `net.join.silent` | Protocol | The connection never said who it was (10 seconds). It's logged now too. |
| `shield.join.unsecured`, `shield.join.unverified` | Network, Identity | Phase 3's requirements. |
| `shield.join.content` | Integrity | Phase 7's `matching_content: "require"`: another build or an edited copy. |
| `shield.address.cool-off` | Network | An address was turned away. |

- **Cooling an address off.** Under `network.cool_off`, an address whose join requests were refused `refusals` times within `window_seconds` is turned away for `seconds`. Every refusal above counts except a full game, which an honest player can meet again and again.
  - A connection from it is told "Too many join requests from your address were refused: try again in N minutes." and closed. It isn't counted again, so the cool-off doesn't grow.
  - The host logs "Shield turned {address} away for {seconds} seconds: …" once, and keeps it as `shield.address.cool-off`.
  - Players already in aren't touched.
  - This computer's own addresses (loopback) are never cooled off, so bots and a host's tools always get in. `Network::spare_this_computer(false)` and, for `axcenity-server`, `AXCENITY_SHIELD_SPARE_THIS_COMPUTER=0` turn that off for tests.
  - At most 16,384 addresses are tracked; past that the ones refused longest ago are forgotten.
- **Rejoining doesn't start a count again** (every profile: it closes a loophole rather than tightening a limit, and a player with no flags sees no difference). A player a key or Steam proved (`Identity::Key` or `Steam`, a UserId other than 0) who leaves takes their flags, movement strikes and currency balances with them, by their UserId. When they join again:
  - flags still within `flag_window_seconds` count, as if they'd stayed;
  - strikes carry on;
  - each balance carries on from where it was. Its first gain is free only up to the balance they left with (their save loading again), and the rate's allowance carries on from what was left of it.
  - The host logs "{name} rejoined: N flags from their last connection still count (Shield)." and keeps `shield.rejoin`, Info.
  - A kicked player starts again from 0, as before. Exceptions a game granted and event cooldowns don't carry over.
  - Shield keeps this for the last 4,096 players who left, for as long as the host runs.
  - Unproved players could claim anyone's UserId, so nothing carries to or from them.
- **Fuzzing.** `net`'s `shield_fuzz_tests` send every kind of message a device sends, changed at random, through a hosted game with schemas, a ledger and server-moved characters. The host must not panic, must keep serving an honest player, and must keep its evidence within bounds. `decode_fuzz_tests` checks each decoder alone. A damaged `shield.json` is an error, never a panic (`abuse_tests`).
- Limits:
  - Secured servers: the token port limits each address already (30 tokens a minute, 5 wrong passwords). Since Phase 6 it also turns away an address the host is cooling off, or a banned address range, before reading anything else (`net::TurnAway`, shared with the host).
  - Many players behind one address (a school, a carrier's NAT) share its count. Ten refusals a minute is far more than honest players meet.
  - Players on the relay share the relay's address space: each is counted by the address the relay gives them.
  - An unproved player who rejoins with another UserId, or a player who makes a new key, starts again. Steam and Strict's `verified_identity` close most of that.

## Detection and evidence files (Phase 5)

- **Flag cooldowns.** Every flag a host raises goes through `Shield::flag_due(connection, rule, reason, now)`: a player is flagged for the same reason at most once each `rules.<rule>.flag_every_seconds` (1 unless the policy says, which is what every check did before). The session hands the host at most one flag a frame for each player and reason; movement keeps one count of strikes for all of a player's moves, spaced by the interval of the rule that refused the last one.
- **Risk scores.** Each counted flag adds a weight to its player's score, and the score halves every 300 game seconds (`SCORE_HALF_LIFE_SECONDS`). A player who keeps being flagged climbs; a lag spike's flag fades. The weight is severity times confidence:

| Severity | Weight | | Confidence | Times |
| --- | --- | --- | --- | --- |
| Info | 0 | | Low | 0.25 |
| Low | 1 | | Medium | 0.5 |
| Medium | 3 | | High | 0.75 |
| High | 9 | | Certain | 1 |
| Critical | 27 | | | |

  - `Shield::score(connection, now)` and `scores(now)`; `Network::player_scores(world)` by name; the server console's `shield` command prints them. Each counted event carries the score it brought the player to.
  - A score carries over a rejoin with the flags (Phase 4) and goes when the player is forgotten.
  - Phase 5 kept and showed the score. Since Phase 6 an enforcement step can be taken by it (`"score": 15`); `kick_after_flags` still counts flags only, so Standard behaves as before.
- **Rule versions.** `shield::ENGINE_RULES` catalogues every rule the engine records under, with its version, category and what it checks; every engine event takes its version from there (`rule_id`). `net`'s `each_flag_reason_is_held_to_its_rules_version` pins each flag's rule, version, category, severity, confidence, reason and, for movement, the check's own numbers. Changing any of them fails it until the rule's version is raised, so evidence says which version of a rule found it. `settings_for_unknown_rules` no longer lists the engine's own rules.
- **Evidence files.** `axcenity-server` writes each session's events, as they happen, to `shield-<session>.jsonl` in `shield-evidence` beside its saves (`--shield-evidence <folder>` elsewhere, `--shield-evidence off` none). It says where at start. `Network::write_evidence(folder)` does it for any host.
  - One JSON object a line (`SecurityEvent::to_json`), written through on the telemetry thread so a crash loses nothing written and a slow disk never holds a frame (4,096 events wait at most; past that they're dropped from the file and counted).
  - A file stops at 64 MiB with a last line `{"note": "this evidence file is full …"}` (not an event), so a flood can't fill a disk; later events are counted and kept in memory.
  - At start, files there older than `evidence.retention_days` (by when they were last written) are removed. Only `shield-*.jsonl` files are ever removed, whatever the folder.
  - The session ID is only letters and digits in the file name, so it never names another folder.
- **Replay harness.** `axcenity-server <game> --shield-replay <file.replay> [--shield-policy <shield.json>]` runs a recorded game (`ReplayService:StopRecording`, saved beside the server's saves under `replays`) through the movement checks under the game's `shield.json`, or another one, and prints, for each player, the moves checked, those refused by reason with the first few and what was seen, the flags, when they'd have been kicked and their score. Then it quits; it hosts nothing. `net::check_replay` is the same for tools.
  - Each recorded frame, a character is put back where the recording had it a frame before, and its move to where the recording has it now is checked as a device's update would be; then it goes where the recording has it, refused or not, so one refusal doesn't run on into the next.
  - A recording holds the server's world, so moves its own policy refused show where the server held the character: run it under the policy it was recorded with to see what that policy refused, and under another to compare.
  - What a recording doesn't hold, the harness can't know: whether a player held Run (taken as held, so a cheat between WalkSpeed and RunSpeed passes), the game's own exceptions and expected teleports and a server Script's moves of a character (they show as refused moves), and parts a player owned besides their character (not checked).

## Rules

`Shield::register(Box<dyn Rule>)` adds a check for claims of one category. Names are lowercase dotted words of at most 64 characters (`game.dash`), each with a version of 1 or more. A name can be registered once. `Shield::check(at, player, claim)` runs every enabled rule of the claim's category, in the order they were registered:

- The first rule that refuses the claim decides the answer.
- Every refusal is recorded as an event.
- A rule that returns an error lets the claim through. Its error is recorded as `shield.rule-error`, and it never counts towards a kick.

`settings_for_unknown_rules` lists policy settings that name no registered rule and no engine rule, which is probably a typo. The engine's own checks don't register as rules: they need the World and physics, so they stay in `net` and call `Shield::report` instead.

## Enforcement and bans (Phase 6)

A finding above `Info` counts against its player. Shield's own notes don't count. Each counted flag is weighed against MP3's rule and the policy's `steps`:

- **The ladder.** Reaching `kick_after_flags` within `flag_window_seconds` kicks, as before. A step is due when its `flags` (of its `category`, when given; only a flag of that category takes it) and its `score` are reached, and it wasn't taken for that player within the window. Of the due steps, the strongest is taken (ban for good, then longer bans, kick, restrict, warn); the others wait. A kick or a ban starts the player's count again, as MP3's kick did; steps taken and restrictions carry over a rejoin with the flags.
- **What each does**, on the host (`net::Network`):
  - `warn`: a system line in the player's chat (their `message`, or "Shield: your device … If it carries on, the game will act."); the host logs "Shield warned {name}: …".
  - `restrict`: for `seconds`, `movement` holds their character where the server has it (their device is corrected each update) and `network` drops their NetworkEvents, NetworkFunction calls (answered with an error) and ability activations before the game's scripts see them. `Shield::restricted(connection, category, now)` says while it lasts. Flags still count.
  - `kick`: as before, "Your device {reason}."
  - `ban`: the player is kicked, told "You're banned from this game until {date} UTC: their device …", and turned away when they come back.
- **Safeguards.**
  - Only a proved identity is banned: a UserId a key or Steam proved (`Identity::Key`, `Steam`) or a player in the host's own process (`Host`). Anyone can say an unproved UserId, so an unproved player due a ban is kicked instead, and the evidence says why (ADR-0057's Q5).
  - A ban for good needs High or Certain confidence flags from at least two rules within the window; otherwise the player is kicked, and the evidence says why. No built-in profile bans for good.
  - `most_actions_per_minute` caps actions for all players together: past it Shield takes none, logs "Shield held back a … and every action after it" once a minute, and keeps it as `shield.action-cap`. A broken rule can't empty a server.
  - `dry_run` (or `axcenity-server --shield-dry-run`) records each action it would have taken, logs "Shield (dry run) would have banned {name} …", and does nothing: no warning, restriction, kick or ban. Counts start again as if it had, so the record matches what would have happened.
- **Every action is evidence**, under `shield.action` (Info, Shield: it never counts): `action` (`warn`, `restrict`, `kick`, `ban`, `lift`), `decided_by` (`enforcement.kick_after_flags`, `enforcement.steps[2]`, `console`), `dry_run`, and `evidence`, the numbers of the events it counted.
- **Bans** (`shield::BanList`): each has a number, its target (a proved player by UserId, with their name and how they were proved, or an address range such as `203.0.113.0/24`, at most a /16 or an IPv6 /32), its reason, who decided, when, until when (or for good), the session, and the events it rests on (up to 10, carried with it so it outlives the evidence files' retention).
  - A join by a banned UserId, or a connection from a banned range, is refused with the ban's words on both ends and kept as `shield.join.banned`; the refusal counts towards the address's cool-off. A secured server's token port turns a banned range away before it gives a token.
  - Bans are never deleted. `Shield::lift_ban(at, id, reason, by)` (the console's `unban`) needs a reason, keeps the ban with who lifted it, when and why, and records the lifting as evidence. A target already banned can't be banned twice.
  - `axcenity-server` keeps them in `shield-bans.json` beside its saves (`Network::set_ban_file`), read at start and written whole at each change (a new file renamed over the old). A file that doesn't read stops the server: an empty list would let every banned player back in. It says "Shield: N bans in force" at start. A player hosting or the editor's Play keeps bans in memory for the session.
  - At most 100,000; past that the oldest lifted or ended one goes, and one in force never does.
- **The console** (`axcenity-server`): `ban <name|UserId|address[/bits]> <30m|12h|7d|forever> <reason>`, `unban <ban> <reason>`, `bans` (those in force), and `history <name|UserId>`. A connected player is banned by the UserId their key or Steam proved; an unproved one can't be, and the console says to ban their address. A UserId not connected is taken as the one a key holds on this server.
- **History.** `shield::player_history(folder, user_id)` reads a player's record back from the evidence files: sessions, flags, warnings, restrictions, kicks, bans and liftings, peak risk score, names, first and last seen. It reads at most 1 GiB, on the console's own thread. `PlayerHistory::add` does the same for events in memory.
- Limits:
  - A ban is as strong as the identity: a Steam account is strong; a per-install key isn't, since a player can make a new key and so a new UserId. An address range covers what keys can't, and catches everyone behind it.
  - Bans aren't shared between servers yet (Phase 10's export), and a player-hosted game's bans last only the session.
  - A restriction of movement corrects the device each update while it lasts; a restriction of network drops everything they send through remotes, not just the remote that flagged them.

`Network` API: `ban_target(world, text)`, `ban(target, days, reason, by)`, `lift_ban(id, reason, by)`, `restrict_player(world, player, category, seconds, by)`, `set_ban_file(path)`. `Shield`: `ban`, `lift_ban`, `restrict`, `restricted`, `bans`, `set_bans`, `ban_revision`, `take_notes`.

## Game content and signed builds (Phase 7)

- **Content hash.** `axcenity_project::content_hash(folder)` is SHA-256 over the game's scripts and data as the folder it loads from holds them: every file a game file packs whose name ends in `.lua`, `.luau`, `.json` or `.css` (scripts, `world.json`, levels, the manifest, `shield.json`, strings, input, data tables, animations, UI). A block script counts as the Lua it translates to, and the manifest without `developer_console`, so a project folder and every game Build Game makes of it have the same hash. Media (textures, models, sounds, fonts, terrain data) isn't covered: a build can leave texture sources out, and media is most of a game's bytes. `CONTENT_HASH_VERSION` is raised when what it covers changes.
- **In the handshake.** The dedicated server and the player hash their game when they load it (`Network::set_content`). A joining device sends its hash in `Hello` (`content`, a JSON field older engines leave out and older hosts ignore, so no `PROTOCOL_VERSION` change). The host compares it with its own: the same, different, missing (an older engine), or unchecked (the host has none, as in the editor's Play). A player in the host's own process with no hash counts as the same.
- **`requirements.matching_content`.** `"off"` checks nothing (as before Shield). `"record"` lets a player with other content in and keeps it as evidence (`shield.content.differs`, Integrity, Info, outcome Allowed; the host logs "Shield noted {name}: their game's files aren't the server's …"). `"require"` refuses them before they're welcomed, after the connection and identity checks: the player is told "Your copy of this game isn't the one the server runs: its files were changed, or it's another build. Download the game again, or update it." (or to update, when their engine sent no hash), and the refusal is kept as `shield.join.content`. Neither ever counts towards a step. A host whose policy checks content but has no hash says "Shield's matching_content is …, but this host has no content hash of its game, so it checks no one's".
- **Signed builds.** A build profile's `"sign": true` (`build-profiles.json`) makes Build Game sign the content hash with this computer's developer key (`developer-key.p8` in the saves folder, Ed25519, readable only by its owner on Linux and macOS, made the first time; never in a project) and add `content-signature.json` to the game (`net::DeveloperKey`, `net::check_signature`). The dedicated server logs "Shield: game content {first 16 digits}, signed by developer key {fingerprint}" (or "not signed", or "its signature doesn't hold: …" as a warning) and keeps it as `shield.content.signature` evidence. `axcenity-server --require-signed-by <key>` (its hex, or at least its first 16 digits) refuses to start a game that key didn't sign, or whose scripts or data changed since. The player warns in its log when its game's signature doesn't hold.
- Limits:
  - The hash is what the device says it loaded. A modified engine can send the right hash whatever it runs, so this catches edited copies and other builds, not a determined cheater: the server's own checks are the defence.
  - Media isn't covered, so a texture edited to see through walls isn't noticed.
  - Anyone can make a developer key, and removing the signature file makes a game unsigned, not signed by someone else: a signature means something only when you know whose key to expect.
  - Settings > Security > Signed builds switches `sign` on each profile (Phase 9).

`Network` API: `set_content`, `content`, `record_content_signature`. `Shield`: `record_join_note`, `record_content_signature`, `record_script_http` (server Scripts' HTTP requests, `shield.script.http`, Network, Info: [http.md](http.md)). `Requirements::note_join`, `ContentMatch`, `ContentCheck`.

## Scripts: ShieldService (Phase 8)

`game:GetService("ShieldService")` (`script/src/shield.rs`) is the game's side of Shield, for server Scripts. It adds no checks of its own: each call queues a request (`ShieldRequest`), and `Network::send` gives them to the host's Shield first in the frame, through the same calls the host's code and console use (`net/src/game/script_shield.rs`). The API reference is `documentation/api/types/ShieldService.md`.

- **Scripts only.** A ClientScript asking for it, by `GetService`, `FindService` or `game.ShieldService`, gets the side-only error (`sides::SIDE_ONLY_APIS`): a player's device is never trusted with exceptions, orders or evidence.
- **Exceptions:** `AllowMovement(player, { Speed, Fly, ThroughWalls }, seconds)`, `ExpectTeleport(player, seconds?)` and `AllowGain(player, currency, amount, seconds?)` call `Network::allow_movement`, `expect_teleport` and `allow_gain` (above), with their limits and evidence.
- **Hits:** `ValidateHit(shooter, target, hitPosition, maxRange?)` pauses the script until the frame's end, when `Network::validate_hit` judges it, and returns true or false. A refused hit flags the shooter, as above.
- **Orders:** `Warn(player, message)`, `Restrict(player, "Movement" | "Network", seconds, reason)`, `Kick(player, reason)` and `Ban(player, reason, days?)` go to `Shield::order(at, player, Order, reason, by)` with `by` = `script`, which carries them out through the ladder's own code and safeguards:
  - a ban of a player nothing proved is a kick, and a ban for good needs High or Certain flags from two rules within the window, else it's a kick; both say why in the evidence;
  - the cap on actions a minute counts orders with the ladder's actions, and a dry run only records them;
  - each is kept as `shield.action` with `decided_by: "script"`; a Script's ban says the Script's reason, and the player is told it (a kick tells them the reason as given);
  - limits as for the ladder: a message 1 to 200 characters on one line, a reason 1 to 500, a restriction 1 second to a day, a ban more than 0 and at most 3650 days.
  - The host's own player isn't Shield's to act on, and a request Shield refuses is a warning in the log ("warning: ShieldService:Restrict: a restriction lasts 1 to 86400 seconds, not 172800"). Wrong argument types are errors in the Script at once.
- **Standing:** `GetRiskScore(player)`, `GetEvidence(player)` (the newest 20 events about them, as a copy: `{ Rule, Category, Severity, Confidence, Reason, Outcome, Time }`) and `IsRestricted(player, category)` read what the host last shared (`ScriptRuntime::set_shield_standing`, from `Shield::score`, `restricted` and `player_evidence`). The host shares only once a Script has asked for the service (`ScriptRuntime::uses_shield`), and then when Shield recorded something new, else once a second, so a game without the service pays nothing.
- **Signals:** `PlayerFlagged(player, reason, rule)` fires beside `Players.PlayerFlagged`, with the rule's name; `ActionTaken(player, action, reason, decidedBy)` fires for every warning, restriction, kick and ban carried out, the ladder's (`enforcement.steps[0]`) and Scripts' (`script`). Nothing fires in a dry run or past the cap.
- **Nothing lowers protection.** There's no call to turn Shield off, change the policy, edit or clear evidence, lift a ban or end a restriction, and setting any field of the service is an error: those stay with `shield.json` and the server's console. A Script could still loosen a player's checks with exceptions; each is evidence, and lasts at most a day.
- Limits:
  - Calls are carried out at the end of the frame they're made in, so a ban isn't in force until then, and `ValidateHit` answers a frame's hits together.
  - A host that doesn't run `Network` (a game test without multiplayer) never answers `ValidateHit`, and its requests wait.
  - Standing is at most a second old.

`Network` API: `standings_shared`. `Shield`: `order`, `player_evidence`, `Order`, `SCRIPT`. `ScriptRuntime`: `take_shield_requests`, `uses_shield`, `set_shield_standing`, `finish_hit_check`, `fire_shield_action`, and `fire_player_flagged(world, player, reason, rule)`.

## The editor's Security section (Phase 9)

Settings > Project > Security (`editor/src/app/settings/security.rs`) edits the project's `shield.json` in place. It adds no policy of its own: every change goes through `shield::PolicyDraft` (`shield/src/editing.rs`).

- **One checker.** A `Change` writes one setting into the file's JSON, and the whole file is read back by `Policy::parse`, as a host reads it, before anything is saved. A change the policy refuses shows the parse error with its field ("`shield.json`'s ledger.currencies.Gold: names no limit …") and nothing is written. Settings the section doesn't show (rules, budgets, movement numbers, evidence, the revision, argument limits) stay as the file has them. The file is written with sorted keys, two-space indents and a line end, so a save after a change is the same file every time.
- **Nothing weakens silently.** `shield::weakened(before, after)` lists, a sentence each, everything a change turns off or loosens: a join requirement dropped ("Stops refusing players whose identity nothing proved."), dry run on, a kick later or never, a shorter flag window, the action cap removed, a ladder step no step in the new ladder covers (the same action and category, no new condition, reached no later, lasting no less), any movement, budget, hit or cool-off number loosened, a rule off or flagging less often, an event's schema gone, its cooldown shorter or gone or its arguments changed, a currency gone or its limits raised, `item_id_attribute` dropped or changed, a longer `starting_seconds`. A change with any of these waits on the page with the list, for Save anyway or Cancel; a change with none is saved at once. Moving to a looser profile is such a change, so it says what the profile turns off.
- **What's on the page:**
  - the profile, with what each does in words (`Profile::about`), and which of the developer's own settings apply over it (`PolicyDraft::own_settings`), with "Use the profile's settings" to forget them;
  - joining: secured joins, proved identities, server-moved characters, and `matching_content` (not checked, noted, refused);
  - enforcement: dry run, kick after flags in a window, the cap, and the ladder's steps in words (`step_in_words`: "ban for 1 day at a risk score of 15") with Remove and an Add form;
  - network events by full name, their arguments as words ("number, string?", `args_in_words`; an argument whose kind stays keeps its limits, `args_from_words`), a cooldown, Remove, and Add;
  - currencies with a rate a minute and a most, Remove and Add, and the item ID attribute;
  - signed builds: a switch for each build profile (`BuildProfiles::set_sign`; a built-in profile is written into `build-profiles.json` with its settings);
  - evidence and bans: during Play, the newest 50 events the server's Shield recorded about the clients and its bans (`Play::shield`); and "Open evidence file…", which reads a session's `shield-*.jsonl` (`shield::read_evidence_file`: the newest events, notes and damaged lines counted, at most 256 MB read).
- While Play runs the policy fields are disabled: Play's server took the policy it started with. A `shield.json` changed on disk is read again when the page draws; one that doesn't read shows the error and is never overwritten.
- Limits:
  - Budgets, movement numbers, rules' settings, cool-offs, hits, evidence retention and argument limits (a number's range, a string's length, an Instance's class) are edited in `shield.json`; the section keeps them and `weakened` still names any loosening of them made by a change here.
  - A step is edited by removing it and adding another.
  - The evidence view reads a file once, when opened; it doesn't follow a running server's file.

`shield` API: `PolicyDraft` (`new`, `read`, `policy`, `text`, `own_settings`, `change`), `Change`, `weakened`, `step_in_words`, `args_in_words`, `args_from_words`, `Profile::about`, `read_evidence_file`, `EvidenceRead`. `axcenity_project::BuildProfiles::set_sign`.

## Exports and signed rule bundles (Phase 10)

Shield's side of a future Hub, with nothing hosted: a file a server writes to hand its evidence and bans on, and a signed file of rules a server takes in. Both work between servers today by copying files.

- **Exports** (`shield/src/export.rs`, `*.shield-export.json`). `ShieldExport` holds a manifest, the events (oldest first) and every ban with its evidence. The manifest says:
  - the format and its version;
  - the engine that wrote it, and when;
  - the source: the game and the server's certificate fingerprint ("Castle (server 0123-4567-89ab-cdef)"), or "an unsecured server";
  - the profile and revision;
  - the game's content hash, and what its developer signature said;
  - each session's event count, whether older evidence was left out, and the SHA-256 of the events and of the bans.

  `ShieldExport::from_json` refuses a file whose parts don't match their hashes and counts, one from a newer engine, and unknown fields. An export isn't signed. It shows what a server wrote, not who ran it.
  - `axcenity-server <game> --shield-export <file>` writes one from the saves (or `--data`'s) and quits. It only reads, so it works on a running server's saves too.
  - The console's `export <file>` writes one on a thread.
  - Both gather the evidence files newest first, up to 128 MB (`telemetry::gather_evidence`), and write the file whole or not at all.
- **Taking bans in.**
  - The console's `bans import <export>` reads an export on a thread, and the frame takes its bans in (`Network::import_bans`, `BanList::import`).
  - Only bans of players a Steam account proved are taken. A UserId a key proved means that player only on the server that saw the key, so `Key` bans are left out. Address ranges are left out too.
  - Only bans in force are taken: lifted or ended ones aren't. Each skipped ban is listed with why.
  - An imported ban keeps its start, end, reason, session and evidence. Its `decided_by` says "imported from <source> (its ban N, by …)".
  - A ban with the same player and start that's already in the list, even one lifted here, isn't imported again.
  - Connected players a new ban covers are taken out. The import is recorded as evidence (`action` "import"), and the bans are saved.
- **Rule bundles** (`shield/src/bundle.rs`, `*.shield-rules.json` with its minisign signature beside it as `.minisig`). A bundle is data only:
  - rule settings (on, `flag_every_seconds`);
  - `blocked_content`: content hashes of known-bad builds, with why;
  - `revoked_keys`: developer keys, at least 16 hex digits, with why;
  - bans, as in a ban file.
- **Running under a bundle.** `axcenity-server --shield-rules <file> --shield-rules-key <key|file.pub>` checks the signature with minisign-verify, the same scheme as engine releases. One flag without the other is refused. The server stops, with why, when:
  - the signature doesn't hold: another key, the file changed after signing, or no `.minisig`;
  - the bundle doesn't read;
  - it's from a newer engine;
  - applying it over `shield.json` would loosen anything `weakened` names. A bundle may only tighten, and there's no flag to let it loosen. A loosening belongs in the game's own `shield.json`, where the Security page asks first;
  - the game itself is one of its known-bad builds, or is signed by a key it revokes.

  Otherwise the server logs the bundle's name and version and what it changes (`RuleBundle::changes`). A player whose content hash it lists is refused at the door whatever `matching_content` says (`hosting::blocked_build`, recorded under `shield.join.content`). Its bans are imported as above at each start.
- **The Security page.** "Check rule bundle…" reads a bundle with the minisign public key typed above it. It shows what the bundle would change over the game's policy, and whether a server would take it or why it would refuse. "Open evidence file…" also opens a `.shield-export.json`, showing its manifest in words, its newest events and its bans. A damaged or edited export is refused, with why.
- Limits:
  - An export isn't signed.
  - `history` reads only the server's own evidence files. Another server's UserIds from keys aren't the same players, so its exports stay out.
  - A server reads its bundle once, at start.
  - An older bundle signed by the same key can be swapped in. It still only tightens, but it may tighten less than the newest.
  - Downloading bundles and uploading exports wait for the Hub website.

`shield` API: `ShieldExport`, `ExportManifest`, `ExportSession`, `ExportAbout`, `ExportError`, `EXPORT_EXTENSION`, `gather_evidence`, `GatheredEvidence`, `read_export_file`, `MOST_EXPORT_BYTES`, `MOST_EXPORT_EVIDENCE_BYTES`, `BanList::import`, `ImportReport`, `Shield::import_bans`, `RuleBundle` (`verify`, `load`, `apply`, `changes`, `blocks_content`, `revokes_key`, `source`), `BundleError`, `blocked_build`. `net`: `Network::import_bans`, `Network::set_blocked_content`, `Network::saved_fingerprint`.

## What Shield costs and what it stops (Phase 11)

- **Shield's share of a frame.** A host times the checks Shield governs (`Network::take_shield_time`): players' moves and owned parts, NetworkEvent schemas and cooldowns, the ledger, Scripts' `ShieldService` requests, and enforcement, each with the evidence it records. `axcenity-server --stats` prints it ("Shield … ms a frame", `shield_ms` in `--stats-file`). The time of a server moving players' characters (Strict's `server_moved_characters`) isn't in it: that's the frame's Network, Physics and Network send.
- **Measuring.** `scripts/shield-cost.py run` hosts S10k and the crowd scene (with characters for its players) with 8, 32 and 64 honest `axcenity-bots` under Standard, Enhanced, Strict, Strict under a signed rule bundle (`cargo run -p axcenity-server --example shield-cost-bundle`: every network rule flagging twice as often, 1,000 known-bad builds, 100 revoked keys, 1,000 Steam bans), and Strict with players' devices moving their own characters. It writes each case's server and bot lines, its evidence and a report with two targets: no flags on honest bots, and Strict's median frame at most 5% over Standard's at 64 players. Results: [benchmarks.md](../benchmarks.md), "What Shield costs".
- **The adversarial pass.** `scripts/shield-cost.py pass` runs each attack the bots know (`--cheat speed`, `noclip`, `fly`, `teleport`, `seat`, `forge`, `rejoin`, `content`; `--flood spam`, `deep`, `junk`, `silent`, `tokenless`) against Basic, Standard, Enhanced and Strict, beside two honest bots on a fresh server, and writes `pass.md`: for each, whether Shield stopped it (refused, kicked, banned, dropped), only recorded it, or didn't see it, and whether the honest bots were flagged. What it found:
  - Basic records every cheat and never kicks, as it says. Standard and Enhanced kick every movement cheat, the seat claim and the forgers (the rejoining one too) within seconds, and drop or kick every flood.
  - Strict moves characters on the server, so a device moving its own character does nothing: the server answers each move back. Shield doesn't record those claims, so the speed, noclip, fly and teleport cheats leave no evidence under Strict.
  - An edited build: unseen under Basic and Standard (they don't compare content), noted under Enhanced, refused at the door under Strict.
  - Two false positives were found and fixed:
    - A game running below 10 frames a second, or hitching, fell slower than the server's clock and was flagged "kept its character in the air" off a map's edge. Falls now count at a quarter of the server's clock (`movement::SLOWEST_FALL`, Paul's choice), so hovering is moved back after about 1.3 s instead of 0.75 s.
    - An honest bot that reached a seat a moment after the seat cheat took it was flagged at once. A seat in reach that another player holds now costs one strike.
  - The 64-player run on the reference desktop found two more, each in the crowd scene and fixed with a test:
    - Characters that walked off the map fell for the rest of the run, and tens of thousands of units down, bumping into each other at those speeds threw them 100 to 1,300 units sideways in one update. More than 100 units (`movement::BELOW_THE_WORLD`) under every anchored part and Terrain (players' characters aside), going across is no longer checked: nothing down there is in reach. Going up still is, so a character can't fly back. The world is scanned only when a move would otherwise be refused.
    - A server stalling for half a second and more took in that much of a device's moves in one frame, but a character could only save up a quarter second's walk. It may now save up the server's own frame, up to a second (`ownership::LONGEST_STALL`, `Sender::frame`). A device that holds its moves back on a server that keeps up gains nothing.
- **What it costs.** At 64 players on the reference desktop the movement checks take about 13 ms a frame on S10k and 4 to 6 ms on the crowd scene (they're Standard's too, from before Shield). Strict's median frame is far over the 5% target (+270% on S10k, +85% on the crowd), and it's the server moving characters: with that off, Strict is within 5% of Standard.

## Tests

- `cargo test -p axcenity-shield`: policy files, invalid policies, profiles (`standard_profile_is_todays_behaviour` pins every Standard number), events and their JSON, evidence, rules, enforcement, telemetry and start-up.
- `net`: `shield_rules` (every flag reason has its own rule), `shield_movement_tests` (Phase 2a: the policy's teleport distance, tolerance and owned-part speed decide; a jetpack, an expected teleport and a ghost exception let a character through and run out; owned parts kept out of walls by policy; evidence with what was seen), `movement` (strikes from the policy) and `multiplayer_tests` (a game's policy changes the remote budget and when flags kick; every flag is evidence; a Strict profile says what it requires and in-process players stay).
- `net`: `multiplayer_tests` (Phase 2b: a schema drops wrong arguments and flags once a second, a cooldown holds a stream to its pace, a refused NetworkFunction call errors on the device, a schema naming no event is a warning) and `shield_hit_tests` (a hit where the device showed a walking target is accepted, but only with the rewind; a hit beside it or out of reach is refused, flagged and kept).
- `cargo test -p axcenity-shield` also covers `event_tests` (schemas, cooldowns, typos) and `hit_tests` (history, rewind limit, range, settings).
- `net`: `shield_ledger_tests` (Phase 2c: a forged gain is held to the rate and flagged while an honest player's coins pass; a balance past `max` is held to it; an allowed gain passes once; a copied item is removed and its holder flagged; an item handed on or remade isn't a copy; no ledger, no change). `cargo test -p axcenity-shield` covers `ledger_tests`.
- Phase 3: `cargo test -p axcenity-shield` covers `hosting_tests` (who each profile lets join, the wording for both ends, the evidence, the requirements in words). `net`'s `tests` host for real over UDP: under Strict a secured server takes a key-proved player and moves characters, an unsecured one refuses an unproved player with why on both sides and keeps it, Enhanced takes a LAN player and warns, and an unsecured link is local only from a local address and never through the relay.
- Phase 4: `cargo test -p axcenity-shield` covers `abuse_tests` (protocol evidence, cool-off policy and bounds, carry-over of flags and balances, damaged `shield.json`). `net`'s `tests::abuse` over real UDP: a junk join request is evidence with its address; Enhanced turns an address away after ten and tells a player why; Standard never does; a proved player who rejoins keeps their flags. `shield_fuzz_tests`: damaged messages through a hosted game, with and without server-moved characters.
- Phase 5: `cargo test -p axcenity-shield` covers `detection_tests` (the catalogue and versions, flag cooldowns and their bounds, scores weighed, halving, carried over a rejoin and never kicking, evidence files, their size limit and retention). `net`: `shield_detection_tests` (a rule's `flag_every_seconds` spaces a spammer's flags both ways, a score climbs with each flag, a host writes the session's file and removes expired ones), `replay_check_tests` (an honest player in a replay is never refused; a stricter policy shows the refusals, flags and kick a cheat recorded under a loose one would have had) and `shield_rules` (each flag reason held to its rule's version). The server tests below check the forger's evidence file and the console's `shield`, and record a match with a flying `--cheat fly` bot and an honest one under a loose policy, then `--shield-replay` it: Standard would have kicked the cheat and refused none of the honest bot's moves.
- Phase 6: `cargo test -p axcenity-shield` covers `enforcement_tests` (Standard decides as before and records its kicks; a ladder warns, restricts and kicks; a step once a window, the strongest wins; score steps; bans with their evidence, refused for unproved players and for good without sure evidence from two rules; lifting; bans by hand and address ranges; the ban file and a damaged one; carry-over of restrictions; the cap; dry runs; the ladder's JSON and every bad step; profiles; history from evidence files). `net`: `shield_enforcement_tests` (a spammer warned, restricted so their remotes stop, banned, and their rejoin refused while another player gets in; a ban file outlives the host and a lifted ban lets them back; a ban by hand takes them out; a dry run bans no one; a movement restriction holds a character; Standard unchanged) and `secure_tests` (the token port turns away an address the host cooled off or banned).
- Phase 7: `cargo test -p axcenity-shield` covers `integrity_tests` (what each profile does with each content match, the wording for both ends, `matching_content` in `shield.json` and a wrong value, notes never counting, the signature evidence). `axcenity-project`'s `content_hash` tests: a project and the games packed and built from it (block scripts, cooked-only, another console setting) have one hash; an edited script, data file or manifest changes it, media and editing state don't; a file added to a game leaves it alone. `net`: `content` (a key is kept and signs; edited files, another key's claim, a damaged or huge file don't hold), `shield_integrity_tests` (require refuses an edited copy with why on both ends and lets the build in; record lets it in and keeps it; Standard checks none; a host with no hash says so), `wire_tests` (an older Hello still reads, a hash round-trips). `crates/server/tests/shield.rs`: under Strict, `axcenity-bots --cheat content` is refused with why while an honest bot joins; a game signed with a developer key is served under `--require-signed-by` and the same game with a script edited after signing, an unsigned one and one signed by another key aren't.
- Phase 8: `cargo test -p axcenity-shield` covers `order_tests` (a Script's warning, restriction and ban kept as decided by `script` with its own words; a Script's kick resets the count; an unproved player's ban is a kick; a ban for good needs sure evidence from two rules; orders count toward the cap and a dry run only records them; bad orders refused with why; a player's own evidence for Scripts). `axcenity-script`: `shield_tests` (orders and exceptions queue in order; wrong arguments are errors that say what to pass; a ClientScript can't reach the service by any route; no member lowers protection or can be set; standings as the host shares them, as a copy; `ValidateHit` pauses until the host answers; both signals fire). `net`: `shield_service_tests` (a Script's jetpack exception lets a character fly unflagged until it runs out; a Script warns into the player's chat then bans them, told why, kept as `script`, and hears both actions; an order Shield refuses is a warning and does nothing; a flagged player's score and evidence reach Scripts; `PlayerFlagged` names the rule; a Script's `ValidateHit` accepts a hit and refuses a wild one, which is evidence; a game that never asks for the service shares nothing and kicks at five flags as before) and `tests` (over real UDP, a Script's ban of a player nothing proved kicks them and bans no one, and an order about the host's own player is a warning).
- Phase 9: `cargo test -p axcenity-shield` covers `editing_tests` (a project with no file is Standard; a change is written and reads back, keeps what the section doesn't show, and a refused one names its field and changes nothing; a damaged file says where; steps, events, currencies and the item attribute added and removed; own settings listed and given way to the profile; a stronger profile weakens nothing, a looser one says each thing it turns off; every loosening of the section's settings and events and ledger is named and tightening isn't; steps and profiles in words; arguments as words keep their limits; an evidence file reads back newest last and skips notes). `axcenity-project`: signing switched on a built-in and a project profile, the rest kept, errors for no profile or a damaged file. Editor: `settings::security` (a stronger change saves at once; a weaker one waits for Save anyway and says what it turns off; a refused one writes nothing; a damaged file is shown, never overwritten, and read again when fixed) and the Security page drawn with a project, in Play with evidence (`settings/tests.rs`).
- Phase 10: `cargo test -p axcenity-shield` covers `exchange_tests`:
  - an export round trips with its manifest, and an edited event, an edited or removed ban, a cut file, a newer format or an unknown field is refused;
  - an import takes only Steam bans in force, says why for each other one, and never takes the same ban twice, even after it was lifted here;
  - `Shield::import_bans` records the import;
  - a bundle signed by the named key is taken, and one signed by another key or edited after signing isn't;
  - a bad hash, a short key, a newer format, an unknown field or no name is refused;
  - a bundle turns rules on and makes them flag sooner, but turning one off or making it flag later is refused with why;
  - a bundle says what it changes, and its bans import like an export's;
  - evidence is gathered newest sessions first up to a limit.

  `net`: `shield_integrity_tests` (a known-bad build is refused even under Standard, and a list set before hosting holds) and `shield_enforcement_tests` (imported bans take their player out, turn them away and are saved). `crates/server/tests/shield_exchange.rs` runs the real server:
  - under a signed bundle, a `--cheat content` bot running a listed build is refused while an honest bot joins, and the bundle's ban is imported;
  - the console's `export` and `--shield-export` write exports that another server's `bans import` takes in;
  - a bundle signed by another key, edited, unsigned, loosening, or naming the server's own build stops it with why. The editor's `security` tests check a bundle with and without its key and open an export.
- `crates/server/tests/shield.rs` runs the real server with a policy and with a damaged one, and kicks `axcenity-bots --cheat forge` (fires every NetworkEvent in SharedStorage with a million and its sword) from a game whose Scripts believe it, while two honest bots play on. Under a Strict `shield.json`, two bots join a secured server while a bot is refused by the same game hosted `--insecure`, with why in its report and the server's log. `axcenity-bots --cheat rejoin` forges and leaves and joins again every 2 seconds, and is kicked anyway (without carry-over it never is). Under Enhanced, `--flood junk` cools 127.0.0.1 off while players already in play on. `tests/operations.rs` kicks `axcenity-bots --cheat teleport` as well as MP3b's cheats. Phase 6: a `shield.json` ladder warns `--cheat rejoin` then bans it; the same bot back with its key (`axcenity-bots --key-folder`) is refused at the door, two honest bots play on, the console's `bans` and `history` show it, a restarted server reads the ban file, and `unban` needs a reason.
- Phase 11: `net`: `shield_load_tests` (a host times its Shield checks and hands the time over once; a joined device times nothing; a device at a third of real time walking off a ledge falls without a flag, a correction or a kick; a character thrown sideways far below the map is never refused, but can't fly back up; a server stalling 0.6 s a frame takes in an honest walker's moves without a flag) and `movement_tests` (a seat someone else just took is refused, corrected and never flagged alone, even claimed back and forth; `highest` still refuses hovering within a second and a half). `crates/server/tests/shield_cost.rs`: four honest bots under Basic, Standard, Enhanced, Strict and Strict under a signed tightening bundle are never flagged, and every `--stats` line has Shield's time.
