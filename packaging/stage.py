"""Assembles the files that every installer and archive ships.

The editor looks for the current-OS player beside itself, and other OS players
under `players/<os>/` beside itself. This layout matches that, on every package.

`tools/` holds the Luau language server the editor's script tabs check with
(`fetch_luau_lsp.py`, pinned by `luau-lsp.toml`), beside its license.

`assets/characters/` is the character library Character Studio offers (its
catalogue, the base models' and items' manifests and the files they name):
the editor looks for it beside itself and copies it into its own data folder.
The stylized package is also built into the editor; the realistic one's model
is too big to be.

`install.json` says how the copy was installed, so the editor knows whether it
can update itself (`crates/release/src/install.rs`). The stage gets its OS's
main kind; `packaging/linux/build-packages.sh` rewrites it for the AppImage and
the system packages.
"""

from __future__ import annotations

import argparse
import json
import platform
import shutil
import stat
from pathlib import Path

import fetch_luau_lsp

ROOT = Path(__file__).resolve().parents[1]
CHARACTERS = ROOT / "assets" / "characters"
GUIDES = Path(__file__).resolve().parent / "guides"
BRAND = ROOT / "assets" / "branding"
THIRD_PARTY_LICENSES = ("THIRD_PARTY_LICENSES.txt", "THIRD_PARTY_LICENSES.html")
# What each OS's stage is installed as, unless --install-kind says otherwise.
DEFAULT_KIND = {"windows": "windows-setup", "macos": "macos-dmg", "linux": "linux-tarball"}
INSTALL_KINDS = ("windows-setup", "linux-tarball", "appimage", "deb", "rpm", "pacman", "macos-dmg")


def write_install_marker(folder: Path, kind: str) -> None:
    """Writes `install.json` (read by `InstallKind::of_folder`)."""
    text = json.dumps({"schema": 1, "kind": kind}) + "\n"
    (folder / "install.json").write_text(text, encoding="utf-8", newline="\n")


def copy_file(src: Path, dst: Path, executable: bool = False) -> None:
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dst)
    if executable and dst.exists():
        mode = dst.stat().st_mode
        dst.chmod(mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)


def character_library_files(root: Path = CHARACTERS) -> list[str]:
    """The files of the character library in `root` an editor needs, relative
    to `root`: `catalogue.json`, every manifest it lists and every file a
    manifest names (a base model's or item's model, a groom's cards, strands
    and mesh, thumbnails, variants' pictures), and every preset it lists
    (`*.preset.json`) with its picture. Build scripts, sources and QA files
    stay behind."""
    catalogue = json.loads((root / "catalogue.json").read_text(encoding="utf-8"))
    files = {"catalogue.json"}

    def named(manifest_path: str, relative: str | None) -> None:
        if relative:
            path = (root / manifest_path).parent / relative
            files.add(path.resolve().relative_to(root.resolve()).as_posix())

    for entry in catalogue.get("bases", []) + catalogue.get("items", []):
        manifest_path = entry["manifest"]
        files.add(manifest_path)
        manifest = json.loads((root / manifest_path).read_text(encoding="utf-8"))
        model = manifest.get("model") or {}
        named(manifest_path, model.get("file"))
        groom = manifest.get("groom") or {}
        named(manifest_path, (groom.get("cards") or {}).get("file"))
        named(manifest_path, (groom.get("mesh") or {}).get("file"))
        named(manifest_path, groom.get("strands"))
        named(manifest_path, manifest.get("thumbnail"))
        for variant in manifest.get("variants", []):
            named(manifest_path, variant.get("thumbnail"))
    for entry in catalogue.get("presets", []):
        files.add(entry["file"])
        preset = json.loads((root / entry["file"]).read_text(encoding="utf-8"))
        named(entry["file"], (preset.get("preset") or {}).get("thumbnail"))
    return sorted(files)


def stage_character_library(out: Path) -> None:
    """Copies the character library's files into the payload's
    `assets/characters/`."""
    for relative in character_library_files():
        target = out / "assets" / "characters" / relative
        copy_file(CHARACTERS / relative, target)


