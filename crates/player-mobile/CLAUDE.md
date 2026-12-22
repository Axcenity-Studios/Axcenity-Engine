# `player-mobile`

- The player hosted in a phone app: Android's `android_main` (NativeActivity, `src/android.rs`) and iOS's program `axcenity-ios` (`src/ios.rs`). The engine is `axcenity_player::run`; this crate only sets the app's folders, reads `game.axgame` from the package, sends output to the system log and answers the safe area (`Launch::safe_area`). Topic: `docs/architecture/portability.md` ("Android", "iOS").
- The player is an Android- and iOS-only dependency, so desktop builds compile just the folder and argument rules and `axcenity-pack-game`. Build apps with `scripts/android/build-apk.sh` and `scripts/ios/build-app.sh` (Mac).
- `src/android.rs` is the only `unsafe` here (logcat, the stdout pipe, a system property, JNI for the window insets); keep other code safe.
