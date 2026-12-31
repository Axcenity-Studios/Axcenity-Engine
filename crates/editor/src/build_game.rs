//! Build Game: a project packed into `game.axgame` beside a copy of the
//! player for Windows, macOS or Linux (`docs/project/export.md`).
//!
//! File > Build Game calls [`build_game`] through `app/files/export.rs`;
//! `axcenity-editor --build-game <project> <folder> [--target os]` does the
//! same from a terminal, so a packaged editor can be checked on each OS
//! without opening a window (`scripts/check-packages.py`).
//!
//! A build follows a build profile (roadmap R13, `project::BuildProfile`):
//! Release unless another is picked (`--profile <name>`), runs Asset Check
//! first, and writes a build report beside the game
//! (`project::BuildReport`).

use axcenity_locale::{tr, tr_args};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use axcenity_core::World;
use axcenity_project as project;
use project::{BuildProfile, BuildReport};

mod icons;
pub mod job;
pub mod player;
pub mod server;
pub mod web;
pub mod web_server;

pub use player::Program;

/// The command-line flag that builds a game and exits.
pub const BUILD_FLAG: &str = "--build-game";

/// The system a built game runs on: an OS, or a web page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportTarget {
    Windows,
    MacOS,
    Linux,
    /// A folder of files a web server serves, played in a browser with
    /// WebGPU (`build_game/web.rs`, ADR-0068).
    Web,
}

impl ExportTarget {
    /// Every system a game is built for.
    pub const ALL: [ExportTarget; 4] = [Self::Windows, Self::MacOS, Self::Linux, Self::Web];

    /// The desktop systems: what `--target all` builds, and what a
    /// dedicated server is built for (a web page can't host a game).
    pub const DESKTOP: [ExportTarget; 3] = [Self::Windows, Self::MacOS, Self::Linux];

    /// The OS the editor runs on.
    pub fn current() -> ExportTarget {
        if cfg!(windows) {
            ExportTarget::Windows
        } else if cfg!(target_os = "macos") {
            ExportTarget::MacOS
        } else {
            ExportTarget::Linux
        }
    }

    /// `windows`, `macos`, `linux` or `web`: the folder under `players/`
    /// and the name `--target` takes.
    pub fn directory(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::MacOS => "macos",
            Self::Linux => "linux",
            Self::Web => "web",
        }
    }

    pub fn from_name(name: &str) -> Option<ExportTarget> {
        Self::ALL
            .into_iter()
            .find(|target| target.directory() == name)
    }

    /// `program`'s file name on this system.
    pub(crate) fn program_file(self, program: Program) -> &'static str {
        match (program, self) {
            (Program::Player, Self::Windows) => "axcenity-player.exe",
            // The web player is a folder of files; this is its engine.
            (Program::Player, Self::Web) => web::ENGINE_FILE,
            (Program::Player, _) => "axcenity-player",
            (Program::Server, Self::Windows) => "axcenity-server.exe",
            (Program::Server, _) => "axcenity-server",
        }
    }

    /// The folder beside the editor other systems' copies of `program`
    /// ship in: `players` or `servers`.
    fn shipped_folder(program: Program) -> &'static str {
        match program {
            Program::Player => "players",
            Program::Server => "servers",
        }
    }

    /// The system Valve's Steam library is copied for: none in a web page.
    fn steam_platform(self) -> Option<axcenity_steam::Platform> {
        match self {
            Self::Windows => Some(axcenity_steam::Platform::Windows),
            Self::MacOS => Some(axcenity_steam::Platform::MacOS),
            Self::Linux => Some(axcenity_steam::Platform::Linux),
            Self::Web => None,
        }
    }

    /// The OpenXR loader's file beside a player for this system, where
    /// headsets are played (`xr`'s `openxr/play.rs` looks for the same).
    fn openxr_loader(self) -> Option<&'static str> {
        match self {
            Self::Windows => Some("openxr_loader.dll"),
            Self::Linux => Some("libopenxr_loader.so.1"),
            Self::MacOS | Self::Web => None,
        }
    }

    /// The system's name for people, and its folder in a build.
    pub fn label(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::MacOS => "macOS",
            Self::Linux => "Linux",
            Self::Web => "Web",
        }
    }

    /// The player for this OS that ships with the editor at `editor`: the
    /// editor's own OS's beside it, the others in `players/<os>/`.
    #[cfg(test)]
    pub fn player_beside(self, editor: &Path) -> PathBuf {
        self.program_beside(Program::Player, editor)
    }

    /// [`player_beside`](Self::player_beside) for any program: the
    /// dedicated server ships beside the editor too, and other systems'
    /// in `servers/<os>/`.
    pub fn program_beside(self, program: Program, editor: &Path) -> PathBuf {
        let folder = editor.parent().unwrap_or_else(|| Path::new("."));
        if self == Self::Web {
            // `players/web/` holds the page, its scripts and `pkg/`.
            return folder
                .join(Self::shipped_folder(program))
                .join(self.directory())
                .join(web::ENGINE_PATH);
        }
        if self == Self::current() {
            folder.join(self.program_file(program))
        } else {
            folder
                .join(Self::shipped_folder(program))
                .join(self.directory())
                .join(self.program_file(program))
        }
    }

    /// Where [`player_beside`](Self::player_beside) looks, in words.
    fn player_place(self) -> String {
        self.program_place(Program::Player)
    }

    /// Where [`program_beside`](Self::program_beside) looks, in words.
    fn program_place(self, program: Program) -> String {
        if self == Self::current() {
            tr("beside the editor").to_owned()
        } else {
            format!(
                "in `{}/{}` beside the editor",
                Self::shipped_folder(program),
                self.directory()
            )
        }
    }
}

/// What [`build_game`] made.
#[derive(Debug)]
pub struct BuiltGame {
    /// The file to run (for macOS, the `.app` folder).
    pub run: PathBuf,
    /// The folder with everything players of that system get.
    pub folder: PathBuf,
    /// Textures cooked for this build.
    pub cooked: usize,
    /// Textures that ship as they are, and why they couldn't be cooked.
    pub uncooked: Vec<(String, String)>,
    /// The game as a zip that keeps the player's executable mark, when one
    /// was written (see [`needs_archive`]).
    pub archive: Option<PathBuf>,
    /// Why the macOS app bundle couldn't be signed, when signing was tried
    /// and failed (see [`sign_app`]). The game still runs on this Mac.
    pub unsigned: Option<String>,
    /// What's wrong with the project's branding: the build uses Axcenity's
    /// pictures in its place.
    pub notes: Vec<String>,
    /// A game on Steam whose Steam library couldn't be copied: why, and
    /// what to do (SH5).
    pub steam_note: Option<String>,
    /// A game played in a VR headset (the project's VR setting, VR8):
    /// what this system's build needs to find one, when it isn't all in
    /// the build.
    pub vr_note: Option<String>,
    /// What was built and how (R13), also written beside the game.
    pub report: BuildReport,
    /// Where the text report was written.
    pub report_path: PathBuf,
}

/// The build profile a build uses (R13), by name and as its settings, and
/// the world to run Asset Check on (the editor's; `None` reads the
/// project's from its files).
pub struct Profile<'a> {
    pub name: &'a str,
    pub settings: &'a BuildProfile,
    pub world: Option<&'a World>,
    /// The Steamworks SDK folder Valve's library is copied from, for a game
    /// on Steam (Settings > External tools; SH5). `None` looks in
    /// `AXCENITY_STEAM_SDK`. Never a project's: each developer has their
    /// own SDK.
    pub steam_sdk: Option<&'a Path>,
}

/// The file a development build starts outside Steam with.
pub const STEAM_APP_ID_FILE: &str = "steam_appid.txt";

/// Asset Check's problems that a build reports (R13): missing files, bad
/// references, broken dependencies, files that won't import and paths in
/// the wrong letter case (which Linux players miss), leaving
/// out unused or duplicate files and what the project ignores. One line
/// each.
pub fn asset_problems(folder: &Path, world: Option<&World>) -> Vec<String> {
    let loaded;
    let world = match world {
        Some(world) => world,
        None => match project::load(folder) {
            Ok(project) => {
                loaded = project.world;
                &loaded
            }
            Err(err) => return vec![format!("the project didn't load to be checked: {err}")],
        },
    };
    let ignored = project::read_ignored(folder);
    project::check_assets(folder, world)
        .findings
        .into_iter()
        .filter(|finding| {
            matches!(
                finding.kind,
                project::FindingKind::MissingFile
                    | project::FindingKind::InvalidReference
                    | project::FindingKind::BrokenDependency
                    | project::FindingKind::ImportFailure
                    | project::FindingKind::WrongCase
            ) && !ignored.contains(&finding.ignore_key())
        })
        .map(|finding| format!("{}: {}", finding.owner, finding.message))
        .collect()
}

/// Built on Windows for macOS or Linux, the copied player can't be marked
/// executable (Windows doesn't keep that mark), so the game wouldn't start
/// once copied over. A zip records the mark, and unzipping restores it.
/// A web build is always zipped too: itch.io takes the game as a zip.
pub fn needs_archive(target: ExportTarget) -> bool {
    target == ExportTarget::Web || (cfg!(windows) && target != ExportTarget::Windows)
}

/// The macOS app's `Info.plist`, naming the game `name` and its program
/// `program`, with `Resources/game.icns` as its icon when `icon`.
fn mac_info_plist(name: &str, program: &str, icon: bool) -> String {
    let icon = if icon {
        "  <key>CFBundleIconFile</key><string>game</string>\n"
    } else {
        ""
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
  <key>CFBundleDevelopmentRegion</key><string>en</string>\n\
  <key>CFBundleExecutable</key><string>{}</string>\n\
{icon}\
  <key>CFBundleIdentifier</key><string>com.axcenity.player</string>\n\
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>\n\
  <key>CFBundleName</key><string>{}</string>\n\
  <key>CFBundlePackageType</key><string>APPL</string>\n\
  <key>CFBundleShortVersionString</key><string>1.0</string>\n\
  <key>CFBundleVersion</key><string>1</string>\n\
  <key>LSMinimumSystemVersion</key><string>11.0</string>\n\
  <key>NSHighResolutionCapable</key><true/>\n\
</dict>\n\
</plist>\n",
        icons::xml_text(program),
        icons::xml_text(name)
    )
}

