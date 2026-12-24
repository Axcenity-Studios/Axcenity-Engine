//! Build Game for the web (ADR-0068, browser plan W2): a folder of files any
//! web server serves, played in a browser with WebGPU.
//!
//! The web player is a folder, not a program: the page (`index.html`), its
//! answers to the C library's system calls (`wasi.js`), what it asks of the
//! browser (`browser.js`: kept saves, sound and the pointer lock after a
//! click) and wasm-bindgen's
//! output in `pkg/` (the engine, `axcenity_player_web_bg.wasm`, and the
//! script that loads it). An installed editor ships it in `players/web/`;
//! an editor run from the engine's source tree compiles it
//! ([`compile`]). A build copies those files with the game's name in the
//! page's title, `game.axgame`, the notices and a `README.txt` on hosting
//! it, and zips the folder's files at the zip's top, as itch.io takes them.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use axcenity_project as project;

use super::{
    BuildReport, BuiltGame, ExportTarget, Layout, Prepared, Profile, Progress, asset_credits,
    game_licenses, write_archive,
};

/// The engine's file in the web player's folder.
pub const ENGINE_FILE: &str = "axcenity_player_web_bg.wasm";
/// [`ENGINE_FILE`]'s place in the web player's folder.
pub const ENGINE_PATH: &str = "pkg/axcenity_player_web_bg.wasm";
/// The script wasm-bindgen writes beside the engine, which the page loads.
const SCRIPT_PATH: &str = "pkg/axcenity_player_web.js";
/// The page and its system calls, beside `pkg/`.
const PAGE: &str = "index.html";
const WASI: &str = "wasi.js";
const BROWSER: &str = "browser.js";
/// Where the source tree keeps the page (`crates/player-web/web`).
const PAGE_SOURCES: &str = "crates/player-web/web";
/// wasi-sdk's release the web player's C and C++ are compiled with
/// (`scripts/web/toolchain.sh` downloads the same).
pub const WASI_SDK_VERSION: &str = "34";

/// The folder beside the page with the built-in files the page fetches
/// after the engine starts (W4).
const ENGINE_FILES: &str = "engine";

/// Those files, by their path under the repository's `assets/` and under
/// [`ENGINE_FILES`]: the fonts but the default, and the photographed
/// materials' maps (`axcenity_player::streamed_files`, the same list).
fn engine_files() -> impl Iterator<Item = &'static str> {
    axcenity_render::streamed_font_files().chain(axcenity_scene::streamed_surface_files())
}

/// The web player's folder, from its engine's path (`<folder>/pkg/…`).
fn player_folder(engine: &Path) -> &Path {
    engine
        .parent()
        .and_then(Path::parent)
        .unwrap_or_else(|| Path::new("."))
}

/// `text` safe inside HTML.
fn html_escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The page with `name` as its title, which it also shows while loading.
fn page_for(page: &str, name: &str) -> String {
    match (page.find("<title>"), page.find("</title>")) {
        (Some(start), Some(end)) if start < end => format!(
            "{}<title>{}{}",
            &page[..start],
            html_escaped(name),
            &page[end..]
        ),
        _ => page.to_owned(),
    }
}

/// `README.txt` beside the page: how to play and host the folder.
fn readme(name: &str, zip: &str) -> String {
    format!(
        "{name} for web browsers\n\
         \n\
         This folder is the game as a web page. Browsers only run it from a web server, not\n\
         from a file opened on this computer.\n\
         \n\
         Try it on this computer: in this folder run\n\
         \n\
         \x20   python3 -m http.server 8000\n\
         \n\
         and open http://localhost:8000 in the browser.\n\
         \n\
         Put it online: upload the folder's files to any static web host, with index.html at\n\
         the top. For example:\n\
         \n\
         - itch.io: make an HTML game and upload {zip} (it sits beside this folder).\n\
         - GitHub Pages, Cloudflare Pages or Netlify: publish this folder as the site.\n\
         \n\
         Players need a browser with WebGPU: a current Chrome or Edge (Windows, macOS,\n\
         ChromeOS, Android), Safari 26 (macOS, iPhone, iPad) or Firefox on Windows. Chrome on\n\
         Linux needs WebGPU turned on in chrome://flags. The game starts when the player\n\
         clicks Play, as browsers allow sound only after a click.\n\
         \n\
         In a browser the game runs on one thread. Its saves and settings are kept in the\n\
         browser for this page's address: moving the game to another address starts them\n\
         afresh.\n\
         \n\
         Multiplayer: browsers can't use the game's UDP port, so start the server with\n\
         --websocket <port> (axcenity-server, or the player with --host) and open the page\n\
         with ?join=ws://<server address>:<port>. That isn't encrypted: on the internet, put a\n\
         web server with a certificate in front of the port and use its wss:// address.\n"
    )
}

