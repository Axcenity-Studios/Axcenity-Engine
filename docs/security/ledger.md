# Security ledger

What has been hunted, what was found and what is still to do, for the [security-hunt](../../.claude/skills/security-hunt/SKILL.md) method. Boundaries (B) are in [attack-surface.md](attack-surface.md); classes (H) in the skill's [classes.md](../../.claude/skills/security-hunt/classes.md).

**Last hunt:** 2026-12-02, focused on B3 (relay) and B12 (asset import, USD), from `main` at `c1f3d6d`. The next hunt starts with `python scripts/security-check.py surface --since c1f3d6d`.

## Findings

Findings from hunts with this method (`SH-NNN`). A Critical or High finding is described here only once its fix PR is open (the repository is public).

| ID | Severity | Boundary, class | Title | Test | Status |
|---|---|---|---|---|---|
| SH-001 | Low (P2) | B3 H6 | [Reflection] in the relay's `bind` lets anyone reflect `Bound` answers several times a `Bind`'s size at a forged address, at any rate: the per-address limit counted only new players, and a forged address that is already bound isn't new | `relay` `a_bound_players_repeated_binds_are_answered_at_most_every_200_ms` | Fixed: a bound player's `Bind` is answered at most every 200 ms (`BIND_ANSWER_EVERY`); players retry every 250 ms |
| SH-002 | Medium (P1) | B12 H1 | [Path traversal] in USD texture paths (`convert/src/textures.rs`) lets whoever made a `.usd` file have the editor read any image on the computer into the imported model (absolute paths, `..`), read a device such as `/dev/zero` without end, or on Windows sign in to a network share named as `\\server\share` | `convert` `texture_paths_never_read_outside_the_models_folders` | Fixed: only plain files inside the model's folders, by path, name, or `textures/` name (FBX and glTF already did this through `assets::safe_path`); 512 MiB cap |
| SH-003 | Medium (P1) | B12 H1 H2 | [Untrusted path] in USD layer references (openusd's default resolver) lets whoever made a `.usd` file make import wait forever on a pipe, read a device without end, or on Windows sign in to a network share | `convert` `references_to_pipes_devices_and_shares_are_refused` | Fixed: `convert/src/usd/resolver.rs` wraps the resolver; network and device spellings refused before any file access, only plain files opened |

Variants checked for SH-002 and SH-003: glTF `uri`s and FBX texture paths go through `assets::safe_path`; OBJ loads with `load_external_files: false` and its `.mtl` is read through `safe_path`. Not yet checked: what the editor's Import dialog does with paths inside other formats it may add.

## Fixed findings with regression tests

Earlier audits' security findings (`docs/engineering/audit/TECHNICAL_DEBT_REGISTER.md`, `docs/research/engineering-audit/findings.md`) and the PR and tests that closed each. A regression hunt checks these tests still exist and pass (`python scripts/security-check.py tests`). `docs/research/engineering-audit/remediation-status.md` still lists several as open as of `6044416`; they were fixed later on 2026-12-01 by the PRs below.

| Finding | Boundary, class | Fixed by | Regression tests |
|---|---|---|---|
| SEC-001 / EA07-16: Collaborate client wrote host-supplied paths | B6 H1 | #584 (R21.1) | `collab` `files_tests` |
| SEC-002: project plugins ran before the person trusted them | B9 B10 H9 | #601 (R21.2) | `editor` `app/plugin_tests.rs`, `plugin_api3_tests.rs` |
| SEC-003 / EA07-1: self-asserted `UserId` reached saves and the console | B1 H4 | #612 (R21.3) | `net` `secure_tests`, `tests.rs` |
| SEC-004 / EA07-6: unsecured fallback sent the join password | B1 H5 | #587 (R21.4) | `net` `secure_tests` |
| SEC-005: Git token sent to any host; option-looking remotes | B7 H10 H11 | #592 (R21.5) | `repo` `git.rs` unit tests |
| SEC-006: live MCP client declared its own privilege | B14 H4 H12 | #593 (R21.6) | `editor` `app/mcp/tests.rs` |
| SEC-007: arena index from another computer allocated without a cap | B2 H2 | #585 (R21.7) | `core` arena tests |
| SEC-008: debugger stack reads after a failed `lua_checkstack` | B11 H14 | #603 (R21.8) | `script` `debugger_tests` |
| SEC-009 / EA07-8: relay slots, reflection, blocking writes, threads | B3 H6 | #609 (R21.13) | `relay` `tests.rs` |
| SEC-010: four archive unpackers without size, count or link limits | B9 B10 B13 H1 H2 | #595 (R21.14) | `project` `package/tests.rs`, `user_templates`; `plugins` and `toolbox` `guard` tests |
| SEC-011: join password checked before the token rate limit | B1 H6 | #587 (R21.4) | `net` `secure_tests` |
| SEC-012: unpinned CI downloads; unchecked hash to the root script | B8 H13 H10 | #622, #681 | `updater` `tests.rs`; `scripts/check-workflows.py` |
| EA07-7: unbounded join Hello and player names | B1 H2 | #606 | `net` `tests.rs` |
| EA07-4: seat claims not checked by the server | B5 H8 | #608 | `net` `movement_tests`; `server` `tests/operations.rs` |
| EA07-9: LAN discovery answered any network | B4 H6 | #604 | `server` `tests/lan_discovery.rs` |
| R21.9: NaN or damaged files lost player data | B9 H3 | #586 | `save` `tests.rs`; `script` `save_tests` |
| R21.17: no Luau memory cap | B11 H9 | #597 | `script` `memory_limit_tests` |
| R21.20 / EA08-10: decoders not fuzzed | B1 B2 H2 | #617 | `net` `decode_fuzz_tests` |

## Coverage

Per boundary: the classes that apply, what existing tests already guard, and the cells no one has hunted yet. "Guarded" means a test exercises hostile input for that class; it doesn't mean the cell was hunted with this method. Update a row when a hunt finishes it (date and commit).

| Boundary | Guarded by tests | Not yet hunted | Last hunted |
|---|---|---|---|
| B1 Player to host | H2 (`decode_fuzz_tests`, `shield_fuzz_tests`), H4 H5 H6 (`secure_tests`), H8 (Shield) | H3 decoded values past the decoder (NaN, huge counts) in item, terrain and face sync; H7 replayed or duplicated messages; H16 error text sent to players | never |
| B2 Host to player | H2 (`decode_fuzz_tests` applies to a replica), SEC-007 | H1 streamed content names; H3 replay files from others | never |
| B3 Relay | H6 (`relay` `tests.rs`, SH-001), H2 (`mutated_and_random_relay_packets_never_panic`, `mutated_control_lines_are_errors_not_panics`, `a_relay_sent_hostile_datagrams_keeps_working`) | H5 (the relay only splices TLS; check a host's `Data` connection can't be claimed by someone else's id) | 2026-12-02, `c1f3d6d` |
| B4 LAN discovery | H6 (`lan_discovery.rs`) | H2 malformed discovery packets | never |
| B5 Server authority, Shield | H8 H4 (Shield tests, `abuse_tests`) | H7 item and currency races in AE-01 gameplay as it lands | never |
| B6 Collaborate | H1 (`files_tests`), H2 (`wire_fuzz_tests`), H4 (`security_tests`) | H5, H6, H7 two members' edits; `collab-server` input | never |
| B7 Git sync | H10 H11 (`git.rs` tests) | H1 checkout of hostile repository content (paths, links, `.gitattributes` filters) | never |
| B8 Updater, release | H1 H2 (`extract.rs` tests), H13 (`check-workflows.py`) | H13 downgrade to an older signed release; manifest fuzz | never |
| B9 Untrusted projects | H1 H2 (package, template, packed tests), H3 (`save` tests), H9 (plugin trust) | H2 world and scene files fuzzed; backups restored | never |
| B10 Plugins | H1 (bundle), H9 (trust) | H9 permission checked in the API, not only the UI; H11 | never |
| B11 Scripts | H9 (`sandbox_tests`), H2 (`memory_limit_tests`, watchdog) | H9 metatables on shared tables; buffers and `table.create` against the cap | never |
| B12 Asset import | H1 (SH-002, SH-003; glTF and FBX `safe_path`), H2 (hand-made broken FBX, OBJ, USD files) | H2 fuzz loops for USD, OBJ, FBX (ufbx is C, H14), images, fonts, audio | 2026-12-02 (H1 for USD, glTF, FBX, OBJ), `c1f3d6d` |
| B13 Toolbox | H1 H15 (`guard`, `download` tests) | H2 provider JSON fuzz | never |
| B14 MCP | H4 (`app/mcp/tests.rs`), `safety.rs` | H12 project text framed as data; H11 endpoint file | never |
| B15 Steam | fake SDK tests | H2 lobby data and Steam messages; H14 FFI strings | never |
| B16 Secrets | `repo` credentials tests | H11 secrets in logs, crash reports and packed games; `security-check.py secrets` clean at baseline | never |

## Hunts

| Date | Mode | Commit | Boundaries | Result | PR |
|---|---|---|---|---|---|
| 2026-12-02 | Baseline (method added) | `c1f3d6d` | All mapped | Security test set passed (after fixing an unrelated release-history entry that failed the updater's end-to-end tests); secrets scan clean | security testing PR |
| 2026-12-02 | Focused | `c1f3d6d` | B3, B12 | SH-001 (Low), SH-002 and SH-003 (Medium), all fixed; relay fuzzers added | first hunt PR |