/// The Linux launcher for the program `program` (a [`file_name_for`]
/// name). A desktop entry runs from the user's home folder, so `Exec` finds
/// the player through `%k`, this file's own path. Desktop entries quote
/// only with double quotes, the file format doubles each backslash, and a
/// `%` is written `%%`: the command is `exec "$(dirname "$0")/<program>"`.
fn linux_desktop_entry(name: &str, program: &str) -> String {
    format!(
        "[Desktop Entry]\n\
Type=Application\n\
Name={}\n\
Exec=sh -c \"exec \\\\\"\\\\$(dirname \\\\\"\\\\$0\\\\\")/{}\\\\\"\" %k\n\
Terminal=false\n\
Categories=Game;\n",
        icons::desktop_text(name),
        program.replace('%', "%%")
    )
}

/// A game's `LICENSES.txt`. Its program is Axcenity's player, so it carries
/// the player's license (Apache-2.0 asks for a copy with every copy of the
/// program), Axcenity's NOTICE and the licenses of the Rust libraries built
/// into it (`THIRD_PARTY_LICENSES.txt`, made by cargo-about;
/// `docs/project/licensing.md`).
fn game_licenses() -> String {
    const SEPARATOR: &str =
        "\n\n================================================================================\n\n";
    [
        "This game's program is the player from Axcenity Engine, licensed under \
         the Apache License 2.0 below. Axcenity's notices and the licenses of \
         the open-source libraries built into the player follow it. The game's \
         own content belongs to its creators.",
        include_str!("../../../LICENSE"),
        include_str!("../../../NOTICE"),
        include_str!("../../../THIRD_PARTY_LICENSES.txt"),
    ]
    .join(SEPARATOR)
}

/// `CREDITS.txt` for the Toolbox assets still in the project at `folder`,
/// from its `.axcenity/asset-sources.json`; `None` when it has none.
fn asset_credits(folder: &Path) -> Result<Option<String>, String> {
    use axcenity_toolbox::provenance::{self, Snapshot};
    let mut snapshot = Snapshot::read(folder)
        .map_err(|err| format!("could not read the project's asset sources: {err}"))?;
    // A file deleted since its install needs no credit.
    snapshot
        .files
        .retain(|file| folder.join(&file.path).exists());
    let name = project::project_name(folder).unwrap_or_else(|| {
        folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Game".to_owned())
    });
    Ok(provenance::credits(&name, &snapshot.records()))
}

/// Builds the game in the project at `folder` for `target` into
/// `<destination>/<Game>/<OS>/` (see [`Layout`]), with the player at
/// `player`: cooks textures that aren't yet, packs `game.axgame` and copies
/// the player as the game's program, with the game, `LICENSES.txt` (and
/// `CREDITS.txt` when Depot assets need crediting) in its `data` folder
/// (inside `<Game>.app` for macOS, in `Contents/Resources`). With
/// `archive`, also zips that folder as `<Game>-<os>.zip` beside it.
#[cfg(test)]
pub fn build_game(
    folder: &Path,
    destination: &Path,
    target: ExportTarget,
    player: &Path,
    archive: bool,
) -> Result<BuiltGame, String> {
    let release = BuildProfile::default();
    let profile = Profile {
        name: project::RELEASE_PROFILE,
        settings: &release,
        world: None,
        steam_sdk: None,
    };
    build_game_with(folder, destination, target, player, archive, &profile)
}

/// [`build_game`] with a build profile (R13): its packing options, Asset
/// Check first (stopping on problems if the profile says so), and a report
/// written beside the game.
#[cfg(test)]
pub fn build_game_with(
    folder: &Path,
    destination: &Path,
    target: ExportTarget,
    player: &Path,
    archive: bool,
    profile: &Profile,
) -> Result<BuiltGame, String> {
    build_game_reporting(
        folder,
        destination,
        target,
        player,
        archive,
        profile,
        &AtomicBool::new(false),
        &mut |_| {},
    )
}

/// How far a build of one game has got, for a progress bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    /// What it's doing, in words.
    pub text: String,
    /// How far along, 0 to 1.
    pub fraction: f32,
}

impl Progress {
    fn new(text: impl Into<String>, fraction: f32) -> Progress {
        Progress {
            text: text.into(),
            fraction,
        }
    }
}

/// [`build_game_with`], telling `progress` what it's doing as it goes, and
/// stopping between steps (and between textures being cooked) once `stop`
/// is set.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn build_game_reporting(
    folder: &Path,
    destination: &Path,
    target: ExportTarget,
    player: &Path,
    archive: bool,
    profile: &Profile,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(Progress),
) -> Result<BuiltGame, String> {
    check_player(player, target)?;
    let prepared = prepare_game(folder, profile, stop, &mut |step| {
        progress(Progress::new(step.text, 0.85 * step.fraction))
    })?;
    write_game(
        folder,
        destination,
        target,
        player,
        archive,
        profile,
        &prepared,
        &mut |step| progress(Progress::new(step.text, 0.85 + 0.15 * step.fraction)),
    )
}

/// An error when the player at `player` isn't there.
fn check_player(player: &Path, target: ExportTarget) -> Result<(), String> {
    if player.is_file() {
        Ok(())
    } else {
        Err(format!(
            "the player binary `{}` is missing. Build `axcenity-player` for {} and put it {}.",
            player.display(),
            target.directory(),
            target.player_place()
        ))
    }
}

/// The game, packed once for every system a build makes.
pub struct Prepared {
    /// Asset Check's problems (R13).
    problems: Vec<String>,
    /// What cooking the textures did.
    cooked: axcenity_cook::Report,
    /// `game.axgame`'s bytes, and what went in.
    game: Vec<u8>,
    packed: project::PackReport,
    started: std::time::Instant,
}

/// The part of a build every system shares: Asset Check (stopping on
/// problems if the profile says so), cooking textures, and packing
/// `game.axgame`. Stops between steps (and between textures being cooked)
/// once `stop` is set.
pub fn prepare_game(
    folder: &Path,
    profile: &Profile,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(Progress),
) -> Result<Prepared, String> {
    use std::sync::atomic::Ordering;
    let stopped = || {
        if stop.load(Ordering::Relaxed) {
            Err("stopped".to_owned())
        } else {
            Ok(())
        }
    };
    let started = std::time::Instant::now();
    // Missing dependencies are said before packing (R13).
    progress(Progress::new("Checking the project's assets", 0.0));
    let problems = asset_problems(folder, profile.world);
    if profile.settings.stop_on_problems && !problems.is_empty() {
        const LISTED: usize = 5;
        let mut listed = problems[..problems.len().min(LISTED)].join("; ");
        if problems.len() > LISTED {
            listed.push_str(&format!("; and {} more", problems.len() - LISTED));
        }
        return Err(format!(
            "Asset Check found {} problem{} and the {} profile stops on them: {listed}",
            problems.len(),
            if problems.len() == 1 { "" } else { "s" },
            profile.name,
        ));
    }
    // Textures the background cooking hasn't reached yet are cooked now,
    // so the game ships every texture ready for the GPU.
    stopped()?;
    progress(Progress::new("Cooking textures", 0.05));
    let mut count = 0usize;
    let cooked = axcenity_cook::cook_project(folder, stop, |path, _| {
        count += 1;
        let name = path.rsplit('/').next().unwrap_or(path);
        // Cooking's total isn't known ahead: the bar creeps toward the
        // packing step.
        let fraction = 0.05 + 0.3 * (1.0 - 1.0 / (1.0 + count as f32 / 20.0));
        progress(Progress::new(
            tr_args(
                "Cooking textures ({count} so far): {name}",
                &[("count", &count), ("name", &name)],
            ),
            fraction,
        ));
    });
    stopped()?;
    // Texture sources with a cooked copy are left out (G12) unless the
    // profile keeps them: the game uses the copies, which is about half
    // the size of shipping both.
    progress(Progress::new("Packing the game", 0.35));
    let (game, packed) = project::pack_game_with_progress(
        folder,
        profile.settings.pack_options(),
        &mut |done, total| {
            // Every 16th file: a big project has thousands.
            if done % 16 == 0 {
                progress(Progress::new(
                    tr_args(
                        "Packing the game: {done} of {total} files",
                        &[("done", &done), ("total", &total)],
                    ),
                    0.35 + 0.65 * done as f32 / total.max(1) as f32,
                ));
            }
        },
    )
    .map_err(|err| format!("could not pack the project: {err}"))?;
    stopped()?;
    let mut game = game;
    if profile.settings.sign {
        progress(Progress::new("Signing the game", 0.99));
        sign_game(folder, &mut game)?;
    }
    Ok(Prepared {
        problems,
        cooked,
        game,
        packed,
        started,
    })
}

/// Signs the packed `game` made from `folder` with this computer's
/// developer key (Axcenity Shield Phase 7), made the first time.
fn sign_game(folder: &Path, game: &mut Vec<u8>) -> Result<(), String> {
    let keys = axcenity_save::saves_folder()
        .ok_or("there's no folder to keep a developer key in, so the game can't be signed")?;
    let key = axcenity_net::DeveloperKey::load_or_create(&keys)
        .map_err(|err| format!("could not read or make the developer key: {err}"))?;
    let content = project::content_hash(folder)
        .map_err(|err| format!("could not hash the game to sign it: {err}"))?;
    project::add_to_game(game, axcenity_net::SIGNATURE_FILE, &key.sign(&content))
        .map_err(|err| format!("could not add the signature: {err}"))?;
    log::info!(
        "signed the game with developer key {} (axcenity-server --require-signed-by {})",
        key.fingerprint(),
        key.public()
    );
    Ok(())
}

