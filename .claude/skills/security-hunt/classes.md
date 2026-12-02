# Hunt classes for Axcenity

Each class: what it looks like in this engine, where to look, `rg` starting points (leads, not findings), past findings, and the test that proves it. Boundary IDs (B1...) are in `docs/security/attack-surface.md`.

## H1. Path traversal and archive extraction

Untrusted names becoming paths: Collaborate file sync, project packages and packed games, user templates, plugin bundles, Toolbox downloads, update archives, backups, asset references inside model files (`uri` in glTF, texture paths in FBX, OBJ `mtllib`, USD asset paths).

- Look for: `join(` on a name from outside; `..`, absolute paths, `C:`, `\\?\`, UNC `\\host\`, drive-relative `C:foo`, alternate data streams `name:stream`, Windows device names (`CON`, `NUL`, `COM1`), trailing dots and spaces, case-insensitive duplicates, symlinks and hard links in archives, a file and a folder with the same name, an entry written twice.
- `rg -n 'enclosed_name|\.join\(|create_dir_all|File::create|fs::write|rename\(' crates/<crate>/src`
- Past: SEC-001 / R21.1 (Collaborate host paths, #584), SEC-010 / R21.14 (four unpackers, #595).
- Proof: build the archive or message in the test with the hostile name; assert an error and that nothing exists outside the temp folder. The updater's `tests.rs` (fake user data byte-for-byte unchanged) is the model.

## H2. Decoder robustness and resource exhaustion

Bytes from a peer or a file reaching a decoder: handshake, `Message`, postcard and JSON payloads, motion, replays, relay packets and control lines, Collaborate wire, saves, world and project files, `shield.json`, cooked assets, images, fonts, audio.

- Look for: counts or lengths read from input that size an allocation (`Vec::with_capacity(n)`, `resize`, `vec![..; n]`, arena `insert_at` by index); recursion on nested input without a depth cap; `unwrap`/`expect`/indexing/`as usize` on decoded values; integer overflow in offsets; a read loop without a byte cap (`read_to_end`, `read_line` on a socket).
- `rg -n 'with_capacity\(|read_to_end|read_line|\.resize\(|as usize\]|unwrap\(\)' crates/<crate>/src`
- Past: SEC-007 / R21.7 (arena index from another computer, #585), EA07-7 (unbounded Hello, #606).
- Proof: a seeded fuzz loop in the style of `crates/net/src/decode_fuzz_tests.rs` (no dependency, runs with `cargo test`, `AXCENITY_FUZZ_ROUNDS` for more), plus one hand-made worst case (the largest length field, the deepest nesting) asserting an error and bounded memory.

## H3. Trusting decoded data (deserialization)

Serde gives us typed values, not *valid* ones. Look for decoded values used as if checked: NaN and infinite floats (positions, sizes, times), negative or huge numbers, enum items another version doesn't know, IDs pointing at other players' objects, strings with control characters reaching logs, UI or file names.

- `rg -n 'Deserialize' crates/<crate>/src` then follow each type to its first use.
- Past: R21.9 (NaN in saves, #586), BUG-005 (moves past `u32::MAX`, #618).
- Proof: decode a valid message with one field set to the hostile value; assert it is refused or clamped where it enters.

## H4. Identity, authentication and authority

Who a message is from, and whether they may do it: player `UserId` and keys, connect tokens, host and member roles in Collaborate, invites, admin console, `RemoteEvent` and `RemoteFunction` senders, seat and tool claims, Shield's server authority.

- Look for: an ID or role taken from the message instead of the connection; a check on the client only; a capability granted by a file the attacker writes; trust-on-first-use without a warning; one player's ID accepted for another's object.
- `rg -n 'user_id|UserId|role|is_host|admin|owner' crates/net/src crates/collab/src`
- Past: SEC-003 / R21.3 (UserId proof, #612), EA07-4 (seat claims, #608), SEC-006 / R21.6 (MCP client declaring its own privilege, #593).
- Proof: two clients in one test (the `client_server_tests` and Shield `exchange_tests` patterns): client B forges A's identity or claims a role; assert refusal and that A's state is unchanged.

## H5. Transport security and downgrade

TLS on the token port, certificate pinning and remembered hosts, the relay splice, Collaborate's connection, update downloads.

- Look for: a fallback to plaintext or an unpinned connection when the secure path fails; a password or token sent before the channel is secured; a certificate accepted for the wrong name; a remembered fingerprint silently replaced.
- Past: SEC-004 / R21.4 (unsecured fallback sent the password, #587).
- Proof: a loopback server that refuses TLS or presents another certificate; assert the client stops and sends no secret.

## H6. Rate limits, brute force and layer order

Join passwords, join codes, invite codes, relay games and Binds, new-player floods, Collaborate requests.

- Look for: the expensive or secret check before the limiter; limits per connection that a reconnect resets; limits per address behind the relay (all one address); unbounded threads or queues per peer.
- Past: SEC-011 (password before rate limit), SEC-009 / R21.13 (relay slots, reflection, threads, #609).
- Proof: N attempts in a loop in the test; assert the limiter answers before the secret check is reached (count calls on a fake), and memory and threads stay bounded.

## H7. Races, replays and TOCTOU

Item and currency operations, trades, saves written by two sessions, Collaborate edits from two members, file checks then writes (updater staging, sidecar moves), operation IDs.

- Look for: check-then-act on shared state without one owner; a message that can be applied twice (retry, reconnect, duplicate packet); a file checked then opened by name; a lock file that can be stale.
- Past: R21.16 (one server per save folder, #598).
- Proof: deliver the same operation twice, or interleave two clients' messages in the worst order; assert conservation (items in equals items out) or a single effect.

## H8. Game logic the client controls

What Shield and the server authority exist for: movement, hits, damage, inventory, physics ownership, remote calls. Also the engine's own replicated properties a client may set.

- Look for: a client-sent value used without the server recomputing or bounding it; a property writable by a client that the server reads as truth.
- Start from `docs/research/shield.md` (threat model) and the rule catalogue (`crates/shield/src/catalogue.rs`). Shield's own tests are the coverage; hunt the gaps between its rules and new gameplay systems (AE-01 items, combat).
- Proof: a cheating client in the Shield `abuse_tests` style; assert the server corrects or refuses and flags.

## H9. Script and plugin sandbox escape

Luau in games (server and client), the edit Console, plugins with permissions, block scripts translated to Lua.

- Look for: globals or libraries reachable that the allowlist (`crates/script/src/sandbox.rs`) doesn't name; `getfenv`/`setfenv`, `debug`, `load`/`loadstring`, `require` of a path outside the game; metatables on shared tables (`__index` on a service, string metatable); a plugin permission checked in the UI but not in the API; memory or time caps bypassed through coroutines, `string.rep`, `table.create`, buffers, or a host callback that does unbounded work.
- Past: SEC-002 / R21.2 (project plugins ran without trust, #601), R21.17 (memory cap, #597), SEC-008 / R21.8 (debugger stack reads, #603).
- Proof: a script in `sandbox_tests` style that tries the escape; assert an error, and that the host is unaffected (file not created, limit hit).

## H10. Command and option injection

Anything that runs a process: `git` (`crates/repo`), the package manager through `pkexec` and the AppImage swap (`crates/updater/src/package.rs`), `ffmpeg` (Render Movie), Blender for the Toolbox, `luau-lsp`, opening a file or URL with the system.

- Look for: an argument from outside that can start with `-`; a shell string instead of an argument list; a URL opened that isn't `https://`; an environment variable or working folder an attacker chooses.
- Past: SEC-005 / R21.5 (option-looking remotes, token to any host, #592), SEC-012 / REM-P1-08 (only a SHA-256 reaches the root script, #622).
- Proof: a fake `Runner` that records arguments; assert the hostile value is refused or placed after `--`.

## H11. Secrets and credentials

GitHub tokens (`crates/repo/src/credentials.rs`, `secret.rs`), Collaborate keys, per-install identity keys, minisign keys (release only), Steam, the MCP endpoint file, server passwords in config and logs.

- Look for: a secret written with default permissions; a secret in a log line, crash report, error message sent to a peer, project file, autosave or packed game; a token sent to a host other than its own; a secret compared with `==` on a remote path.
- Past: SEC-005 (token to any host), SEC-006 (endpoint file `0644`).
- Proof: drive the save or log path with a fake secret; assert it isn't in the output bytes and the file mode is `0600` on Unix.
- Also: `python scripts/security-check.py secrets` for committed credentials.

## H12. AI and MCP tools

The MCP server (`crates/mcp`, the editor's live endpoint) lets an AI client read and change a project. Project content is attacker-controlled when the project was downloaded.

- Look for: a tool that writes outside the project or runs code without the editor's own permission level (the client must never choose it); text from project files, asset metadata, Toolbox results or script output returned to the model without being marked as data (indirect prompt injection); a tool result that can carry a link or image the client fetches (exfiltration); destructive tools without the safety check in `crates/mcp/src/safety.rs`.
- Past: SEC-006 / R21.6 (#593).
- Proof: a project whose script source or asset name holds instructions; assert the tool result frames it as data and no tool beyond the granted level runs.

## H13. Supply chain and release

`Cargo.lock` dependencies, vendored crates (`vendor/`), the release workflow (`.github/workflows/release.yml`), packaging scripts, the updater's manifest, signature and hash checks.

- Look for: a workflow step that runs on untrusted triggers or interpolates `${{ github.event.* }}` into a shell; downloads in CI not pinned by checksum; the updater accepting an archive before the minisign signature and SHA-256 are checked; a downgrade to an older signed release; new dependencies with advisories or incompatible licences.
- Past: SEC-012 / #681 (pinned appimagetool, nfpm, Pillow).
- Proof: updater tests with a tampered archive, a wrong signature, an older version; `python scripts/check-workflows.py`; `python scripts/security-check.py deps`.
- Never add a workflow trigger to run these checks; Actions run only for release tags and by hand.

## H14. Unsafe code and FFI

`ufbx` (C, parses FBX and OBJ from users), the Steam SDK (`crates/steam/src/ffi.rs`), Luau's C API in the debugger, render and platform `unsafe` blocks.

- Look for: lengths and pointers from C trusted without bounds; strings assumed UTF-8 or NUL-terminated; callbacks that can unwind across FFI; lifetimes of buffers handed to C.
- `rg -n 'unsafe \{|unsafe fn|extern "C"' crates/<crate>/src`
- Proof: model files cut short or with mutated bytes through the importer (H2 style); run with Miri where the code is pure Rust (`cargo miri test -p <crate> <test>`; Miri is in the toolchain).

## H15. Outbound fetches (SSRF-like)

The Toolbox fetches URLs that come from provider APIs (ambientCG, Poly Haven, Openverse, Kenney); sound previews; update manifests; the Hub.

- Look for: a URL from a response fetched without `https://` and an allowed-host check; redirects followed to another host or scheme; a size cap missing on the body; a file name from the response used as a path (then H1).
- Proof: `http::Fixture` with a hostile result; assert refusal (see `a_file_from_another_host_or_a_bad_checksum_is_refused`).

## H16. What errors tell a peer

Error and kick messages, Collaborate refusals, server console output to remote admins, crash reports.

- Look for: absolute paths, user names, internal addresses or other players' data in text sent across a boundary.
- Proof: trigger the error from the remote side; assert the text has no path separators beyond the project-relative name.
