# `player-mobile`

- The player hosted in a phone app: Android's `android_main` (NativeActivity) now, iOS later (AXP6). The engine is `axcenity_player::run`; this crate only sets the app's folders, reads `game.axgame` from the package and sends output to the system log. Topic: `docs/architecture/portability.md` ("Android").
- The player is an Android-only dependency, so desktop builds compile just the folder and argument rules and `axcenity-pack-game`. Build the app with `scripts/android/build-apk.sh`.
- `src/android.rs` is the only `unsafe` here (logcat, the stdout pipe, a system property); keep other code safe.