/// Writes the [`prepare_game`]d game for `target` into
/// `<destination>/<Game>/<OS>/` with the player at `player` (see
/// [`build_game`]).
#[allow(clippy::too_many_arguments)]
pub fn write_game(
    folder: &Path,
    destination: &Path,
    target: ExportTarget,
    player: &Path,
    archive: bool,
    profile: &Profile,
    prepared: &Prepared,
    progress: &mut dyn FnMut(Progress),
) -> Result<BuiltGame, String> {
    check_player(player, target)?;
    if target == ExportTarget::Web {
        return web::write_game(
            folder,
            destination,
            player,
            archive,
            profile,
            prepared,
            progress,
        );
    }
    progress(Progress::new("Writing the game's files", 0.0));
    let (game, report, started) = (&prepared.game, &prepared.cooked, prepared.started);
    let mut build_report = BuildReport::new(
        folder,
        profile.name,
        profile.settings,
        target.directory(),
        game,
        &prepared.packed,
    );
    // The game's name and icon (CW8.2); a bad icon is said and left out, so
    // the build uses Axcenity's.
    let manifest = project::read_manifest(folder);
    let steam = manifest
        .as_ref()
        .and_then(|manifest| manifest.steam.clone());
    let vr = manifest
        .as_ref()
        .map_or(project::VrSupport::Off, |manifest| manifest.vr);
    let name = manifest
        .as_ref()
        .map(|manifest| manifest.name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Axcenity Player".to_owned());
    let branding = manifest
        .map(|manifest| manifest.branding)
        .unwrap_or_default();
    let mut notes = project::branding::check(folder, &branding);
    let icon = project::branding::usable_icon(folder, &branding).and_then(|path| {
        let read = fs::read(&path)
            .map_err(|err| format!("the icon can't be read: {err}"))
            .and_then(|bytes| icons::GameIcon::read(&bytes));
        read.map_err(|why| notes.push(why)).ok()
    });

    // One tidy folder per game and system: `<destination>/<Game>/<OS>/`
    // holds the program named after the game and a `data` folder (on a
    // Mac, the app); reports go beside it, not in what players get.
    let layout = Layout::new(destination, &name, target);
    layout.clear_previous()?;
    let program = layout.program_name.clone();
    let app = layout.folder.join(format!("{program}.app"));
    // In the macOS app, only the player goes in `Contents/MacOS`: codesign
    // treats every file there as code to sign ("code object is not signed
    // at all, in subcomponent game.axgame"), so the game and the notices
    // go in `Contents/Resources`.
    let (bundle, data) = match target {
        ExportTarget::MacOS => (app.join("Contents/MacOS"), app.join("Contents/Resources")),
        _ => (layout.folder.clone(), layout.folder.join(DATA_FOLDER)),
    };
    // Every file written, relative to the system's folder, and whether it
    // runs.
    let base = layout.folder.clone();
    let mut written: Vec<(PathBuf, bool)> = Vec::new();
    let mut write = |path: PathBuf, contents: Contents, runs: bool| -> Result<(), String> {
        let failed = |err: io::Error| format!("could not write `{}`: {err}", path.display());
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(failed)?;
        }
        match contents {
            Contents::Copy(from) => fs::copy(from, &path).map(|_| ()),
            Contents::Bytes(bytes) => fs::write(&path, bytes),
        }
        .map_err(failed)?;
        if runs {
            mark_executable(&path).map_err(failed)?;
        }
        let relative = path.strip_prefix(&base).unwrap_or(&path).to_owned();
        written.push((relative, runs));
        Ok(())
    };

    let run_file = match target {
        ExportTarget::Windows => bundle.join(format!("{program}.exe")),
        _ => bundle.join(&program),
    };
    // The Windows program gets the game's icon in its resources, so
    // Explorer, shortcuts and the taskbar show it; Axcenity's is kept when
    // that can't be done (said in the notes).
    let windows_program = match (&icon, target) {
        (Some(icon), ExportTarget::Windows) => match icons::with_exe_icon(player, &icon.ico()) {
            Ok(bytes) => Some(bytes),
            Err(why) => {
                notes.push(format!(
                    "The game's icon couldn't be put on {program}.exe: {why}."
                ));
                None
            }
        },
        _ => None,
    };
    match &windows_program {
        Some(bytes) => write(run_file.clone(), Contents::Bytes(bytes), false)?,
        None => write(
            run_file.clone(),
            Contents::Copy(player),
            target != ExportTarget::Windows,
        )?,
    }
    drop(windows_program);
    write(data.join("game.axgame"), Contents::Bytes(game), false)?;
    // A game on Steam (SH5): Valve's library beside the player, from the
    // developer's own SDK; and for a development build, the App ID file
    // that lets it start outside Steam, beside the program where Steam
    // looks for it (in Resources on a Mac, where codesign takes every file
    // beside the player for code).
    let app_id_folder = match target {
        ExportTarget::MacOS => data.clone(),
        _ => layout.folder.clone(),
    };
    let mut steam_note = None;
    if let Some(steam) = &steam
        && let Some(platform) = target.steam_platform()
    {
        let places: Vec<PathBuf> = match profile.steam_sdk {
            Some(sdk) => vec![sdk.to_path_buf()],
            None => std::env::var_os("AXCENITY_STEAM_SDK")
                .map(PathBuf::from)
                .into_iter()
                .collect(),
        };
        match axcenity_steam::find_library_for(&places, platform) {
            Some(library) => write(
                bundle.join(platform.library_file_name()),
                Contents::Copy(&library),
                false,
            )?,
            None => {
                steam_note = Some(format!(
                    "The game is on Steam (App ID {}), but {} wasn't found{}: set your Steamworks \
                 SDK folder in Settings > External tools, or copy it from the SDK's \
                 redistributable_bin beside the game. Without it the game plays without Steam.",
                    steam.app_id,
                    platform.library_file_name(),
                    match places.first() {
                        Some(place) => format!(" in {}", place.display()),
                        None => String::new(),
                    }
                ))
            }
        }
        if profile.settings.steam_app_id_file {
            write(
                app_id_folder.join(STEAM_APP_ID_FILE),
                Contents::Bytes(steam.app_id.to_string().as_bytes()),
                false,
            )?;
        }
    }
    // A game played in a VR headset (VR8): the OpenXR loader that finds
    // the headset's runtime goes beside the player when the editor has
    // one for that system beside its own player. Windows has no loader of
    // its own; Linux has the system's, which is tried first.
    let mut vr_note = None;
    if vr != project::VrSupport::Off {
        let without = match vr {
            project::VrSupport::Required => "waits for a headset it can't find",
            _ => "plays on a monitor",
        };
        match target.openxr_loader() {
            None => {
                vr_note = Some(format!(
                    "The game's VR Headset setting is {}, but headsets are played on Windows \
                     and Linux: the {} build plays on a monitor.",
                    vr.label(),
                    target.label()
                ));
            }
            Some(loader) => {
                let beside = player.parent().map(|folder| folder.join(loader));
                match beside.filter(|file| file.is_file()) {
                    Some(file) => write(bundle.join(loader), Contents::Copy(&file), false)?,
                    None if target == ExportTarget::Windows => {
                        vr_note = Some(format!(
                            "The game's VR Headset setting is {}, but {loader} wasn't found {}. \
                             Windows has no OpenXR loader of its own: copy it beside the game's \
                             program (it is in the Khronos OpenXR SDK's Windows release, under \
                             Apache-2.0). Without it the game {without}.",
                            vr.label(),
                            target.player_place()
                        ));
                    }
                    None => {
                        vr_note = Some(format!(
                            "The game's VR Headset setting is {}. On Linux it finds the headset \
                             through the system's OpenXR loader ({loader}: `openxr-libs` on \
                             Fedora, `libopenxr-loader1` on Debian and Ubuntu), which a VR \
                             runtime's packages usually bring. Without it the game {without}.",
                            vr.label()
                        ));
                    }
                }
            }
        }
    }
    match target {
        ExportTarget::MacOS => {
            if let Some(icon) = &icon {
                write(data.join("game.icns"), Contents::Bytes(&icon.icns()), false)?;
            }
            write(
                app.join("Contents/Info.plist"),
                Contents::Bytes(mac_info_plist(&name, &program, icon.is_some()).as_bytes()),
                false,
            )?
        }
        // Some file managers launch only desktop entries marked executable.
        ExportTarget::Linux => {
            if let Some(icon) = &icon {
                write(
                    data.join("icon.png"),
                    Contents::Bytes(&icon.linux_png()),
                    false,
                )?;
            }
            write(
                layout.folder.join(format!("{program}.desktop")),
                Contents::Bytes(linux_desktop_entry(&name, &program).as_bytes()),
                true,
            )?
        }
        // The .ico is there for shortcuts and installers too.
        ExportTarget::Windows => {
            if let Some(icon) = &icon {
                write(data.join("game.ico"), Contents::Bytes(&icon.ico()), false)?;
            }
        }
        // Written by `web::write_game`, which returned above.
        ExportTarget::Web => {}
    }
    write(
        data.join("LICENSES.txt"),
        Contents::Bytes(game_licenses().as_bytes()),
        false,
    )?;
    if let Some(text) = asset_credits(folder)? {
        write(
            data.join("CREDITS.txt"),
            Contents::Bytes(text.as_bytes()),
            false,
        )?;
    }

    // The copied player keeps only the linker's signature, which seals no
    // bundle: `codesign --verify --deep --strict` rejects the app ("code
    // has no resources but signature indicates they must be present").
    // Signing the whole bundle seals Info.plist and the game with it.
    let unsigned = if cfg!(target_os = "macos") && target == ExportTarget::MacOS {
        progress(Progress::new("Signing the app", 0.6));
        sign_app(&app).err()
    } else {
        None
    };

    let archive = if archive {
        progress(Progress::new("Zipping the game", 0.7));
        let path = layout
            .game
            .join(format!("{program}-{}.zip", target.directory()));
        write_archive(&layout.folder, &written, &program, &path)
            .map_err(|err| format!("could not write `{}`: {err}", path.display()))?;
        Some(path)
    } else {
        None
    };
    build_report.engine_version = env!("CARGO_PKG_VERSION").to_owned();
    build_report.problems = prepared.problems.clone();
    build_report.uncooked = report
        .failed
        .iter()
        .map(|(path, reason)| format!("{path}: {reason}"))
        .collect();
    build_report.notes = notes.clone();
    build_report.notes.extend(steam_note.clone());
    build_report.notes.extend(vr_note.clone());
    if let Some(reason) = &unsigned {
        build_report
            .notes
            .push(format!("The app isn't signed (codesign: {reason})."));
    }
    build_report.seconds = started.elapsed().as_secs_f64();
    fs::create_dir_all(&layout.reports)
        .and_then(|()| build_report.write(&layout.reports))
        .map_err(|err| format!("could not write the build report: {err}"))?;
    Ok(BuiltGame {
        run: if target == ExportTarget::MacOS {
            app
        } else {
            run_file
        },
        folder: layout.folder.clone(),
        cooked: report.cooked,
        uncooked: report.failed.clone(),
        archive,
        unsigned,
        notes,
        steam_note,
        vr_note,
        report: build_report,
        report_path: layout.reports.join(project::BUILD_REPORT_TEXT_FILE),
    })
}

/// The folder beside a Windows or Linux game's program that holds the game
/// and its notices; the player looks there first.
pub const DATA_FOLDER: &str = "data";
/// The folder beside the systems' folders that holds the build reports.
pub const REPORTS_FOLDER: &str = "Build reports";
/// The folder beside the systems' folders that holds the dedicated
/// servers, one folder per system.
pub const SERVER_FOLDER: &str = "Server";

