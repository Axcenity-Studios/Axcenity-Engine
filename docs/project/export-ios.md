# Putting your game on an iPhone or iPad

How to build your Axcenity game as an iOS app and run it on your own iPhone or iPad. This is for developers porting their own games. Axcenity doesn't publish apps for you: the app is yours, signed with your own Apple account. Going to the App Store or TestFlight is done in Apple's tools with your own paid membership (see [Publishing](#publishing)).

How the engine runs on iOS is in [architecture/portability.md](../architecture/portability.md#ios).

## What you need

- **A Mac with Apple silicon** (M1 or later). The Simulator build is only for Apple silicon, and a phone build is made on a Mac too.
- **Xcode** from the Mac App Store, with its iOS platform (Xcode > Settings > Components). Xcode 27 builds with the iOS 27 SDK, which needs UIKit's scene life cycle. The engine has had that since 2026-12-25.
- **Rust** ([rustup.rs](https://rustup.rs)) with the iOS targets: `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`.
- **The engine's source** (this repository). The app is built from it.
- **An Apple account** signed in to Xcode (Settings > Accounts). A free account can put the app on your own devices. Apple's free signing runs out after about a week, and then you build and install again. Sharing the app or publishing it needs a paid [Apple Developer Program](https://developer.apple.com/support/compare-memberships/) membership.
- **An iPhone or iPad on iOS 16 or later** (iPhone XS and later), with Developer Mode on (Settings > Privacy & Security > Developer Mode; the phone restarts).

## Once: let Xcode sign for your app

The build signs your app with a provisioning profile that covers its bundle ID. The easiest way to get one is to let Xcode make it:

1. Pick your app's bundle ID, a reverse domain name that's yours, such as `com.yourstudio.yourgame`.
2. In Xcode, make a new iOS App project with that bundle ID and your team (File > New > Project > iOS > App).
3. Connect the phone, choose it as the run destination and run the empty app once. Xcode registers the phone and downloads the profile. If the phone asks, trust your developer account in Settings > General > VPN & Device Management.

You can delete the empty project afterwards. The profile stays, and the build finds it. Your signing keys and profiles stay in your keychain and in Xcode, never in your project.

## Build and run

From the engine's folder:

```sh
# On your phone, connected by USB or on the same Wi-Fi:
scripts/ios/build-app.sh "path/to/My Game" --phone --id com.yourstudio.yourgame --run

# In the Simulator (it starts, but see Limits):
scripts/ios/build-app.sh "path/to/My Game" --run
```

The first build compiles the engine for iOS and takes several minutes. Later builds are quicker. `--run` installs the app, starts it and shows its log. The first start on a phone also builds the GPU's pipelines (a second or so on an iPhone 15 Pro Max) and keeps them for later starts.

Useful options (`--help` lists them all):

- `--id` sets the bundle ID. Use your own, or the build uses `com.axcenity.<name>`, which your profile won't cover.
- `--name` sets the name under the icon (default: the project's name).
- `--orientation` is `landscape` (the default), `portrait` or `any`.
- `--version` and `--build` set the version people see and the build number.
- `--args "--quality low"` passes the player's flags for one start, for example `--dev` for the developer console or `--bench 600` to time it.
- `--out DIR` says where the `.app` goes (default `target/ios/<bundle id>`).

## Limits

- **The Simulator can't draw the game.** Its GPU lacks what the engine's scenes need (indirect draws, enough values between shader stages), so the game starts there but draws nothing. Test on a real device.
- **Frame rate.** Phones draw at their full screen size, which costs a lot. Work on a phone graphics default is under way. Until it lands, `--args "--quality low"` or a lower render scale in the game's graphics settings helps.
- **No icon yet**, and one window (no second screen).
- **Sound** follows iOS's default audio session, so the ring/silent switch mutes the game.

## Publishing

Axcenity doesn't make an Xcode project yet. To publish, you need a paid Apple Developer Program membership. With it, you sign the `.app` with a distribution certificate and an App Store profile and upload it with Apple's tools (Xcode's Organizer or Transporter) to App Store Connect, then use TestFlight or App Review. Apple's rules for the App Store are Apple's, and meeting them is up to the game's developer.
