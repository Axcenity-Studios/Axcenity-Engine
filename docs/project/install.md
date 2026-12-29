# Installing a release

Alpha builds are on [GitHub Releases](https://github.com/Axcenity-Studios/Axcenity-Engine/releases). Filenames look like `AxcenityEditor-0.1.0-alpha.1-<platform>.<ext>`. Check `SHA256SUMS.txt` on the same release if you want to confirm the download.

To check that a download was built by the project's release workflow from the release's commit (and not changed since), use the [GitHub CLI](https://cli.github.com): `gh attestation verify AxcenityEditor-<version>-<platform>.<ext> --repo Axcenity-Studios/Axcenity-Engine`. It checks a build provenance attestation GitHub signed with [Sigstore](https://www.sigstore.dev) when the release was built (releases after 0.4.0-alpha.1). This proves where a file came from; Windows and macOS still show their unknown-publisher warning, described below.

Each editor package includes the player for that OS beside the editor, and players for the other two OSes under `players/windows`, `players/macos` and `players/linux`, so **File > Build Game** can target Windows, macOS or Linux.

This is an alpha: expect bugs and breaking changes. Builds are not code-signed.

What a computer needs (supported systems, processor, memory, graphics, network and storage): [System requirements](../../documentation/reference/system-requirements.md).

## Windows (`.exe`)

1. Download `AxcenityEditor-*-windows-x86_64.exe`.
2. If **Windows protected your PC** (SmartScreen) appears, choose **More info**, then **Run anyway**, after you have checked you trust the file.
3. The setup wizard shows the license, then the install folder (default: `%LOCALAPPDATA%\Programs\Axcenity Engine`; no administrator rights needed). If the editor is open, setup asks you to close it first.
4. On the last page, choose whether to open the editor now and whether to add a desktop shortcut. **Axcenity Editor** is in the Start menu.

The editor and the player open without a terminal window. Run from a terminal (`axcenity-editor --version`), they still print there.

Uninstall from **Settings > Apps > Axcenity Editor**. Project folders are never removed. The uninstaller offers to remove your editor settings and global assets (`%APPDATA%\Axcenity Editor`) too; that's off unless you tick it.

## macOS

> **Apple note:** the Mac app isn't signed by Apple (that needs a paid Apple Developer membership), so macOS blocks a `.dmg` downloaded in a browser until you allow it. Anyone who publishes their own game for Mac, iPhone or iPad needs their own [Apple Developer](https://developer.apple.com/programs/) membership to sign it.

### From the Terminal (no warning)

Open **Terminal** and paste:

```bash
curl -fsSL https://raw.githubusercontent.com/Axcenity-Studios/Axcenity-Engine/main/packaging/macos/install.sh | bash
```

It downloads the newest release's `.dmg` with `curl`, checks it against the release's `SHA256SUMS.txt`, copies **Axcenity Editor** into `/Applications` (or `~/Applications` if you can't write there) and opens it. Run the same command again to update. `--version 0.4.0-alpha.1` installs a given release, `--dest FOLDER` another folder, `--no-open` skips opening it; pass options after `bash -s --`, for example `... | bash -s -- --version 0.4.0-alpha.1`.

Why it opens without a warning: Gatekeeper only checks files carrying the quarantine mark that browsers, Mail and AirDrop add. `curl` doesn't add it, and the app is signed ad hoc (which Apple Silicon needs), so it opens like an app you built yourself. The script is [`packaging/macos/install.sh`](../../packaging/macos/install.sh); read it first if you like.

### From the disk image (`.dmg`)

1. Download `AxcenityEditor-*-macos-universal.dmg` (Apple Silicon and Intel).
2. Open it. Agree to the Apache License 2.0.
3. In the window that opens, drag **Axcenity Editor** onto **Applications**, then eject the disk image.
4. The first open is blocked because the build is not notarized: open it once so macOS shows the warning, then **System Settings > Privacy & Security > Open Anyway** and confirm. (Before macOS 15, **Control-click** the app, choose **Open**, then confirm.)

## Debian, Ubuntu and similar (`.deb`)

Double-click the `.deb` to open your software centre, or:

```bash
sudo apt install ./AxcenityEditor-*-linux-x86_64.deb
```

That puts the editor in `/opt/axcenity`, a menu entry, and `axcenity-editor` / `axcenity-player` / `axcenity-server` on your `PATH`. You also want a Vulkan driver, for example `mesa-vulkan-drivers` (already a recommended package).

Remove with `sudo apt remove axcenity-editor`.

## Fedora, RHEL, openSUSE (`.rpm`)

Double-click the `.rpm`, or:

```bash
sudo dnf install ./AxcenityEditor-*-linux-x86_64.rpm
# openSUSE:
sudo zypper install ./AxcenityEditor-*-linux-x86_64.rpm
```

Same layout as the `.deb`: `/opt/axcenity` and commands on your `PATH`.

## Arch Linux (`.pkg.tar.zst`)

```bash
sudo pacman -U AxcenityEditor-*-linux-x86_64.pkg.tar.zst
```

Needs `vulkan-icd-loader` and a vendor ICD (`vulkan-radeon`, `vulkan-intel`, or NVIDIA's).

## Portable tarball (`.tar.gz`)

```bash
tar -xzf AxcenityEditor-*-linux-x86_64.tar.gz
cd AxcenityEditor-*-linux-x86_64
./axcenity-editor
```

Install a Vulkan driver for your GPU (`mesa-vulkan-drivers` on Debian/Fedora; `vulkan-icd-loader` plus a vendor package on Arch). On an X11 desktop you also need `libxkbcommon-x11` (`libxkbcommon-x11-0` on Debian and Ubuntu), which desktop installs normally have; without it the editor and player stop at start with "Library libxkbcommon-x11.so could not be loaded". Nothing is copied into system folders.

## AppImage

```bash
chmod +x AxcenityEditor-*-linux-x86_64.AppImage
./AxcenityEditor-*-linux-x86_64.AppImage
```

You can also double-click it after marking it executable. Optional: [AppImageLauncher](https://github.com/TheAssassin/AppImageLauncher) to add a menu entry. Same Vulkan driver requirement as the tarball.

## Updating

The editor looks for new releases on GitHub once a day (Settings > Updates: the channel to follow, how often, or Check now). It only says an update is there after checking the release's signed manifest, and it never installs anything without asking.

- **Windows setup and the Linux `.tar.gz`** update themselves: Settings > Updates > **Download and install**, then **Restart and install**. The editor asks you to save, closes, swaps its folder for the new version, checks the new version starts, and opens your project again. If the new version doesn't start, the old one is put back. **Roll back** in the same place returns to the version it replaced. Your projects, settings and saves are never touched.
- **`.deb`, `.rpm` and Arch packages** update from the editor too (releases after 0.3.0-alpha.1): Settings > Updates > **Download and install** downloads the release's package of the same kind, checks it against the signed manifest, and hands it to your package manager (`dnf`, `zypper` or `rpm`; `apt-get`; `pacman`). Your system asks for your password, since the package is installed for the whole computer. When it's done, **Restart now** opens the new version. There's no Roll back for packages; install the older package by hand instead. Without polkit's `pkexec` or a password prompt, install the downloaded package the same way as the first time.
- **AppImage** (releases after 0.3.0-alpha.1): **Download and install** replaces the AppImage file with the new one, then **Restart now** opens it. The folder the AppImage is in must be writable.
- **macOS**: Settings > Updates says a new version is out and links it. Run the Terminal command above again to update, or install the new `.dmg` the same way as the first time.
- Copies from before these versions (an `.rpm`, `.deb`, Arch package or AppImage of 0.3.0-alpha.1 or older): Settings > Updates says a new version is out and links it; install it the same way as the first time. After that one manual update, later ones come through the editor.

Opening a project from an older Axcenity asks before upgrading it, and keeps a copy of its files from before in the project's `.axcenity/previous/<format>/` folder. After the upgrade, an older Axcenity can't open it; open that copy instead.