/// Writes the prepared game for the web into `<destination>/<Game>/Web/`
/// with the web player whose engine is at `engine` (see the module).
pub(super) fn write_game(
    folder: &Path,
    destination: &Path,
    engine: &Path,
    archive: bool,
    profile: &Profile,
    prepared: &Prepared,
    progress: &mut dyn FnMut(Progress),
) -> Result<BuiltGame, String> {
    progress(Progress::new("Writing the game's files", 0.0));
    let player = player_folder(engine);
    let manifest = project::read_manifest(folder);
    let name = manifest
        .as_ref()
        .map(|manifest| manifest.name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Axcenity game".to_owned());
    let mut notes = Vec::new();
    if manifest
        .as_ref()
        .is_some_and(|manifest| manifest.steam.is_some())
    {
        notes.push("The game is on Steam: in a web page it plays without Steam.".to_owned());
    }
    if manifest
        .as_ref()
        .is_some_and(|manifest| manifest.vr != project::VrSupport::Off)
    {
        notes.push(
            "The game's VR Headset setting doesn't apply in a web page: it plays on the screen."
                .to_owned(),
        );
    }
    let mut report = BuildReport::new(
        folder,
        profile.name,
        profile.settings,
        ExportTarget::Web.directory(),
        &prepared.game,
        &prepared.packed,
    );

    let layout = Layout::new(destination, &name, ExportTarget::Web);
    layout.clear_previous()?;
    let mut written: Vec<(PathBuf, bool)> = Vec::new();
    let mut write = |relative: &str, bytes: &[u8]| -> Result<(), String> {
        let path = layout.folder.join(relative);
        let failed = |err: io::Error| format!("could not write `{}`: {err}", path.display());
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(failed)?;
        }
        std::fs::write(&path, bytes).map_err(failed)?;
        written.push((PathBuf::from(relative), false));
        Ok(())
    };
    let read = |relative: &str| -> Result<Vec<u8>, String> {
        let path = player.join(relative);
        std::fs::read(&path)
            .map_err(|err| format!("the web player's `{}` can't be read: {err}", path.display()))
    };
    let page = String::from_utf8_lossy(&read(PAGE)?).into_owned();
    write(PAGE, page_for(&page, &name).as_bytes())?;
    write(WASI, &read(WASI)?)?;
    write(BROWSER, &read(BROWSER)?)?;
    write(SCRIPT_PATH, &read(SCRIPT_PATH)?)?;
    write(ENGINE_PATH, &read(ENGINE_PATH)?)?;
    for file in engine_files() {
        let path = format!("{ENGINE_FILES}/{file}");
        write(&path, &read(&path)?)?;
    }
    progress(Progress::new("Writing the game's files", 0.4));
    write("game.axgame", &prepared.game)?;
    write("LICENSES.txt", game_licenses().as_bytes())?;
    if let Some(text) = asset_credits(folder)? {
        write("CREDITS.txt", text.as_bytes())?;
    }
    let program = layout.program_name.clone();
    let zip_name = format!("{program}-web.zip");
    write("README.txt", readme(&name, &zip_name).as_bytes())?;

    // itch.io takes a zip with `index.html` at its top (Build Game always
    // asks for one, see `needs_archive`).
    let zip = if archive {
        progress(Progress::new("Zipping the game", 0.7));
        let zip = layout.game.join(&zip_name);
        write_archive(&layout.folder, &written, "", &zip)
            .map_err(|err| format!("could not write `{}`: {err}", zip.display()))?;
        Some(zip)
    } else {
        None
    };

    report.engine_version = env!("CARGO_PKG_VERSION").to_owned();
    report.problems = prepared.problems.clone();
    report.uncooked = prepared
        .cooked
        .failed
        .iter()
        .map(|(path, reason)| format!("{path}: {reason}"))
        .collect();
    report.notes = notes.clone();
    report.seconds = prepared.started.elapsed().as_secs_f64();
    std::fs::create_dir_all(&layout.reports)
        .and_then(|()| report.write(&layout.reports))
        .map_err(|err| format!("could not write the build report: {err}"))?;
    Ok(BuiltGame {
        run: layout.folder.join(PAGE),
        folder: layout.folder.clone(),
        cooked: prepared.cooked.cooked,
        uncooked: prepared.cooked.failed.clone(),
        archive: zip,
        unsigned: None,
        notes,
        steam_note: None,
        vr_note: None,
        report,
        report_path: layout.reports.join(project::BUILD_REPORT_TEXT_FILE),
    })
}

