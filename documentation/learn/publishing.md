---
description: Build Game for Windows, macOS and Linux, what the build contains, the loading screen, credits and licenses, testing a build, and multiplayer hosting.
icon: package
samples: [part, loading]
---

# Publishing your game

**File > Build Game** turns a project into a game players can run without the editor.

## Building

1. Choose **File > Build Game › For this OS** (or **Windows**, **macOS** or **Linux**). The Build Game window opens.
2. Tick every system you want: one build makes them all, packing your game once.
3. Check where builds go (Choose… to change it; it starts as a `Builds` folder beside your project). The build makes a folder named after your game there, with one folder per system inside.
4. Press **Build**. Unsaved changes are saved first.

A Windows build is `<Your Game>/Windows/`, holding **`<Your Game>.exe`** (the game's program, with your icon) and a **`data`** folder with `game.axgame`, an archive with your world, levels, scripts, styles and assets. Linux is the same with the program `<Your Game>` and a launcher, `<Your Game>.desktop`; macOS is one app, **`<Your Game>.app`**. Block scripts are translated to Lua, and textures and models go in already compressed. Editor-only files stay behind. Zip the system's folder and share it. Build reports (what went in, sizes, problems) go in `<Your Game>/Build reports/`, not in what players get. Building again replaces that system's earlier build.

While it builds, a window shows each step with a progress bar, and Cancel stops it. You can close the window and keep working: the status bar keeps the progress.

With an icon, the game's window and taskbar show it, and the build adds it for each system: on the Windows program itself and as `game.ico` in `data` (for shortcuts and installers), `game.icns` in the macOS app (Finder and the Dock show it), and `icon.png` in the Linux `data` folder. The programs, the macOS app and the Linux launcher carry your game's name.

Every build also writes `LICENSES.txt` (the engine's notices) and, when you used Depot assets, `CREDITS.txt` with the credits their licenses ask for.

## Before you ship

- **Loading screen** (File > Build Game > Loading screen): the Axcenity splash, none, or one of your own Screens.
- **Game Console (F9)**: off by default in builds; tick it for a test build.
- **Your game's icon and banner** (Settings > This project > Branding): pick a square PNG for the icon (16×16 up to 1024×1024; 256×256 or more looks sharp) and a wide PNG or JPEG for the banner (at least 640×160, two to six times as wide as it is high). The settings show each one and say what's wrong with a picture that won't do; until it's fixed, the build uses Axcenity's. Show them in your own UI with an Image whose Image is `branding://icon` or `branding://banner`.
- Play the build on a computer without the editor, and check `logs/latest.log` in the game's data folder if something goes wrong.
- Run your game tests (`axcenity-test`) one last time.

## Build profiles

A build uses a profile. **Release**, the default, ships cooked textures without their sources, a model's built-in textures only once, and only the character skins and clothes your characters wear. **Development** keeps everything and turns on the Game Console (F9). Pick one under **File › Build Game › Build profile**.

Make your own in `build-profiles.json` at the project's root:

```json
{ "format_version": 1, "profiles": {
    "Small": { "max_texture_size": 2048, "compression_level": 9 }
} }
```

`max_texture_size` ships larger textures at that size: 2048 makes a 4096 texture a quarter of the bytes. Turn `used_character_parts_only` off if your scripts dress characters in clothes no character in the world wears. Each build's report, in `Build reports/`, lists what was left out and the largest files.

## Building for another OS

Players for other systems are included in release downloads of the editor, so a Windows computer can build for macOS and Linux. Windows can't mark a file as a program for those systems, so the build also writes a `.zip` that keeps the mark: send that zip and unzip it on the Mac or Linux computer.

Running the editor from the engine's source code, the build compiles each system's player first. Linux and Windows computers can compile for each other with the right tools installed (for Windows from Linux: MinGW-w64 and `rustup target add x86_64-pc-windows-gnu`; the build says what's missing). A macOS player can only be compiled on a Mac, because Apple's linker comes with Xcode: build the macOS version on a Mac.

From a terminal: `axcenity-editor --build-game <project folder> <output folder> --target linux` (or `--target windows,linux`, or `--target all`).

## Multiplayer

Built games are hosted on a player's computer: start the player with `--host` (or call `NetworkService:Host()` from a menu), and others join with `--join` and the address, link or relay code the host shares. Games with a Steam App ID host and join through Steam, and Build Game copies Valve's Steam library from your Steamworks SDK into them. For a dedicated server, tick a system under **Dedicated server** in the Build Game window: the build adds `<Your Game>/Server/<OS>/` with `axcenity-server`, the game, a start script and hosting samples. See [Make a multiplayer game, start to finish](make-a-multiplayer-game.md), [Multiplayer: host on a player's computer](multiplayer.md) and [Multiplayer and networking](../reference/networking.md).

> **Known limits.** Apple doesn't sign games built with Axcenity: macOS builds aren't signed with an Apple Developer ID or notarized, so the first time, players open the app once and then choose **Open Anyway** in **System Settings > Privacy & Security** (before macOS 15: Control-click the app and choose **Open**). To publish a game for Mac, iPhone or iPad without that warning, sign it with your own [Apple Developer](https://developer.apple.com/programs/) membership. There's no web, mobile or console export; Axcenity targets Windows, macOS and Linux desktops.
