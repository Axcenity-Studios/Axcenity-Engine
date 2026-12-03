# Licensing and branding

The engine license, credits, and logo files.

- The engine is **Apache-2.0**. The `NOTICE` reads: "Built with Axcenity Engine, © 2026 Paul Janota and contributors."
- Every new dependency must be license-compatible with Apache-2.0 (MIT, Apache-2.0, BSD, Zlib and similar are fine; no GPL). `about.toml` lists the licenses accepted; `cargo about generate --fail` stops on any other.
- **Third-party licenses.** `THIRD_PARTY_LICENSES.txt` and `THIRD_PARTY_LICENSES.html` list every Rust library in the shipped programs, with its license text, for every OS. Both come from [cargo-about](https://github.com/EmbarkStudios/cargo-about) (`cargo install cargo-about --locked`) with one config, `about.toml`, and one template each. After adding, removing or updating a dependency, regenerate both:

  ```
  cargo about generate --fail about.hbs -o THIRD_PARTY_LICENSES.html
  cargo about generate --fail about-text.hbs -o THIRD_PARTY_LICENSES.txt
  ```

  The text template prints fields with `{{{ }}}` so nothing is HTML-escaped. cargo-about reads a crate's own license files only: a license or NOTICE in a crate's subfolder (OpenUSD's in `openusd` and `openusd-schemas`) goes in `NOTICE` by hand. A new crate that bundles C or C++ code or other projects' files needs that check.
- **What ships them.** Every editor package (the stage in `packaging/stage.py`, the Windows installer, the `.deb`, `.rpm`, pacman package, AppImage and macOS disk image) carries `LICENSE`, `NOTICE` and both third-party files; `scripts/check-packages.py` fails without them. A built game's `LICENSES.txt` is the player's license, `NOTICE` and `THIRD_PARTY_LICENSES.txt` together (`build_game::game_licenses`), since every game's program is Axcenity's player: Apache-2.0 and the libraries' licenses ask for their text with every copy. The sample Dockerfile copies the three files into the image.
- **MPL-2.0 libraries** (`symphonia`, `audio_thread_priority`, `triple_buffer`) are used unmodified from crates.io, which the third-party files say along with where their source is. Changing one of their files would mean publishing that file's source under MPL-2.0: patch them only with that in mind.
- **Patched crates** in `vendor/` keep their license files, mark each change `AXCENITY PATCH` (Apache-2.0 §4(b)) and are named in `NOTICE` (`vendor/README.md`).
- **Sample and test assets** need a known source and license like any other file in the repository: never a model or texture taken from a game or a store whose license doesn't allow redistribution. The AWP model was removed on 2026-12-02 for this (it came from Counter-Strike 2).
- Games made with the engine belong to their creators, with no royalties.

- `assets/branding/` holds the engine's logo, supplied by the developer. See its `README.md` for which file is for what. GitHub release installers (NSIS wizard, macOS disk image) draw their pictures from those files via `packaging/generate-assets.py`.
- The editor and the player use `icon-256.png` as their window icon, built in with `include_bytes!` (the player decodes it with the `png` crate, the editor with eframe). Windows and X11 show window icons; macOS and Wayland ignore them, so the app bundle and desktop file icons come with export (`icon.ico` and `icon.png` are ready for it).
- The logo is a black geometric A (the mark) with the name beside it (the wordmark), in black, white and gray only. `assets/branding/build.py` keys the white out of `mark-source.png` and `wordmark-source.png` by brightness and writes the logo in black and in white on a transparent background. The window icon is the white A on a rounded charcoal tile with see-through corners.
- The prototype textures (`assets/textures/prototype/`) are Kenney's, CC0 1.0 (`LICENSE.txt` beside them), compatible with Apache-2.0. Credit is optional, and given in that folder's `README.md`.
- The default sky (`assets/sky/partly-cloudy-sky.hdr`, embedded by the `project` crate and written into new blank projects) is *Kloofendal 48d Partly Cloudy (Pure Sky)* by Greg Zaal and Jarod Guest from Poly Haven, CC0 1.0 (`LICENSE.txt` beside it), compatible with Apache-2.0. Credit is optional, and given in that folder's `README.md`.
- Fonts (`assets/fonts/`, SIL Open Font License 1.1, compatible with Apache-2.0 for bundling) carry their license in each font file's own metadata, which the OFL accepts, and their OFL texts are beside them; icons (`egui-phosphor`, MIT) are in the third-party files.
- Multiplayer (Phase 63) uses `renet`, `renet_netcode` and `renetcode` (MIT OR Apache-2.0), which bring `chacha20poly1305`, `chacha20`, `poly1305`, `aead`, `cipher`, `inout`, `universal-hash`, `opaque-debug` and `rand_core` (MIT OR Apache-2.0) and `octets` (BSD-2-Clause). They go in the generated credits.
- glTF loading (Phase 17) uses `gltf` and `gltf-json` (MIT OR Apache-2.0) and, for textures, `image` (MIT OR Apache-2.0) with its PNG, JPEG, TGA and BMP decoders. Sky images (graphics Phase 16) add its Radiance HDR decoder and its OpenEXR one, which brings `exr` and `lebe` (BSD-3-Clause), `zune-inflate` (MIT OR Apache-2.0 OR Zlib), `bit_field` and `half` (MIT OR Apache-2.0), and `pulp`, `raw-cpuid` and `reborrow` (MIT). FBX loading uses `ufbx` (the Rust bindings and the bundled C library, MIT OR Unlicense; we take it under MIT). All of them go in the generated credits.
- The editor's Depot (`crates/toolbox`, never in a built game) uses `ureq` with `rustls` (MIT OR Apache-2.0) and `zip` (MIT) for downloads, `rusqlite` and `libsqlite3-sys` (MIT) with the bundled SQLite (public domain) for its metadata database, and `md-5` (MIT OR Apache-2.0) to check downloads. They go in the editor's generated credits once it is shipped. Assets it downloads keep their own licences, which it records per asset.
