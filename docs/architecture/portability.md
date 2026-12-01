# Portability

Which platforms the engine targets, and how file access stays portable.

Desktop comes first, with Windows and Linux as the primary platforms. macOS still builds and ships in releases, but it's secondary: a change doesn't have to be verified there. Mobile and web aren't immediate priorities ([development policy](../development-policy.md#platforms)), so don't give up a desktop capability for them, but avoid platform-specific dependencies where practical. All runtime file access goes through the asset system (the `assets` crate, since Phase 17), never direct `std::fs` calls in gameplay code, so web and mobile stay possible later. The one exception is save slots, which the `save` crate reads and writes in the player's data folder (`save::game_folder`, per OS; see `docs/architecture/saves.md`).

## Other targets

The cross-platform expansion (`docs/research/cross-platform-expansion/`) takes the player to Android, iOS and iPadOS and headsets. Until each target's phase starts it is a compile gate, not a supported platform: `scripts/check-targets.sh` (Windows: `scripts\check-targets.ps1`) runs `cargo check` of the player, and of the dedicated server except on iOS, for `aarch64-linux-android`, `x86_64-linux-android`, `aarch64-apple-ios`, `aarch64-apple-ios-sim` and `aarch64-unknown-linux-gnu`. A target whose Rust target or C toolchain (the Android NDK, Xcode, an ARM64 Linux compiler) is missing is skipped with what to install; `--strict` fails on a skip. Two feature checks need no toolchain and always run. The summary is saved to `target/target-check.txt`.

What the workspace sets per target:

- **Android** starts through **NativeActivity**: winit's `android-native-activity` feature (no Java or Gradle). `android-activity`, which winit uses there, refuses to build without an activity type.
- **iOS** has **no Luau code generator**: `crates/script` turns on mlua's `luau-jit` for every target but iOS, where the App Store forbids generating machine code at run time. `--!native` scripts run in the interpreter there, with the same results (`script::chunks::set_native`).
- `.config/hakari.toml` lists the five triples, so the workspace-hack's feature sets match what those builds resolve.

Passing the gate proves the code compiles for the target, not that it runs there; nothing runs on a phone or headset yet.

## The player as a library

`crates/player` is a library with one entry point, `axcenity_player::run(Launch)`, and a thin desktop program (`main.rs`) that calls it with the process's command line (AXP1-C). `Launch` holds the command line, the game when the host knows it (`Game::Folder`, `Game::File`, or `Game::Bytes`, a packed game's bytes, for Android and iOS hosts reading it from the app's package) and the event loop to run on (Android's host builds it from its activity). Flags, logs and exit codes are the same as the program's always were. A packed game, from a file or from bytes, is unpacked into the temp folder and removed when the player exits.