/// Where one system's build of a game goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// `<destination>/<Game>`: every system's build of this game.
    pub game: PathBuf,
    /// `<game>/<OS>`: what players of that system get.
    pub folder: PathBuf,
    /// `<game>/Build reports/<OS>`.
    pub reports: PathBuf,
    /// The game's name as a file name: the program, launcher and app.
    pub program_name: String,
}

impl Layout {
    pub fn new(destination: &Path, name: &str, target: ExportTarget) -> Layout {
        let program_name = file_name_for(name);
        let game = destination.join(&program_name);
        Layout {
            folder: game.join(target.label()),
            reports: game.join(REPORTS_FOLDER).join(target.label()),
            game,
            program_name,
        }
    }

    /// Where the dedicated server for `target` goes:
    /// `<destination>/<Game>/Server/<OS>`, its report in
    /// `<Game>/Build reports/<OS> server`.
    pub fn server(destination: &Path, name: &str, target: ExportTarget) -> Layout {
        let program_name = file_name_for(name);
        let game = destination.join(&program_name);
        Layout {
            folder: game.join(SERVER_FOLDER).join(target.label()),
            reports: game
                .join(REPORTS_FOLDER)
                .join(format!("{} server", target.label())),
            game,
            program_name,
        }
    }

    /// Empties an earlier build of this system, so files it had and this
    /// one doesn't don't linger. A folder at that place with anything else
    /// in it is never touched: the build stops and says so.
    fn clear_previous(&self) -> Result<(), String> {
        let Ok(mut entries) = fs::read_dir(&self.folder) else {
            return Ok(());
        };
        if entries.next().is_none() {
            return Ok(());
        }
        let program = &self.program_name;
        let earlier = self.folder.join(DATA_FOLDER).join("game.axgame").is_file()
            || self
                .folder
                .join(server::GAME_FOLDER)
                .join("game.axgame")
                .is_file()
            || fs::read_dir(&self.folder).is_ok_and(|entries| {
                entries.flatten().any(|entry| {
                    entry
                        .path()
                        .join("Contents/Resources/game.axgame")
                        .is_file()
                })
            })
            || web::is_earlier_build(&self.folder);
        if !earlier {
            return Err(format!(
                "`{}` already has files that aren't an earlier build of {program}: choose \
                 another folder, or move them.",
                self.folder.display()
            ));
        }
        fs::remove_dir_all(&self.folder).map_err(|err| {
            format!(
                "could not replace the earlier build in `{}` (is the game still running?): {err}",
                self.folder.display()
            )
        })
    }
}