/// Whether `folder` holds an earlier web build (its page and game).
pub(super) fn is_earlier_build(folder: &Path) -> bool {
    folder.join(PAGE).is_file() && folder.join("game.axgame").is_file()
}

/// What compiling the web player from the source tree needs, set up by
/// `scripts/web/toolchain.sh` (the one place the C and C++ compilers and
/// the Rust flags are written down): cargo's environment and folder, and
/// the wasm-bindgen program.
pub struct Toolchain {
    /// Environment variables for cargo.
    pub env: Vec<(String, OsString)>,
    /// Where cargo runs: the source tree, or a link to it without spaces.
    pub folder: PathBuf,
    /// wasm-bindgen's command-line program.
    pub bindgen: PathBuf,
}

/// The variables `web_toolchain` sets that cargo needs.
const TOOLCHAIN_VARIABLES: [&str; 8] = [
    "WASI_SDK_PATH",
    "CC_wasm32_unknown_unknown",
    "CXX_wasm32_unknown_unknown",
    "AR_wasm32_unknown_unknown",
    "CXXSTDLIB_wasm32_unknown_unknown",
    "CFLAGS_wasm32_unknown_unknown",
    "CXXFLAGS_wasm32_unknown_unknown",
    "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS",
];

/// A program on the PATH or in cargo's own folder.
fn find_program(name: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    let cargo_bin = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".cargo")))
        .map(|home| home.join("bin"));
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .chain(cargo_bin)
        .map(|folder| folder.join(&file))
        .find(|path| path.is_file())
}

/// Why this computer can't compile the web player, or `None` when it can
/// (wasi-sdk is downloaded on the first build if it isn't there).
pub fn missing_tools() -> Option<String> {
    if cfg!(windows) {
        return Some(
            "The web player is compiled on Linux or macOS for now. Build the web version \
             there, or put a released web player in `players/web` beside the editor."
                .to_owned(),
        );
    }
    if find_program("wasm-bindgen").is_none() {
        return Some(
            "The web player needs wasm-bindgen: run `cargo install wasm-bindgen-cli \
             --version 0.2.129 --locked` (the version in Cargo.lock)."
                .to_owned(),
        );
    }
    None
}