def stage(args: argparse.Namespace) -> None:
    out = Path(args.out)
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)

    editor_name = "axcenity-editor.exe" if args.os == "windows" else "axcenity-editor"
    player_name = "axcenity-player.exe" if args.os == "windows" else "axcenity-player"
    copy_file(Path(args.editor), out / editor_name, executable=args.os != "windows")
    copy_file(Path(args.player_native), out / player_name, executable=args.os != "windows")
    if args.updater:
        # Installs in-app updates (`crates/updater`); the editor runs the
        # new release's copy, so every update archive carries one.
        updater_name = "axcenity-updater.exe" if args.os == "windows" else "axcenity-updater"
        copy_file(Path(args.updater), out / updater_name, executable=args.os != "windows")

    players = (
        ("windows", args.player_windows, "axcenity-player.exe"),
        ("macos", args.player_macos, "axcenity-player"),
        ("linux", args.player_linux, "axcenity-player"),
    )
    for os_name, source, name in players:
        if source is None:
            # Only a local check leaves one out (`--allow-missing-players`).
            print(f"no {os_name} player: Build Game > For {os_name} won't work from this package")
            continue
        copy_file(Path(source), out / "players" / os_name / name, executable=os_name != "windows")

    if args.no_luau_lsp:
        # Only a local check offline leaves it out.
        print("no luau-lsp: script tabs won't type-check until it's downloaded in the editor")
    else:
        # The release builds are x86_64 (macOS's luau-lsp is universal);
        # a local check on an Arm machine stages its own kind.
        same_os = {"windows": "Windows", "macos": "Darwin", "linux": "Linux"}[args.os] == platform.system()
        arch = fetch_luau_lsp.host_arch() if same_os else "x86_64"
        fetch_luau_lsp.fetch(args.os, out / "tools", arch)

    stage_character_library(out)
    shutil.copy2(ROOT / "LICENSE", out / "LICENSE")
    shutil.copy2(ROOT / "NOTICE", out / "NOTICE")
    # The licenses of the Rust libraries in the programs (cargo-about,
    # docs/project/licensing.md).
    for name in THIRD_PARTY_LICENSES:
        shutil.copy2(ROOT / name, out / name)
    guide = GUIDES / f"{args.os}.txt"
    shutil.copy2(guide, out / "INSTALL.txt")
    write_install_marker(out, args.install_kind or DEFAULT_KIND[args.os])

    print(f"staged {args.os} payload in {out}")


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--os", required=True, choices=("windows", "macos", "linux"))
    p.add_argument("--editor", required=True, help="path to the host editor binary")
    p.add_argument("--player-native", required=True, help="path to the host player binary")
    p.add_argument(
        "--updater",
        help="path to the host axcenity-updater (required on Windows and Linux, which update in-app)",
    )
    p.add_argument("--player-windows")
    p.add_argument("--player-macos")
    p.add_argument("--player-linux")
    p.add_argument("--out", required=True, help="directory to write the payload into")
    p.add_argument(
        "--install-kind",
        choices=INSTALL_KINDS,
        help="what install.json records (default: the OS's main package)",
    )
    p.add_argument(
        "--no-luau-lsp",
        action="store_true",
        help="leave out the Luau language server (offline local checks; releases ship it)",
    )
    p.add_argument(
        "--allow-missing-players",
        action="store_true",
        help="leave out other-OS players that weren't given (local checks; releases ship all three)",
    )
    return p


if __name__ == "__main__":
    parser = build_parser()
    arguments = parser.parse_args()
    if arguments.os in ("windows", "linux") and not arguments.updater:
        parser.error("--updater is required on Windows and Linux: their installs update in-app")
    if not arguments.allow_missing_players:
        for flag in ("player_windows", "player_macos", "player_linux"):
            if getattr(arguments, flag) is None:
                parser.error(f"--{flag.replace('_', '-')} is required (or --allow-missing-players)")
    stage(arguments)