/// `name` as a file and folder name on every system: without the
/// characters Windows refuses or a shell would read (`<>:"/\|?*`, `$`,
/// backquotes, control characters) and the dots and spaces Windows drops
/// at the end; "Game" when nothing is left.
pub fn file_name_for(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| !c.is_control() && !"<>:\"/\\|?*$`".contains(*c))
        .collect();
    let trimmed = kept.trim().trim_end_matches(['.', ' ']).trim();
    // Windows keeps a few names for devices.
    let reserved = ["CON", "PRN", "AUX", "NUL"]
        .iter()
        .any(|word| trimmed.eq_ignore_ascii_case(word));
    if trimmed.is_empty() || reserved {
        "Game".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Signs the built macOS app ad hoc (`codesign --sign -`), as
/// `packaging/macos/build-dmg.sh` does for the editor. Only on a Mac:
/// elsewhere there's no `codesign`.
fn sign_app(app: &Path) -> Result<(), String> {
    let output = std::process::Command::new("codesign")
        .args(["--force", "--sign", "-"])
        .arg(app)
        .output()
        .map_err(|err| format!("could not run codesign: {err}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

enum Contents<'a> {
    Copy(&'a Path),
    Bytes(&'a [u8]),
}

#[cfg(unix)]
fn mark_executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn mark_executable(_: &Path) -> io::Result<()> {
    Ok(())
}

/// Zips `files` (relative to `root`) into the folder `folder` in the zip
/// (at its top when `folder` is empty), marking the ones that run as
/// executable for macOS and Linux.
fn write_archive(
    root: &Path,
    files: &[(PathBuf, bool)],
    folder: &str,
    path: &Path,
) -> io::Result<()> {
    use zip::write::SimpleFileOptions;
    let zip_error = |err: zip::result::ZipError| io::Error::other(err.to_string());
    let mut writer = zip::ZipWriter::new(fs::File::create(path)?);
    for (relative, runs) in files {
        let source = root.join(relative);
        let size = fs::metadata(&source)?.len();
        let options = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(if *runs { 0o755 } else { 0o644 })
            .large_file(size >= u64::from(u32::MAX));
        // Zip paths always use `/`.
        let name = (!folder.is_empty())
            .then(|| folder.into())
            .into_iter()
            .chain(
                relative
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy()),
            )
            .collect::<Vec<_>>()
            .join("/");
        writer.start_file(name, options).map_err(zip_error)?;
        io::copy(&mut fs::File::open(&source)?, &mut writer)?;
    }
    writer.finish().map_err(zip_error)?;
    Ok(())
}

/// `axcenity-editor --build-game <project> <folder> [--target os[,os...]|all]
/// [--server os[,os...]|all] [--profile name]`, with the arguments after the
/// flag. Prints what it did; returns whether every system built. The
/// profile's target is used unless `--target` names some; `--server` also
/// builds the game's dedicated server for those systems (P2.1).
pub fn build_from_command_line(mut args: impl Iterator<Item = OsString>) -> bool {
    let usage = format!(
        "usage: axcenity-editor {BUILD_FLAG} <project folder> <output folder> \
         [--target windows|macos|linux|web[,...]|all] [--server windows|macos|linux[,...]|all] \
         [--profile <name>]"
    );
    let (Some(folder), Some(destination)) = (args.next(), args.next()) else {
        eprintln!("{usage}");
        return false;
    };
    let (mut targets, mut profile_name) = (Vec::new(), project::RELEASE_PROFILE.to_owned());
    let mut servers = Vec::new();
    while let Some(flag) = args.next() {
        let Some(value) = args.next() else {
            eprintln!("{usage}");
            return false;
        };
        let value = value.to_string_lossy().into_owned();
        match flag.to_str() {
            Some("--target") => match parse_targets(&value) {
                Some(named) => targets = named,
                None => {
                    eprintln!("unknown target {value}\n{usage}");
                    return false;
                }
            },
            Some("--server") => match parse_targets(&value) {
                Some(named) if named.contains(&ExportTarget::Web) => {
                    eprintln!("{}", player::NO_WEB_SERVER);
                    return false;
                }
                Some(named) => servers = named,
                None => {
                    eprintln!("unknown server system {value}\n{usage}");
                    return false;
                }
            },
            Some("--profile") => profile_name = value,
            _ => {
                eprintln!("{usage}");
                return false;
            }
        }
    }
    let folder_path = PathBuf::from(&folder);
    let settings = match project::BuildProfiles::read(&folder_path) {
        Ok(profiles) => match profiles.get(&profile_name) {
            Some(settings) => settings,
            None => {
                eprintln!(
                    "there's no build profile called {profile_name} (there are: {})",
                    profiles.names().join(", ")
                );
                return false;
            }
        },
        Err(err) => {
            eprintln!("could not read {}: {err}", project::BUILD_PROFILES_FILE);
            return false;
        }
    };
    if targets.is_empty() {
        targets.push(
            settings
                .target
                .as_deref()
                .and_then(ExportTarget::from_name)
                .unwrap_or_else(ExportTarget::current),
        );
    }
    let editor = match std::env::current_exe() {
        Ok(editor) => editor,
        Err(err) => {
            eprintln!("could not locate the editor program: {err}");
            return false;
        }
    };
    let request = job::Request {
        folder: PathBuf::from(folder),
        destination: PathBuf::from(destination),
        targets,
        servers,
        profile_name: profile_name.clone(),
        settings,
        world: None,
        steam_sdk: None,
        editor,
        zip: false,
    };
    // The steps on stderr, one line each, as they change: a step's text up
    // to its first colon, after the system's name when it starts with one.
    let mut said = String::new();
    let finished = job::run(request, &AtomicBool::new(false), &mut |progress| {
        let text = &progress.text;
        let skip = ExportTarget::ALL
            .iter()
            .any(|target| text.starts_with(target.label()));
        let mut parts = text.splitn(3, ':');
        let step = if skip {
            let system = parts.next().unwrap_or_default();
            format!("{system}:{}", parts.next().unwrap_or_default())
        } else {
            parts.next().unwrap_or_default().to_owned()
        };
        if step != said {
            eprintln!("{step}…");
            said = step;
        }
    });
    let mut all_built = true;
    let mut first = true;
    for outcome in finished.outcomes {
        let target = outcome.target;
        if let Some(note) = &outcome.player_note {
            println!("{note}");
        }
        match outcome.result {
            Ok(built) => {
                if first {
                    for problem in &built.report.problems {
                        println!("Asset Check: {problem}");
                    }
                    if built.cooked > 0 {
                        println!("cooked {} textures", built.cooked);
                    }
                    for (path, reason) in &built.uncooked {
                        println!("ships as it is (couldn't be cooked: {reason}): {path}");
                    }
                    first = false;
                }
                match outcome.program {
                    Program::Player => println!(
                        "built the game for {} at {}",
                        target.directory(),
                        built.run.display()
                    ),
                    Program::Server => println!(
                        "built the dedicated server for {} at {}",
                        target.directory(),
                        built.run.display()
                    ),
                }
                if let Some(archive) = &built.archive {
                    println!("zipped, executable mark kept, at {}", archive.display());
                }
                if outcome.program == Program::Server {
                    for note in &built.notes {
                        println!("{note}");
                    }
                }
                if let Some(reason) = &built.unsigned {
                    println!("the app isn't signed (codesign: {reason})");
                }
                if outcome.program == Program::Player {
                    for note in &built.notes {
                        println!("{note} The build uses Axcenity's in its place.");
                    }
                }
                if let Some(note) = &built.steam_note {
                    println!("{note}");
                }
                if let Some(note) = &built.vr_note {
                    println!("{note}");
                }
                println!(
                    "{} profile; report at {}",
                    profile_name,
                    built.report_path.display()
                );
            }
            Err(err) => {
                let what = match outcome.program {
                    Program::Player => "game",
                    Program::Server => "dedicated server",
                };
                eprintln!(
                    "could not build the {what} for {}: {err}",
                    target.directory()
                );
                all_built = false;
            }
        }
    }
    all_built
}

/// `--target`'s value: `all` (the desktop systems), or systems' names
/// separated by commas.
fn parse_targets(value: &str) -> Option<Vec<ExportTarget>> {
    if value == "all" {
        return Some(ExportTarget::DESKTOP.to_vec());
    }
    let mut targets = Vec::new();
    for name in value.split(',') {
        let target = ExportTarget::from_name(name.trim())?;
        if !targets.contains(&target) {
            targets.push(target);
        }
    }
    (!targets.is_empty()).then_some(targets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn example(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../samples/projects")
            .join(name)
    }

    /// A scratch folder with a copy of `part`'s project files (the
    /// build cooks into the project's `.axcenity`), a pretend player, and
    /// the folder to build into.
    struct Scratch {
        root: PathBuf,
    }

    impl Scratch {
        fn new(test: &str) -> Scratch {
            let root = std::env::temp_dir()
                .join(format!("axcenity-build-game-{test}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let project = root.join("project");
            fs::create_dir_all(&project).unwrap();
            for file in ["axcenity.json", "world.json"] {
                fs::copy(example("part").join(file), project.join(file)).unwrap();
            }
            fs::write(root.join("player"), b"pretend player").unwrap();
            Scratch { root }
        }

        fn build(&self, target: ExportTarget, archive: bool) -> BuiltGame {
            build_game(
                &self.root.join("project"),
                &self.root.join("out"),
                target,
                &self.root.join("player"),
                archive,
            )
            .unwrap()
        }

        /// `path` in the build for `target`: `out/Hello Part/<OS>/`.
        fn out(&self, target: ExportTarget, path: &str) -> PathBuf {
            self.root
                .join("out/Hello Part")
                .join(target.label())
                .join(path)
        }

        /// A build report for `target`.
        fn report(&self, target: ExportTarget, file: &str) -> PathBuf {
            self.root
                .join("out/Hello Part")
                .join(REPORTS_FOLDER)
                .join(target.label())
                .join(file)
        }
    }

    /// SH5: a game on Steam gets Valve's library for the system it's built
    /// for from the developer's SDK; a Development build also gets the App
    /// ID file that starts it outside Steam, a Release build never does;
    /// without the library the build says what to do.
    #[test]
    fn a_game_on_steam_ships_the_sdks_library_and_development_builds_its_app_id() {
        let scratch = Scratch::new("steam");
        let project = scratch.root.join("project");
        project::set_steam(
            &project,
            Some(&project::SteamApp {
                app_id: 480,
                also_direct: false,
            }),
        )
        .unwrap();
        let sdk = scratch.root.join("steamworks");
        for (folder, name) in [
            ("win64", "steam_api64.dll"),
            ("osx", "libsteam_api.dylib"),
            ("linux64", "libsteam_api.so"),
        ] {
            let bin = sdk.join("sdk/redistributable_bin").join(folder);
            fs::create_dir_all(&bin).unwrap();
            fs::write(bin.join(name), format!("Valve's {folder} library")).unwrap();
        }
        let (_, development) = project::built_in_profiles()
            .into_iter()
            .find(|(name, _)| *name == "Development")
            .unwrap();
        let release = project::BuildProfile::default();
        let build = |out: &str, target, name, settings, sdk: &Path| {
            let profile = Profile {
                name,
                settings,
                world: None,
                steam_sdk: Some(sdk),
            };
            build_game_with(
                &project,
                &scratch.root.join(out),
                target,
                &scratch.root.join("player"),
                false,
                &profile,
            )
            .unwrap()
        };
        let built = build(
            "dev-linux",
            ExportTarget::Linux,
            "Development",
            &development,
            &sdk,
        );
        assert_eq!(built.steam_note, None);
        let out = scratch.root.join("dev-linux/Hello Part/Linux");
        assert_eq!(
            fs::read_to_string(out.join("libsteam_api.so")).unwrap(),
            "Valve's linux64 library"
        );
        assert_eq!(
            fs::read_to_string(out.join(STEAM_APP_ID_FILE)).unwrap(),
            "480"
        );

        build(
            "release-windows",
            ExportTarget::Windows,
            "Release",
            &release,
            &sdk,
        );
        let out = scratch.root.join("release-windows/Hello Part/Windows");
        assert!(out.join("steam_api64.dll").is_file());
        assert!(!out.join(STEAM_APP_ID_FILE).exists());

        build(
            "dev-mac",
            ExportTarget::MacOS,
            "Development",
            &development,
            &sdk,
        );
        let app = scratch
            .root
            .join("dev-mac/Hello Part/macOS/Hello Part.app/Contents");
        assert!(app.join("MacOS/libsteam_api.dylib").is_file());
        assert!(app.join("Resources").join(STEAM_APP_ID_FILE).is_file());

        let empty = scratch.root.join("no-sdk");
        fs::create_dir_all(&empty).unwrap();
        let built = build(
            "no-sdk-out",
            ExportTarget::Linux,
            "Release",
            &release,
            &empty,
        );
        let note = built.steam_note.expect("a note saying what to do");
        assert!(note.contains("libsteam_api.so wasn't found"), "{note}");
        assert!(built.report.notes.contains(&note));
        assert!(
            !scratch
                .root
                .join("no-sdk-out/Hello Part/Linux/libsteam_api.so")
                .exists()
        );
    }

    /// VR8: a game whose VR Headset setting is on carries the setting to
    /// its player, ships the OpenXR loader the editor has beside its
    /// player for that system, and says what a system's build still needs.
    #[test]
    fn a_vr_game_carries_its_setting_and_the_openxr_loader_or_says_what_it_needs() {
        let scratch = Scratch::new("vr");
        let project = scratch.root.join("project");
        // The loaders the editor has beside its (pretend) player.
        fs::write(scratch.root.join("libopenxr_loader.so.1"), b"a loader").unwrap();

        // A game that says nothing of VR ships no loader and no note.
        let built = scratch.build(ExportTarget::Linux, false);
        assert_eq!(built.vr_note, None);
        assert!(
            !scratch
                .out(ExportTarget::Linux, "libopenxr_loader.so.1")
                .exists()
        );

        project::set_vr_support(&project, project::VrSupport::Optional).unwrap();
        let built = scratch.build(ExportTarget::Linux, false);
        assert_eq!(built.vr_note, None);
        assert_eq!(
            fs::read(scratch.out(ExportTarget::Linux, "libopenxr_loader.so.1")).unwrap(),
            b"a loader"
        );
        // The player reads the setting from the game's own manifest.
        let unpacked = scratch.root.join("unpacked");
        project::unpack_game(
            &fs::read(scratch.out(ExportTarget::Linux, "data/game.axgame")).unwrap(),
            &unpacked,
        )
        .unwrap();
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(unpacked.join("axcenity.json")).unwrap()).unwrap();
        assert_eq!(manifest["vr"], "optional");

        // Windows has no loader of its own: without one to ship, the
        // build says where to get it and what happens without.
        let built = scratch.build(ExportTarget::Windows, false);
        let note = built.vr_note.expect("a note saying what to do");
        assert!(note.contains("openxr_loader.dll wasn't found"), "{note}");
        assert!(note.contains("plays on a monitor"), "{note}");
        assert!(built.report.notes.contains(&note));
        fs::write(scratch.root.join("openxr_loader.dll"), b"a loader").unwrap();
        let built = scratch.build(ExportTarget::Windows, false);
        assert_eq!(built.vr_note, None);
        assert!(
            scratch
                .out(ExportTarget::Windows, "openxr_loader.dll")
                .is_file()
        );

        // Headsets aren't played on macOS: its build plays on a monitor.
        project::set_vr_support(&project, project::VrSupport::Required).unwrap();
        let built = scratch.build(ExportTarget::MacOS, false);
        let note = built.vr_note.expect("a note for the Mac's build");
        assert!(
            note.contains("the macOS build plays on a monitor"),
            "{note}"
        );

        // Linux without a loader to ship: the system's is named.
        fs::remove_file(scratch.root.join("libopenxr_loader.so.1")).unwrap();
        let built = scratch.build(ExportTarget::Linux, false);
        let note = built.vr_note.expect("a note naming the system's loader");
        assert!(note.contains("openxr-libs"), "{note}");
        assert!(note.contains("waits for a headset"), "{note}");
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    /// G12: a texture with a cooked copy ships empty and listed, and the
    /// game still draws it and reads its pixels from the copy.
    #[test]
    fn a_build_ships_cooked_textures_without_their_sources() {
        let scratch = Scratch::new("cooked-only");
        let project = scratch.root.join("project");
        let texture = "assets/textures/stone.png";
        fs::create_dir_all(project.join("assets/textures")).unwrap();
        let source = example("material-graph").join(texture);
        fs::copy(&source, project.join(texture)).unwrap();
        let built = scratch.build(ExportTarget::Linux, false);
        assert_eq!(built.cooked, 1);

        let game = fs::read(scratch.out(ExportTarget::Linux, "data/game.axgame")).unwrap();
        let unpacked = scratch.root.join("unpacked");
        project::unpack_game(&game, &unpacked).unwrap();
        assert_eq!(fs::metadata(unpacked.join(texture)).unwrap().len(), 0);
        let listed = fs::read_to_string(unpacked.join(axcenity_assets::COOKED_ONLY_FILE)).unwrap();
        assert_eq!(listed.trim(), texture);

        let assets = axcenity_assets::Assets::new(&unpacked);
        let image = assets.texture_pixels_blocking(texture).expect("loads");
        assert!(image.cooked().is_some(), "from the cooked copy");
        let original =
            axcenity_assets::decode_texture(&fs::read(&source).unwrap(), texture).unwrap();
        assert_eq!(
            (image.width, image.height),
            (original.width, original.height)
        );
        let mean = image
            .rgba()
            .iter()
            .zip(original.rgba())
            .map(|(a, b)| f64::from(a.abs_diff(*b)))
            .sum::<f64>()
            / original.rgba().len() as f64;
        assert!(mean < 3.0, "decoded pixels are close to the source: {mean}");
    }

    /// P2.3: a model's embedded images ship once, as their cooked copies:
    /// the game's `.glb` names them by hash, and it loads with them. Its
    /// cooked whole model, written when the editor loaded it, stays
    /// current for the smaller file.
    #[test]
    fn a_build_ships_a_models_embedded_images_only_as_cooked_copies() {
        let scratch = Scratch::new("model-images");
        let project = scratch.root.join("project");
        let model = "assets/models/Shoes01.glb";
        fs::create_dir_all(project.join("assets/models")).unwrap();
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/characters/human/wardrobe/shoes01/Shoes01.glb");
        fs::copy(&source, project.join(model)).unwrap();
        let load = |folder: &Path| {
            let assets = axcenity_assets::Assets::new(folder);
            let loaded = assets.model_blocking(model).expect("loads");
            let errors = assets.take_errors();
            assert!(errors.is_empty(), "{errors:?}");
            loaded
        };
        // As the editor does: a model is cooked once it's loaded, when its
        // images have been (by this first build).
        scratch.build(ExportTarget::Linux, false);
        let whole = load(&project);
        let cooked = axcenity_assets::cooked_models(&project, model);
        assert_eq!(cooked.len(), 1, "{cooked:?}");
        scratch.build(ExportTarget::Linux, false);

        let game = fs::read(scratch.out(ExportTarget::Linux, "data/game.axgame")).unwrap();
        let unpacked = scratch.root.join("unpacked");
        project::unpack_game(&game, &unpacked).unwrap();
        let shipped = fs::read(unpacked.join(model)).unwrap();
        let original = fs::read(&source).unwrap();
        assert!(
            shipped.len() + 300_000 < original.len(),
            "{} of {} bytes",
            shipped.len(),
            original.len()
        );
        let text = String::from_utf8_lossy(&shipped);
        assert_eq!(
            text.matches(axcenity_assets::COOKED_IMAGE_SCHEME).count(),
            2
        );

        assert_eq!(axcenity_assets::cooked_models(&unpacked, model), cooked);
        let built = load(&unpacked);
        assert_eq!(built.primitives.len(), whole.primitives.len());
        for (a, b) in built.primitives.iter().zip(&whole.primitives) {
            let (a, b) = (&a.material, &b.material);
            for (built, whole) in [
                (&a.base_color_texture, &b.base_color_texture),
                (&a.normal_texture, &b.normal_texture),
            ] {
                assert_eq!(built.is_some(), whole.is_some());
                if let (Some(built), Some(whole)) = (built, whole) {
                    assert!(built.cooked().is_some(), "from the cooked copy");
                    assert_eq!((built.width, built.height), (whole.width, whole.height));
                    // Pixels come from the cooked copy when something asks.
                    assert_eq!(
                        built.rgba().len(),
                        (built.width * built.height * 4) as usize
                    );
                }
            }
        }
    }

    /// R13: a profile's settings reach the game, the report names what went
    /// in, and a profile that stops on problems refuses a project Asset
    /// Check finds broken.
    #[test]
    fn a_profile_shapes_the_build_writes_a_report_and_can_stop_on_problems() {
        let scratch = Scratch::new("profile");
        let project = scratch.root.join("project");
        let (_, development) = project::built_in_profiles()
            .into_iter()
            .find(|(name, _)| *name == "Development")
            .unwrap();
        let built = build_game_with(
            &project,
            &scratch.root.join("out"),
            ExportTarget::Linux,
            &scratch.root.join("player"),
            false,
            &Profile {
                name: "Development",
                settings: &development,
                world: None,
                steam_sdk: None,
            },
        )
        .unwrap();
        assert_eq!(built.report.profile, "Development");
        // The scratch copy leaves out the terrain's data folder, which
        // Asset Check reports; that one is the baseline.
        let baseline = built.report.problems.len();
        assert!(built.report.files > 0);
        assert_eq!(
            built.report_path,
            scratch.report(ExportTarget::Linux, project::BUILD_REPORT_TEXT_FILE)
        );
        assert!(
            fs::read_to_string(&built.report_path)
                .unwrap()
                .contains("Development")
        );
        let written: serde_json::Value = serde_json::from_slice(
            &fs::read(scratch.report(ExportTarget::Linux, project::BUILD_REPORT_FILE)).unwrap(),
        )
        .unwrap();
        assert_eq!(written["profile"], "Development");
        let unpacked = scratch.root.join("unpacked");
        project::unpack_game(
            &fs::read(scratch.out(ExportTarget::Linux, "data/game.axgame")).unwrap(),
            &unpacked,
        )
        .unwrap();
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(unpacked.join("axcenity.json")).unwrap()).unwrap();
        assert_eq!(manifest["developer_console"], true);

        // A model that won't import: reported, and a stopping profile refuses.
        fs::create_dir_all(project.join("assets/models")).unwrap();
        fs::write(project.join("assets/models/broken.glb"), b"not a glb").unwrap();
        let built = scratch.build(ExportTarget::Linux, false);
        assert_eq!(
            built.report.problems.len(),
            baseline + 1,
            "{:?}",
            built.report.problems
        );
        let stopping = project::BuildProfile {
            stop_on_problems: true,
            ..project::BuildProfile::default()
        };
        let refused = build_game_with(
            &project,
            &scratch.root.join("out-stopped"),
            ExportTarget::Linux,
            &scratch.root.join("player"),
            false,
            &Profile {
                name: "Strict",
                settings: &stopping,
                world: None,
                steam_sdk: None,
            },
        )
        .unwrap_err();
        assert!(refused.contains("broken.glb"), "{refused}");
        assert!(
            !scratch
                .root
                .join("out-stopped")
                .join("game.axgame")
                .exists()
        );
    }

    /// How much G12 saves on the bigger examples. Cooks a copy of each, so
    /// it's slow; run by hand:
    /// `cargo test -p axcenity-editor --release cooked_only_sizes -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn cooked_only_sizes() {
        fn copy(from: &Path, to: &Path) {
            fs::create_dir_all(to).unwrap();
            for entry in fs::read_dir(from).unwrap().flatten() {
                let target = to.join(entry.file_name());
                if entry.file_type().unwrap().is_dir() {
                    copy(&entry.path(), &target);
                } else {
                    fs::copy(entry.path(), &target).unwrap();
                }
            }
        }
        for name in ["pbr", "character", "roads"] {
            let folder = std::env::temp_dir().join(format!("axcenity-cooked-only-{name}"));
            let _ = fs::remove_dir_all(&folder);
            copy(&example(name), &folder);
            axcenity_cook::cook_project(&folder, &AtomicBool::new(false), |_, _| {});
            let whole = project::pack_game(&folder).unwrap().len();
            let options = project::PackOptions {
                cooked_only: true,
                ..project::PackOptions::default()
            };
            let cooked_only = project::pack_game_with(&folder, options).unwrap().len();
            let mb = |bytes: usize| bytes as f64 / 1_048_576.0;
            println!(
                "{name}: {:.1} MB with sources, {:.1} MB cooked only ({:.0}%)",
                mb(whole),
                mb(cooked_only),
                100.0 * cooked_only as f64 / whole as f64
            );
            let _ = fs::remove_dir_all(&folder);
        }
    }

    #[test]
    fn a_build_credits_the_toolbox_assets_still_in_the_project() {
        use axcenity_toolbox::provenance::{Snapshot, SourcedFile};
        use axcenity_toolbox::record::{AssetRecord, Kind};
        let scratch = Scratch::new("credits");
        let project = scratch.root.join("project");
        fs::create_dir_all(project.join("assets/textures/Rock030")).unwrap();
        fs::write(project.join("assets/textures/Rock030/Rock030.png"), b"x").unwrap();
        let mut snapshot = Snapshot::default();
        for (id, name, license) in [("Rock030", "Rock 030", "CC0"), ("gone", "Gone", "CC-BY")] {
            let record = AssetRecord {
                provider: "ambientcg".into(),
                id: id.into(),
                kind: Kind::Texture,
                name: name.into(),
                license: license.into(),
                ..AssetRecord::default()
            };
            snapshot.files.push(SourcedFile {
                path: format!("assets/textures/{id}"),
                key: record.key(),
                variant: "1K-PNG".into(),
                uid: None,
            });
            snapshot.assets.insert(record.key(), record);
        }
        snapshot.write(&project).unwrap();
        scratch.build(ExportTarget::Windows, false);
        let credits =
            fs::read_to_string(scratch.out(ExportTarget::Windows, "data/CREDITS.txt")).unwrap();
        assert!(credits.contains("Rock 030"), "{credits}");
        assert!(!credits.contains("Gone"), "{credits}");
    }

    #[test]
    fn a_build_without_toolbox_assets_has_no_credits_file() {
        let scratch = Scratch::new("no-credits");
        scratch.build(ExportTarget::Windows, false);
        assert!(
            !scratch
                .out(ExportTarget::Windows, "data/CREDITS.txt")
                .exists()
        );
    }

    #[test]
    fn a_windows_build_is_the_player_and_the_game_side_by_side() {
        let scratch = Scratch::new("windows");
        let built = scratch.build(ExportTarget::Windows, false);
        assert_eq!(
            built.run,
            scratch.out(ExportTarget::Windows, "Hello Part.exe")
        );
        assert_eq!(built.folder, scratch.out(ExportTarget::Windows, ""));
        assert_eq!(fs::read(&built.run).unwrap(), b"pretend player");
        let game = fs::read(scratch.out(ExportTarget::Windows, "data/game.axgame")).unwrap();
        project::unpack_game(&game, &scratch.root.join("unpacked")).unwrap();
        assert!(scratch.root.join("unpacked/world.json").is_file());
        // The player's license, Axcenity's notices and the licenses of the
        // libraries built into the player go with every game.
        let licenses =
            fs::read_to_string(scratch.out(ExportTarget::Windows, "data/LICENSES.txt")).unwrap();
        for part in [
            "Apache License\n                           Version 2.0",
            "Copyright 2026 Paul Janota and contributors",
            "Third-party licenses in Axcenity Engine",
            "luau0-src",
        ] {
            assert!(licenses.contains(part), "LICENSES.txt has no {part:?}");
        }
        // Only the program and its data folder: the report is beside.
        let mut names: Vec<_> = fs::read_dir(&built.folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["Hello Part.exe", "data"]);
        assert!(built.report_path.is_file());
        assert!(built.archive.is_none());
    }

    #[test]
    fn a_macos_build_is_an_app_bundle_whose_info_names_the_player() {
        let scratch = Scratch::new("macos");
        let built = scratch.build(ExportTarget::MacOS, false);
        assert_eq!(
            built.run,
            scratch.out(ExportTarget::MacOS, "Hello Part.app")
        );
        assert!(
            scratch
                .out(
                    ExportTarget::MacOS,
                    "Hello Part.app/Contents/MacOS/Hello Part"
                )
                .is_file()
        );
        assert!(
            scratch
                .out(
                    ExportTarget::MacOS,
                    "Hello Part.app/Contents/Resources/game.axgame"
                )
                .is_file()
        );
        assert!(
            scratch
                .out(
                    ExportTarget::MacOS,
                    "Hello Part.app/Contents/Resources/LICENSES.txt"
                )
                .is_file()
        );
        let info = fs::read_to_string(
            scratch.out(ExportTarget::MacOS, "Hello Part.app/Contents/Info.plist"),
        )
        .unwrap();
        assert!(info.contains("<key>CFBundleExecutable</key><string>Hello Part</string>"));
        assert!(info.contains("<key>LSMinimumSystemVersion</key><string>11.0</string>"));
    }

    #[test]
    fn a_build_carries_the_games_name_and_icon_and_a_bad_icon_falls_back() {
        let scratch = Scratch::new("branding");
        let project = scratch.root.join("project");
        // No branding: no icon files, and the game's own name.
        scratch.build(ExportTarget::Windows, false);
        assert!(!scratch.out(ExportTarget::Windows, "data/game.ico").exists());
        let name = project::read_manifest(&project).unwrap().name;

        fs::create_dir_all(project.join("assets/branding")).unwrap();
        image::RgbaImage::from_pixel(128, 128, image::Rgba([30, 90, 200, 255]))
            .save(project.join("assets/branding/icon.png"))
            .unwrap();
        let branding = project::branding::Branding {
            icon: Some("assets/branding/icon.png".into()),
            banner: None,
        };
        project::branding::set_branding(&project, &branding).unwrap();
        let built = scratch.build(ExportTarget::Windows, false);
        // The pretend player isn't a Windows program, so the icon can't go
        // in its resources: said, and the build goes on with the .ico.
        assert_eq!(built.notes.len(), 1, "{:?}", built.notes);
        assert!(
            built.notes[0].contains("couldn't be put on Hello Part.exe"),
            "{:?}",
            built.notes
        );
        let ico = fs::read(scratch.out(ExportTarget::Windows, "data/game.ico")).unwrap();
        assert_eq!(&ico[..4], &[0, 0, 1, 0]);

        scratch.build(ExportTarget::MacOS, false);
        let icns = fs::read(scratch.out(
            ExportTarget::MacOS,
            "Hello Part.app/Contents/Resources/game.icns",
        ))
        .unwrap();
        assert_eq!(&icns[..4], b"icns");
        let info = fs::read_to_string(
            scratch.out(ExportTarget::MacOS, "Hello Part.app/Contents/Info.plist"),
        )
        .unwrap();
        assert!(info.contains("<key>CFBundleIconFile</key><string>game</string>"));
        assert!(info.contains(&format!("<key>CFBundleName</key><string>{name}</string>")));

        scratch.build(ExportTarget::Linux, false);
        let png = image::open(scratch.out(ExportTarget::Linux, "data/icon.png")).unwrap();
        assert_eq!((png.width(), png.height()), (128, 128));
        let entry =
            fs::read_to_string(scratch.out(ExportTarget::Linux, "Hello Part.desktop")).unwrap();
        assert!(entry.contains(&format!("Name={name}\n")), "{entry}");

        // A banner-shaped icon is said, and the build goes on without it.
        image::RgbaImage::from_pixel(300, 100, image::Rgba([0, 0, 0, 255]))
            .save(project.join("assets/branding/icon.png"))
            .unwrap();
        let _ = fs::remove_dir_all(scratch.root.join("out"));
        let built = scratch.build(ExportTarget::Windows, false);
        assert_eq!(built.notes.len(), 1, "{:?}", built.notes);
        assert!(built.notes[0].contains("300×100"), "{:?}", built.notes);
        assert!(!scratch.out(ExportTarget::Windows, "data/game.ico").exists());
    }

    #[test]
    fn the_linux_launcher_runs_the_player_beside_it_wherever_it_is_opened_from() {
        let scratch = Scratch::new("linux");
        scratch.build(ExportTarget::Linux, false);
        let entry =
            fs::read_to_string(scratch.out(ExportTarget::Linux, "Hello Part.desktop")).unwrap();
        let exec = entry
            .lines()
            .find_map(|line| line.strip_prefix("Exec="))
            .unwrap();
        // Undo the file format's backslash doubling, then the Exec quoting,
        // as a desktop environment does.
        let exec = exec.replace("\\\\", "\\");
        assert_eq!(
            exec,
            r#"sh -c "exec \"\$(dirname \"\$0\")/Hello Part\"" %k"#
        );
        #[cfg(unix)]
        {
            let script = r#"exec "$(dirname "$0")/Hello Part""#;
            let player = scratch.out(ExportTarget::Linux, "Hello Part");
            fs::write(&player, "#!/bin/sh\necho started from \"$0\"\n").unwrap();
            mark_executable(&player).unwrap();
            let output = std::process::Command::new("sh")
                .args(["-c", script])
                .arg(scratch.out(ExportTarget::Linux, "Hello Part.desktop"))
                .current_dir(std::env::temp_dir())
                .output()
                .unwrap();
            assert!(output.status.success());
            assert!(String::from_utf8_lossy(&output.stdout).contains("started from"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_player_is_marked_executable_for_macos_and_linux() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = Scratch::new("executable");
        // The source player isn't executable (as one from a Windows copy).
        for (target, run) in [
            (ExportTarget::Linux, "Hello Part"),
            (
                ExportTarget::MacOS,
                "Hello Part.app/Contents/MacOS/Hello Part",
            ),
        ] {
            scratch.build(target, false);
            let mode = fs::metadata(scratch.out(target, run))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o111, 0o111, "{run}");
        }
    }

    #[test]
    fn the_zip_keeps_the_executable_mark_and_holds_only_the_build() {
        let scratch = Scratch::new("zip");
        fs::create_dir_all(scratch.root.join("out")).unwrap();
        fs::write(scratch.root.join("out/someone-elses-file.txt"), "keep out").unwrap();
        let built = scratch.build(ExportTarget::MacOS, true);
        let archive = built.archive.unwrap();
        assert_eq!(
            archive,
            scratch.root.join("out/Hello Part/Hello Part-macos.zip")
        );
        let mut zip = zip::ZipArchive::new(fs::File::open(&archive).unwrap()).unwrap();
        let mut names: Vec<_> = zip.file_names().map(str::to_owned).collect();
        names.sort();
        assert_eq!(
            names,
            [
                "Hello Part/Hello Part.app/Contents/Info.plist",
                "Hello Part/Hello Part.app/Contents/MacOS/Hello Part",
                "Hello Part/Hello Part.app/Contents/Resources/LICENSES.txt",
                "Hello Part/Hello Part.app/Contents/Resources/game.axgame",
            ]
        );
        let mut player = zip
            .by_name("Hello Part/Hello Part.app/Contents/MacOS/Hello Part")
            .unwrap();
        assert_eq!(player.unix_mode().unwrap() & 0o777, 0o755);
        let mut bytes = Vec::new();
        player.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, b"pretend player");
        drop(player);
        let game = zip
            .by_name("Hello Part/Hello Part.app/Contents/Resources/game.axgame")
            .unwrap();
        assert_eq!(game.unix_mode().unwrap() & 0o777, 0o644);
        assert!(scratch.root.join("out/someone-elses-file.txt").is_file());
    }

    /// A rebuild replaces the earlier build of that system (files it no
    /// longer has go), and never empties a folder that isn't one.
    #[test]
    fn a_rebuild_replaces_the_earlier_build_but_not_someone_elses_folder() {
        let scratch = Scratch::new("rebuild");
        scratch.build(ExportTarget::Windows, false);
        let stale = scratch.out(ExportTarget::Windows, "data/old-file.txt");
        fs::write(&stale, "from an earlier build").unwrap();
        scratch.build(ExportTarget::Windows, false);
        assert!(!stale.exists());
        assert!(
            scratch
                .out(ExportTarget::Windows, "Hello Part.exe")
                .is_file()
        );

        let theirs = scratch.out(ExportTarget::Linux, "notes.txt");
        fs::create_dir_all(theirs.parent().unwrap()).unwrap();
        fs::write(&theirs, "mine").unwrap();
        let refused = build_game(
            &scratch.root.join("project"),
            &scratch.root.join("out"),
            ExportTarget::Linux,
            &scratch.root.join("player"),
            false,
        )
        .unwrap_err();
        assert!(refused.contains("aren't an earlier build"), "{refused}");
        assert_eq!(fs::read_to_string(&theirs).unwrap(), "mine");
    }

    #[test]
    fn target_takes_one_system_a_list_or_all() {
        assert_eq!(parse_targets("linux"), Some(vec![ExportTarget::Linux]));
        assert_eq!(
            parse_targets("windows, linux,windows"),
            Some(vec![ExportTarget::Windows, ExportTarget::Linux])
        );
        assert_eq!(parse_targets("all"), Some(ExportTarget::DESKTOP.to_vec()));
        assert_eq!(parse_targets("windows,amiga"), None);
        assert_eq!(parse_targets(""), None);
    }

    /// One packing serves every system: each gets its own folder with the
    /// same game, and a system that can't be built doesn't stop the rest.
    #[test]
    fn one_build_makes_every_system_asked_for() {
        let scratch = Scratch::new("many");
        let release = BuildProfile::default();
        let profile = Profile {
            name: project::RELEASE_PROFILE,
            settings: &release,
            world: None,
            steam_sdk: None,
        };
        let project = scratch.root.join("project");
        let stop = AtomicBool::new(false);
        let prepared = prepare_game(&project, &profile, &stop, &mut |_| {}).unwrap();
        for target in [ExportTarget::Windows, ExportTarget::Linux] {
            write_game(
                &project,
                &scratch.root.join("out"),
                target,
                &scratch.root.join("player"),
                false,
                &profile,
                &prepared,
                &mut |_| {},
            )
            .unwrap();
        }
        let windows = fs::read(scratch.out(ExportTarget::Windows, "data/game.axgame")).unwrap();
        let linux = fs::read(scratch.out(ExportTarget::Linux, "data/game.axgame")).unwrap();
        assert_eq!(windows, linux);
        assert!(
            scratch
                .report(ExportTarget::Windows, "build-report.txt")
                .is_file()
        );
        assert!(
            scratch
                .report(ExportTarget::Linux, "build-report.txt")
                .is_file()
        );

        // Through the job: a system whose player is missing fails alone.
        let editor = scratch.root.join("installed/axcenity-editor");
        fs::create_dir_all(editor.parent().unwrap()).unwrap();
        fs::copy(
            scratch.root.join("player"),
            ExportTarget::current().player_beside(&editor),
        )
        .unwrap();
        let other = ExportTarget::DESKTOP
            .into_iter()
            .find(|&target| target != ExportTarget::current())
            .unwrap();
        let finished = job::run(
            job::Request {
                folder: project.clone(),
                destination: scratch.root.join("job"),
                targets: vec![ExportTarget::current(), other],
                servers: Vec::new(),
                profile_name: project::RELEASE_PROFILE.to_owned(),
                settings: release.clone(),
                world: None,
                steam_sdk: None,
                editor,
                zip: false,
            },
            &stop,
            &mut |_| {},
        );
        assert_eq!(finished.outcomes.len(), 2);
        assert!(finished.outcomes[0].result.is_ok());
        let err = finished.outcomes[1].result.as_ref().err().unwrap();
        assert!(err.contains("missing"), "{err}");
        assert!(!finished.stopped());
    }

    /// Zip for sharing: with the switch on, a system that needn't be
    /// zipped is zipped too, the program still marked to run, the build
    /// reports left out, and nothing in it names the project's folder or
    /// the build's; with it off, there's no zip.
    #[test]
    fn zip_for_sharing_zips_only_the_game_and_names_no_folder_here() {
        let scratch = Scratch::new("share");
        let project = scratch.root.join("project");
        fs::create_dir_all(project.join("assets")).unwrap();
        fs::write(project.join("assets/Rock.blend"), b"a Blender scene").unwrap();
        fs::write(project.join("notes.txt"), b"my plans").unwrap();
        let editor = scratch.root.join("installed/axcenity-editor");
        fs::create_dir_all(editor.parent().unwrap()).unwrap();
        let here = ExportTarget::current();
        fs::copy(scratch.root.join("player"), here.player_beside(&editor)).unwrap();
        let build = |zip: bool| {
            let mut finished = job::run(
                job::Request {
                    folder: project.clone(),
                    destination: scratch.root.join("out"),
                    targets: vec![here],
                    servers: Vec::new(),
                    profile_name: project::RELEASE_PROFILE.to_owned(),
                    settings: BuildProfile::default(),
                    world: None,
                    steam_sdk: None,
                    editor: editor.clone(),
                    zip,
                },
                &AtomicBool::new(false),
                &mut |_| {},
            );
            finished.outcomes.remove(0).result.unwrap()
        };
        if !needs_archive(here) {
            assert_eq!(build(false).archive, None);
        }
        let built = build(true);
        let archive = built.archive.unwrap();
        assert_eq!(
            archive.parent(),
            Some(scratch.root.join("out/Hello Part").as_path())
        );
        let mut zip = zip::ZipArchive::new(fs::File::open(&archive).unwrap()).unwrap();
        let names: Vec<String> = zip.file_names().map(str::to_owned).collect();
        assert!(
            names.iter().all(|name| name.starts_with("Hello Part/")),
            "{names:?}"
        );
        assert!(!names.iter().any(|name| name.contains("Build reports")));
        let program = names
            .iter()
            .find(|name| !name.contains('.') || name.ends_with(".exe"))
            .cloned()
            .expect("the program is in the zip");
        if here != ExportTarget::Windows {
            let entry = zip.by_name(&program).unwrap();
            assert_eq!(entry.unix_mode().unwrap() & 0o777, 0o755, "{program}");
        }
        // Unpacked, no file in the game names the folders it came from.
        let game_entry = names
            .iter()
            .find(|name| name.ends_with("game.axgame"))
            .unwrap()
            .clone();
        let mut game = Vec::new();
        zip.by_name(&game_entry)
            .unwrap()
            .read_to_end(&mut game)
            .unwrap();
        let unpacked = scratch.root.join("unpacked");
        project::unpack_game(&game, &unpacked).unwrap();
        let mut files = vec![unpacked.clone()];
        let mut seen = 0;
        while let Some(path) = files.pop() {
            if path.is_dir() {
                files.extend(fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
                continue;
            }
            seen += 1;
            let text = String::from_utf8_lossy(&fs::read(&path).unwrap()).into_owned();
            let root = scratch.root.display().to_string();
            assert!(!text.contains(&root), "{} names {root}", path.display());
        }
        assert!(seen >= 2, "{seen} files");
        assert!(!unpacked.join("assets/Rock.blend").exists());
        assert!(!unpacked.join("notes.txt").exists());
    }

    /// P2.1: a build can make the game's dedicated server beside its
    /// players: the same game in `game/`, the installed editor's server, a
    /// start script, the hosting samples and a zip whose files unzip at the
    /// top of a panel server; a system without a server fails alone.
    #[test]
    fn a_build_makes_the_games_dedicated_server_beside_its_players() {
        let scratch = Scratch::new("server");
        let project = scratch.root.join("project");
        let editor = scratch.root.join("installed/axcenity-editor");
        fs::create_dir_all(editor.parent().unwrap()).unwrap();
        let here = ExportTarget::current();
        fs::copy(scratch.root.join("player"), here.player_beside(&editor)).unwrap();
        // Linux's server, the hosts' usual system, ships with every editor.
        let linux_server = ExportTarget::Linux.program_beside(Program::Server, &editor);
        fs::create_dir_all(linux_server.parent().unwrap()).unwrap();
        fs::write(&linux_server, b"\0GLIBC_2.17\0GLIBC_2.35\0pretend server").unwrap();
        let missing = ExportTarget::DESKTOP
            .into_iter()
            .find(|&target| target != here && target != ExportTarget::Linux)
            .unwrap();
        let release = BuildProfile::default();
        let finished = job::run(
            job::Request {
                folder: project.clone(),
                destination: scratch.root.join("out"),
                targets: vec![here],
                servers: vec![ExportTarget::Linux, missing],
                profile_name: project::RELEASE_PROFILE.to_owned(),
                settings: release,
                world: None,
                steam_sdk: None,
                editor,
                zip: false,
            },
            &AtomicBool::new(false),
            &mut |_| {},
        );
        let programs: Vec<Program> = finished.outcomes.iter().map(|o| o.program).collect();
        assert_eq!(
            programs,
            [Program::Player, Program::Server, Program::Server]
        );
        assert!(finished.outcomes[0].result.is_ok());
        let built = finished.outcomes[1].result.as_ref().unwrap();
        let err = finished.outcomes[2].result.as_ref().err().unwrap();
        assert!(err.contains("servers/"), "{err}");

        let server = scratch.root.join("out/Hello Part/Server/Linux");
        assert_eq!(built.folder, server);
        assert_eq!(built.run, server.join("start.sh"));
        let game = fs::read(server.join("game/game.axgame")).unwrap();
        let players = fs::read(scratch.out(here, "data/game.axgame")).unwrap();
        assert_eq!(game, players, "the server serves the players' game");
        assert!(
            fs::read(server.join("axcenity-server"))
                .unwrap()
                .ends_with(b"pretend server")
        );
        let start = fs::read_to_string(server.join("start.sh")).unwrap();
        assert!(start.contains("./axcenity-server game --port"), "{start}");
        for file in [
            "README.txt",
            "LICENSE",
            "NOTICE",
            "THIRD_PARTY_LICENSES.txt",
            "hosting/axcenity-server.service",
            "hosting/Dockerfile",
            "hosting/egg-axcenity-server.json",
        ] {
            assert!(server.join(file).is_file(), "{file}");
        }
        let readme = fs::read_to_string(server.join("README.txt")).unwrap();
        assert!(readme.contains("glibc 2.35"), "{readme}");
        assert!(built.notes.is_empty(), "{:?}", built.notes);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for program in ["axcenity-server", "start.sh"] {
                let mode = fs::metadata(server.join(program))
                    .unwrap()
                    .permissions()
                    .mode();
                assert_eq!(mode & 0o111, 0o111, "{program}");
            }
        }
        assert!(
            scratch
                .root
                .join("out/Hello Part/Build reports/Linux server/build-report.txt")
                .is_file()
        );

        // The zip holds the folder's files at its top, the programs marked.
        let archive = built.archive.as_ref().unwrap();
        assert_eq!(
            archive,
            &scratch
                .root
                .join("out/Hello Part/Hello Part-linux-server.zip")
        );
        let mut zip = zip::ZipArchive::new(fs::File::open(archive).unwrap()).unwrap();
        let mut zipped = zip.by_name("game/game.axgame").unwrap();
        let mut bytes = Vec::new();
        zipped.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, game);
        drop(zipped);
        let program = zip.by_name("axcenity-server").unwrap();
        assert_eq!(program.unix_mode().unwrap() & 0o111, 0o111);
        drop(program);
        assert!(zip.by_name("hosting/egg-axcenity-server.json").is_ok());

        // A server needing a newer C library than the egg's image is said.
        let newer = scratch.root.join("newer-server");
        fs::write(&newer, b"\0GLIBC_2.41\0").unwrap();
        let release = BuildProfile::default();
        let profile = Profile {
            name: project::RELEASE_PROFILE,
            settings: &release,
            world: None,
            steam_sdk: None,
        };
        let prepared =
            prepare_game(&project, &profile, &AtomicBool::new(false), &mut |_| {}).unwrap();
        let rebuilt = server::write_server(
            &project,
            &scratch.root.join("out"),
            ExportTarget::Linux,
            &newer,
            &profile,
            &prepared,
            &mut |_| {},
        )
        .unwrap();
        assert!(
            rebuilt.notes.iter().any(|note| note.contains("glibc 2.41")),
            "{:?}",
            rebuilt.notes
        );
    }

    #[test]
    fn a_games_name_becomes_a_file_name_every_system_takes() {
        assert_eq!(file_name_for("Desert Homestead"), "Desert Homestead");
        assert_eq!(file_name_for("  What? A <Game>: 2.  "), "What A Game 2");
        assert_eq!(file_name_for("$100 `fun` \\/"), "100 fun");
        assert_eq!(file_name_for("..."), "Game");
        assert_eq!(file_name_for("con"), "Game");
        assert_eq!(file_name_for("50% off"), "50% off");
        assert!(linux_desktop_entry("50% off", "50% off").contains("/50%% off"));
    }

    #[test]
    fn a_missing_player_is_an_error_that_says_where_it_belongs() {
        let scratch = Scratch::new("missing");
        let other = [
            ExportTarget::Windows,
            ExportTarget::MacOS,
            ExportTarget::Linux,
        ]
        .into_iter()
        .find(|&target| target != ExportTarget::current())
        .unwrap();
        let err = build_game(
            &scratch.root.join("project"),
            &scratch.root.join("out"),
            other,
            &scratch.root.join("no-player"),
            false,
        )
        .unwrap_err();
        assert!(
            err.contains(&format!("players/{}", other.directory())),
            "{err}"
        );
        assert!(!scratch.root.join("out").exists());
        assert_eq!(
            other.player_beside(Path::new("/opt/axcenity/axcenity-editor")),
            Path::new("/opt/axcenity/players")
                .join(other.directory())
                .join(other.program_file(Program::Player))
        );
    }
}