/// Sets up compiling the web player in `workspace`: runs
/// `scripts/web/toolchain.sh`, which downloads wasi-sdk into
/// `target/wasi-sdk` the first time, and reads what it set.
pub fn toolchain(workspace: &Path) -> Result<Toolchain, String> {
    if let Some(why) = missing_tools() {
        return Err(why);
    }
    let bindgen = find_program("wasm-bindgen").unwrap_or_default();
    let output = Command::new("bash")
        .arg("-c")
        .arg(r#"source scripts/web/toolchain.sh && web_toolchain "$1" download && env -0"#)
        .arg("toolchain")
        .arg(workspace)
        .current_dir(workspace)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("could not run bash to set up the web player's compilers: {err}"))?;
    if !output.status.success() {
        return Err(format!(
            "wasi-sdk {WASI_SDK_VERSION}, which compiles the web player's C++, couldn't be \
             set up in target/wasi-sdk (is the network reachable?). Download it from \
             github.com/WebAssembly/wasi-sdk/releases and set WASI_SDK_PATH, or run \
             `scripts/web/build.sh` once. {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let set: Vec<(String, String)> = String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    let value = |name: &str| {
        set.iter()
            .find(|(key, _)| key == name)
            .map(|(_, v)| v.clone())
    };
    let folder = value("PWD").map_or_else(|| workspace.to_owned(), PathBuf::from);
    let mut env = Vec::new();
    for name in TOOLCHAIN_VARIABLES {
        let value =
            value(name).ok_or_else(|| format!("scripts/web/toolchain.sh didn't set {name}"))?;
        env.push((name.to_owned(), OsString::from(value)));
    }
    Ok(Toolchain {
        env,
        folder,
        bindgen,
    })
}

/// Makes the web player's folder in `target_dir/game-web` from the
/// compiled engine at `wasm`: wasm-bindgen's output in `pkg/`, and the
/// page and `wasi.js` from the source tree. Returns the engine's path in it.
pub fn finish(
    toolchain: &Toolchain,
    workspace: &Path,
    target_dir: &Path,
    wasm: &Path,
) -> Result<PathBuf, String> {
    let folder = target_dir.join("game-web");
    let output = Command::new(&toolchain.bindgen)
        // Function names only make a crash's stack readable, and are a
        // seventh of the download.
        .args(["--target", "web", "--remove-name-section", "--out-dir"])
        .arg(folder.join("pkg"))
        .arg(wasm)
        .stdin(Stdio::null())
        .output()
        .map_err(|err| {
            format!(
                "could not run wasm-bindgen (`{}`): {err}",
                toolchain.bindgen.display()
            )
        })?;
    if !output.status.success() {
        return Err(format!(
            "wasm-bindgen failed (is it the version in Cargo.lock?): {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let sources = [PAGE, WASI, BROWSER]
        .into_iter()
        .map(|file| (workspace.join(PAGE_SOURCES).join(file), folder.join(file)));
    let built_in = engine_files().map(|file| {
        (
            workspace.join("assets").join(file),
            folder.join(ENGINE_FILES).join(file),
        )
    });
    for (from, to) in sources.chain(built_in) {
        let copied = to
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::copy(&from, &to));
        copied.map_err(|err| format!("could not copy `{}`: {err}", from.display()))?;
    }
    Ok(folder.join(ENGINE_PATH))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_takes_the_games_name_as_its_title() {
        let page = "<head><title>Axcenity game</title></head>";
        assert_eq!(
            page_for(page, "Rock & <Roll>"),
            "<head><title>Rock &amp; &lt;Roll&gt;</title></head>"
        );
        assert_eq!(page_for("no title", "X"), "no title");
    }

    #[test]
    fn the_web_players_folder_is_above_its_engine() {
        let engine = Path::new("/editor/players/web").join(ENGINE_PATH);
        assert_eq!(player_folder(&engine), Path::new("/editor/players/web"));
        assert_eq!(
            ExportTarget::Web.program_beside(
                super::super::Program::Player,
                Path::new("/editor/axcenity-editor")
            ),
            engine
        );
    }

    /// W2: a web build is the page titled with the game's name, its
    /// scripts, the engine and the game, and a zip of them with
    /// `index.html` at its top; a rebuild replaces it.
    #[test]
    fn a_web_build_is_the_page_the_engine_and_the_game_and_a_zip_of_them() {
        let root = std::env::temp_dir().join(format!("axcenity-build-web-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let project = root.join("project");
        std::fs::create_dir_all(&project).unwrap();
        let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/part");
        for file in ["axcenity.json", "world.json"] {
            std::fs::copy(samples.join(file), project.join(file)).unwrap();
        }
        let player = root.join("players/web");
        std::fs::create_dir_all(player.join("pkg")).unwrap();
        std::fs::write(
            player.join(PAGE),
            "<html><head><title>Axcenity game</title></head></html>",
        )
        .unwrap();
        for (file, text) in [
            (WASI, "wasi"),
            (BROWSER, "browser"),
            (SCRIPT_PATH, "script"),
            (ENGINE_PATH, "engine"),
        ] {
            std::fs::write(player.join(file), text).unwrap();
        }
        for file in engine_files() {
            let path = player.join(ENGINE_FILES).join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, file).unwrap();
        }
        let engine = player.join(ENGINE_PATH);
        let build = || {
            super::super::build_game(
                &project,
                &root.join("out"),
                ExportTarget::Web,
                &engine,
                true,
            )
            .unwrap()
        };
        let built = build();
        let web = root.join("out/Hello Part/Web");
        assert_eq!(built.folder, web);
        assert_eq!(built.run, web.join(PAGE));
        let page = std::fs::read_to_string(web.join(PAGE)).unwrap();
        assert!(page.contains("<title>Hello Part</title>"), "{page}");
        assert_eq!(std::fs::read(web.join(ENGINE_PATH)).unwrap(), b"engine");
        assert!(web.join("game.axgame").is_file());
        assert!(web.join("README.txt").is_file());
        let zip = built.archive.unwrap();
        assert_eq!(zip, root.join("out/Hello Part/Hello Part-web.zip"));
        let zip = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
        let mut names: Vec<&str> = zip.file_names().collect();
        names.sort();
        // The built-in files the page fetches after the start, each once.
        let engine: Vec<&str> = names
            .iter()
            .filter_map(|name| name.strip_prefix("engine/"))
            .collect();
        assert_eq!(engine.len(), engine_files().count());
        assert!(engine.contains(&"fonts/Inter-Regular.ttf"), "{engine:?}");
        assert!(engine.contains(&"surfaces/brick_color.jpg"), "{engine:?}");
        assert!(!engine.contains(&"fonts/Montserrat-Regular.ttf"));
        names.retain(|name| !name.starts_with("engine/"));
        assert_eq!(
            names,
            [
                "LICENSES.txt",
                "README.txt",
                "browser.js",
                "game.axgame",
                "index.html",
                "pkg/axcenity_player_web.js",
                "pkg/axcenity_player_web_bg.wasm",
                "wasi.js",
            ]
        );
        std::fs::write(web.join("stale.txt"), "old").unwrap();
        build();
        assert!(!web.join("stale.txt").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The whole way from the source tree: the web player compiled with
    /// the toolchain script and wasm-bindgen, then Hello Part built with
    /// it. Minutes the first time, so only by hand:
    /// `AXCENITY_WEB_TARGET_DIR=<folder> cargo test -p axcenity-editor
    /// compiles_the_web_player -- --ignored` (wasi-sdk is downloaded into
    /// `target/wasi-sdk` unless `WASI_SDK_PATH` is set).
    #[test]
    #[ignore = "compiles the web player: minutes, needs wasm-bindgen and the wasm32 target"]
    fn compiles_the_web_player_from_the_source_tree_and_builds_with_it() {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let workspace = workspace.canonicalize().unwrap();
        let target_dir = std::env::var_os("AXCENITY_WEB_TARGET_DIR")
            .map_or_else(|| workspace.join("target"), PathBuf::from);
        let stop = std::sync::atomic::AtomicBool::new(false);
        let engine = super::super::player::compile_program(
            super::super::Program::Player,
            &workspace,
            &target_dir,
            ExportTarget::Web,
            &stop,
            &mut |step| eprintln!("{}", step.text),
        )
        .unwrap();
        assert_eq!(engine, target_dir.join("game-web").join(ENGINE_PATH));
        for file in [PAGE, WASI, BROWSER, SCRIPT_PATH] {
            assert!(target_dir.join("game-web").join(file).is_file(), "{file}");
        }
        for file in engine_files() {
            let path = target_dir.join("game-web").join(ENGINE_FILES).join(file);
            assert!(path.is_file(), "{file}");
        }
        let out = std::env::temp_dir().join(format!("axcenity-web-e2e-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        let built = super::super::build_game(
            &workspace.join("crates/samples/projects/part"),
            &out,
            ExportTarget::Web,
            &engine,
            true,
        )
        .unwrap();
        eprintln!("built {}", built.folder.display());
        assert!(built.folder.join(ENGINE_PATH).is_file());
    }

    #[test]
    fn a_web_page_has_no_dedicated_server() {
        let source = super::super::player::program_source(
            super::super::Program::Server,
            ExportTarget::Web,
            Path::new("/editor/axcenity-editor"),
        );
        assert_eq!(
            source,
            super::super::player::PlayerSource::Unavailable(
                super::super::player::NO_WEB_SERVER.to_owned()
            )
        );
    }

    #[test]
    fn the_readme_says_how_to_serve_and_upload_it() {
        let text = readme("Hello Part", "Hello Part-web.zip");
        assert!(text.contains("python3 -m http.server"));
        assert!(text.contains("Hello Part-web.zip"));
        assert!(text.contains("WebGPU"));
        assert!(text.contains("?join=ws://"));
    }
}
