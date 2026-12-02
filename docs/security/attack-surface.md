# Attack surface

Every trust boundary in the engine: who can send what, where it enters, which [hunt classes](../../.claude/skills/security-hunt/classes.md) apply, and the tests that already guard it. `scripts/security-check.py surface` reads the table below (the backticked paths in **Entry points** are matched as path prefixes, the H IDs in **Classes**), so keep one row per boundary and paths relative to the repo root.

What counts as in scope is `SECURITY.md`'s list; this table is its map onto the code. Read with the [ledger](ledger.md).

| ID | Boundary | Attacker | Entry points | Classes | Existing tests |
|---|---|---|---|---|---|
| B1 | Player to host or server (game traffic) | Any player who can reach the port, or a modified client | `crates/net/src/handshake.rs` `crates/net/src/session.rs` `crates/net/src/transport.rs` `crates/net/src/secure.rs` `crates/net/src/wire.rs` `crates/net/src/motion.rs` `crates/net/src/predict.rs` `crates/net/src/limits.rs` `crates/net/src/identity.rs` `crates/net/src/game.rs` `crates/net/src/item_sync.rs` `crates/net/src/terrain_sync.rs` `crates/net/src/face_sync.rs` `crates/net/src/host_socket.rs` `crates/server/src/` | H2 H3 H4 H5 H6 H7 H8 H16 | `net` `decode_fuzz_tests`, `secure_tests`, `validation_tests`, `shield_fuzz_tests`; `server` `tests/operations.rs`, `tests/shield_exchange.rs` |
| B2 | Host to joined player (replicated world, streaming, replays) | A malicious host, or a replay file someone shares | `crates/net/src/replicate.rs` `crates/net/src/streaming.rs` `crates/net/src/replay.rs` `crates/net/src/replay_check.rs` `crates/net/src/content.rs` `crates/core/src/arena.rs` | H1 H2 H3 H16 | `net` `decode_fuzz_tests` (applies decoded updates to a replica), `replay_tests` |
| B3 | Relay | Anyone on the internet who can reach the relay | `crates/relay/src/` `crates/net/src/relayed.rs` | H2 H5 H6 | `relay` `tests.rs`; `server` `tests/relay.rs` |
| B4 | LAN discovery | Anyone on the local network | `crates/net/src/discovery.rs` | H2 H6 | `server` `tests/lan_discovery.rs` |
| B5 | Server authority and Shield (what a client may do in the game) | A modified client | `crates/shield/src/` `crates/net/src/game/` `crates/net/src/shield_rules.rs` `crates/net/src/ownership.rs` `crates/net/src/movement.rs` `crates/gameplay/src/` | H4 H7 H8 | `shield` crate tests; `net` `shield_*_tests`; `server` `tests/shield.rs` |
| B6 | Collaborate (host and members) | A malicious host or member, or anyone who reaches the server | `crates/collab/src/` `crates/collab-server/src/` `crates/teamwork/src/` | H1 H2 H4 H5 H6 H7 H16 | `collab` `wire_fuzz_tests`, `security_tests`, `files_tests`; `collab-server` `tests.rs` |
| B7 | Git and GitHub sync (Persistent Collaborate) | A hostile remote, repository content or redirect | `crates/repo/src/` | H1 H10 H11 | `repo` unit tests (`git.rs`, `credentials.rs`) |
| B8 | Updater and release | A tampered download, mirror or release workflow input | `crates/updater/src/` `crates/release/src/` `packaging/` `.github/workflows/` | H1 H2 H10 H13 | `updater` `tests.rs`; `release` `tests.rs`; `scripts/check-workflows.py` |
| B9 | Opening an untrusted project, package, template, packed game, backup or save | Whoever made the file | `crates/project/src/` `crates/save/src/` `crates/scene/src/` `crates/editor/src/app/plugins.rs` | H1 H2 H3 H9 | `project` `package.rs`, `packed.rs`, `user_templates.rs` tests; `save` `tests.rs` |
| B10 | Plugins | A plugin's author | `crates/plugins/src/` `crates/editor/src/plugins.rs` | H1 H9 H11 | `plugins` `tests.rs` (bundle, trust) |
| B11 | Game and Console scripts (Luau sandbox) | A game's scripts running on someone else's machine or server | `crates/script/src/` `crates/blocks-runtime/src/` | H2 H9 | `script` `sandbox_tests`, `memory_limit_tests`, watchdog tests |
| B12 | Asset import (models, images, audio, fonts, USD) | Whoever made the file | `crates/assets/src/` `crates/convert/src/` `crates/cook/src/` `crates/audio/src/` | H1 H2 H14 | `assets` `model/fbx/tests.rs`, `obj_tests.rs`; `convert` `usd/tests.rs` (hostile layer references), `textures.rs` (texture paths) |
| B13 | Toolbox downloads (Depot providers) | A provider's API response or file | `crates/toolbox/src/` `crates/editor-toolbox/src/` | H1 H2 H15 | `toolbox` `guard.rs`, `download.rs`, `http.rs` tests |
| B14 | MCP (AI clients) | Text in a project an AI reads; a local process reaching the live endpoint | `crates/mcp/src/` `crates/editor/src/app/mcp/` | H4 H11 H12 | `mcp` `safety.rs` tests; `editor` `app/mcp/tests.rs` |
| B15 | Steam | Steam lobby data and other players' Steam messages | `crates/steam/src/` `crates/net/src/game/steam_lobby.rs` | H2 H4 H14 | `steam` `sdk_tests.rs`, `tests.rs` (fake); `net` `steam_tests` |
| B16 | Secrets at rest and in output | Another local user, a shared log or crash report | `crates/repo/src/credentials.rs` `crates/repo/src/secret.rs` `crates/release/src/crash.rs` `crates/usage/src/` | H11 H16 | `repo` credentials tests |

## Not boundaries

- A project's own scripts and plugins doing what their author wrote, once the person trusted the project (`SECURITY.md`).
- Anything that needs an attacker who already controls the computer or the user account.
- The editor's own settings and recent-files lists, which only the user writes.
