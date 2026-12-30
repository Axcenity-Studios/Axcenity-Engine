//! Which player program a build copies, and making it when the editor runs
//! from the engine's source tree. A dedicated server build copies the
//! server the same way ([`Program::Server`]): an installed editor's beside
//! it (`servers/<os>/` for another OS's), else compiled from the source
//! tree with the same profile.
//!
//! An installed editor ships its players (its own OS's beside it, the others
//! in `players/<os>/`), all from the same release. An editor run from the
//! source tree (`cargo run -p axcenity-editor`) used to copy whatever
//! `axcenity-player` sat beside it in `target/<profile>/`, which nothing
//! keeps up to date: a player days older than the editor opened today's
//! projects wrong (the world missing, a stand-in character). From the
//! source tree a build now compiles the player first with
//! `cargo build --profile game -p axcenity-player` (release without debug
//! info, in its own `target/game` folder), which does nothing when it's
//! already current.
//!
//! The program says which engine commit it's from (`--version`), and a new
//! commit used to make cargo build it again (3 to 5 minutes, thin LTO)
//! even when only documentation changed. It's now given the commit its
//! code last changed in ([`code_commit`]), so a commit to docs, the wiki,
//! plans or release notes leaves it current (production readiness P2.4).

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use super::{ExportTarget, web};

/// A program a build ships: the game's player, or its dedicated server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    Player,
    Server,
}

impl Program {
    /// Its Cargo package.
    pub fn package(self) -> &'static str {
        match self {
            Program::Player => "axcenity-player",
            Program::Server => "axcenity-server",
        }
    }

    /// What it's called in messages.
    pub fn word(self) -> &'static str {
        match self {
            Program::Player => "player",
            Program::Server => "server",
        }
    }
}

/// Where a build's player comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayerSource {
    /// A player that's already there: an installed editor's.
    Shipped(PathBuf),
    /// Compiled from the engine's source tree at `workspace`, into its
    /// `target` folder.
    Compiled {
        workspace: PathBuf,
        target_dir: PathBuf,
    },
    /// This computer can't make one: why, and what to do instead.
    Unavailable(String),
}

/// The engine's source tree an editor program at `editor` was built in:
/// `<workspace>/target/<profile>/axcenity-editor` (or under a target triple
/// or the rebuild folder), where `<workspace>` has the player's sources.
/// Returns the workspace and its `target` folder.
pub fn source_tree(editor: &Path) -> Option<(PathBuf, PathBuf)> {
    for folder in editor.ancestors().skip(1) {
        if folder.file_name().is_some_and(|name| name == "target")
            && let Some(workspace) = folder.parent()
            && workspace.join("Cargo.toml").is_file()
            && workspace.join("crates/player/Cargo.toml").is_file()
        {
            return Some((workspace.to_owned(), folder.to_owned()));
        }
    }
    None
}

/// The Rust target a player for `target` is compiled for from this
/// computer, `None` for this computer's own (no `--target`).
fn rust_target(target: ExportTarget) -> Option<&'static str> {
    if target == ExportTarget::current() {
        return None;
    }
    Some(match target {
        // MinGW's toolchain, as `packaging/` cross-builds it.
        ExportTarget::Windows => "x86_64-pc-windows-gnu",
        ExportTarget::Linux => "x86_64-unknown-linux-gnu",
        ExportTarget::MacOS => "aarch64-apple-darwin",
        ExportTarget::Web => "wasm32-unknown-unknown",
    })
}

/// Why a macOS player can't be compiled here: Apple's linker and system
/// libraries only come with Xcode, on a Mac.
pub const MAC_ONLY_ON_A_MAC: &str = "A macOS player can only be compiled on a Mac (Apple's \
     linker and libraries come with Xcode). Build the macOS version from the editor on a \
     Mac, or put a released macOS player in `players/macos` beside the editor.";

/// Why a macOS server can't be compiled here (see [`MAC_ONLY_ON_A_MAC`]).
pub const MAC_SERVER_ONLY_ON_A_MAC: &str = "A macOS server can only be compiled on a Mac \
     (Apple's linker and libraries come with Xcode). Most hosts run Linux: build the Linux \
     server instead.";

/// Why there's no web server: a web page can't host a game.
pub const NO_WEB_SERVER: &str = "A web page can't host a game: build the Linux, Windows or \
     macOS server instead.";

/// Where the player for `target` comes from, for the editor at `editor`.
pub fn player_source(target: ExportTarget, editor: &Path) -> PlayerSource {
    program_source(Program::Player, target, editor)
}

/// Where `program` for `target` comes from, for the editor at `editor`.
pub fn program_source(program: Program, target: ExportTarget, editor: &Path) -> PlayerSource {
    if target == ExportTarget::Web && program == Program::Server {
        return PlayerSource::Unavailable(NO_WEB_SERVER.to_owned());
    }
    if let Some((workspace, target_dir)) = source_tree(editor) {
        if target == ExportTarget::Web
            && let Some(why) = web::missing_tools()
        {
            return PlayerSource::Unavailable(why);
        }
        if target == ExportTarget::MacOS && ExportTarget::current() != ExportTarget::MacOS {
            return PlayerSource::Unavailable(
                match program {
                    Program::Player => MAC_ONLY_ON_A_MAC,
                    Program::Server => MAC_SERVER_ONLY_ON_A_MAC,
                }
                .to_owned(),
            );
        }
        return PlayerSource::Compiled {
            workspace,
            target_dir,
        };
    }
    let shipped = target.program_beside(program, editor);
    if shipped.is_file() {
        PlayerSource::Shipped(shipped)
    } else {
        PlayerSource::Unavailable(format!(
            "the {} for {} is missing: put it {}.",
            program.word(),
            target.directory(),
            target.program_place(program)
        ))
    }
}

/// A step of compiling the player, for a progress bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Compiling {
    /// What cargo is doing, in words.
    pub text: String,
    /// About how far along, 0 to 1 (crates done of those the player needs).
    pub fraction: f32,
}

/// The cargo program to run: the one that started this editor (`cargo
/// run` sets `CARGO`), else rustup's in the home folder, else `cargo` on
/// the PATH (an editor started from a desktop menu may not have
/// `~/.cargo/bin` on it).
fn cargo_program() -> PathBuf {
    if let Some(cargo) = std::env::var_os("CARGO") {
        return PathBuf::from(cargo);
    }
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".cargo")));
    if let Some(home) = home {
        let name = if cfg!(windows) { "cargo.exe" } else { "cargo" };
        let cargo = home.join("bin").join(name);
        if cargo.is_file() {
            return cargo;
        }
    }
    PathBuf::from("cargo")
}

/// The C compilers and linker MinGW cross builds need from Linux: the
/// `-posix` ones where installed (the `win32` ones fail to link Luau).
fn mingw_environment(command: &mut Command) {
    let posix = |tool: &str| {
        let name = format!("x86_64-w64-mingw32-{tool}-posix");
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .any(|folder| folder.join(&name).is_file())
            .then_some(name)
    };
    if let Some(gcc) = posix("gcc") {
        command
            .env("CC_x86_64_pc_windows_gnu", &gcc)
            .env("CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER", &gcc);
    }
    if let Some(gxx) = posix("g++") {
        command.env("CXX_x86_64_pc_windows_gnu", gxx);
    }
}

/// How many crates the player needs for `rust_target`, from `cargo
/// metadata`, to size the progress bar; `None` when it can't say.
fn crates_needed(
    cargo: &Path,
    workspace: &Path,
    package: &str,
    rust_target: Option<&str>,
) -> Option<usize> {
    let mut command = Command::new(cargo);
    command
        .current_dir(workspace)
        .args(["metadata", "--format-version", "1", "--filter-platform"])
        .arg(rust_target.map_or_else(
            || axcenity_release::BuildInfo::current().target,
            str::to_owned,
        ))
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    no_window(&mut command);
    let output = command.output().ok()?;
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let player = metadata["packages"]
        .as_array()?
        .iter()
        .find(|candidate| candidate["name"] == package)?["id"]
        .as_str()?
        .to_owned();
    let nodes = metadata["resolve"]["nodes"].as_array()?;
    let deps = |id: &str| -> Vec<String> {
        nodes
            .iter()
            .find(|node| node["id"] == id)
            .and_then(|node| node["deps"].as_array())
            .map(|deps| {
                deps.iter()
                    .filter(|dep| {
                        dep["dep_kinds"]
                            .as_array()
                            .is_some_and(|kinds| kinds.iter().any(|kind| kind["kind"] != "dev"))
                    })
                    .filter_map(|dep| dep["pkg"].as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut seen = std::collections::HashSet::from([player.clone()]);
    let mut next = vec![player];
    while let Some(id) = next.pop() {
        for dep in deps(&id) {
            if seen.insert(dep.clone()) {
                next.push(dep);
            }
        }
    }
    Some(seen.len())
}

/// Hides the console window a child program would open on Windows.
fn no_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

/// The source tree's folders (and its top-level `.md` files) that no
/// program is made from: a commit that changes only these doesn't make the
/// player or server older.
const NOT_CODE: [&str; 9] = [
    ":(exclude)docs",
    ":(exclude)wiki",
    ":(exclude)plans",
    ":(exclude)prd",
    ":(exclude)guides",
    ":(exclude)benchmarks",
    ":(exclude)releases",
    ":(exclude)local",
    ":(exclude,glob)*.md",
];

/// The newest commit in `workspace` that changed anything a program is
/// made from (all but [`NOT_CODE`]), or `None` without git or a repository.
pub(crate) fn code_commit(workspace: &Path) -> Option<String> {
    let mut command = Command::new("git");
    command
        .current_dir(workspace)
        .args(["log", "-1", "--format=%H", "--", "."])
        .args(NOT_CODE)
        .stdin(Stdio::null());
    no_window(&mut command);
    let out = command.output().ok()?;
    let commit = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (out.status.success() && commit.len() == 40).then_some(commit)
}

/// The workspace's Cargo profile a game's player is compiled with: release
/// without debug info, so the program players get is about a quarter of its
/// size (83 MB, not 345 MB with release's line tables), in a folder of its own so it
/// never makes `cargo build --release` start again.
const PLAYER_PROFILE: &str = "game";

/// The web player's Cargo package.
const WEB_PACKAGE: &str = "axcenity-player-web";

/// The rustc flags cargo would use from the environment for a compiled
/// program: `CARGO_ENCODED_RUSTFLAGS`, else `RUSTFLAGS`, else (for the web
/// player) the web toolchain's own `web_flags`.
fn inherited_rustflags(web_flags: Option<&str>) -> Vec<String> {
    let set = |name: &str| {
        std::env::var(name)
            .ok()
            .filter(|flags| !flags.trim().is_empty())
    };
    if let Some(encoded) = set("CARGO_ENCODED_RUSTFLAGS") {
        return encoded.split('\x1f').map(str::to_owned).collect();
    }
    set("RUSTFLAGS")
        .or_else(|| web_flags.map(str::to_owned))
        .map(|flags| flags.split_whitespace().map(str::to_owned).collect())
        .unwrap_or_default()
}

/// `inherited` and a `--remap-path-prefix` for each of `folders` (a folder
/// and the name it's written as), as `CARGO_ENCODED_RUSTFLAGS` takes them.
/// Rust writes each source file's path into a program, for the message a
/// crash prints, and the crates cargo downloaded are under the home
/// folder, whose path holds the user's name: with these, a game sent to a
/// friend says `cargo/registry/…` instead. rustc applies the last flag
/// that matches, so a folder inside another comes after it. (Cargo then
/// skips any rustflags in its config files for this build.)
fn private_path_flags(inherited: Vec<String>, folders: &[(Option<&Path>, &str)]) -> String {
    let mut flags = inherited;
    for (folder, name) in folders {
        if let Some(folder) = folder.filter(|folder| !folder.as_os_str().is_empty()) {
            flags.push(format!("--remap-path-prefix={}={name}", folder.display()));
        }
    }
    flags.join("\x1f")
}

/// Compiles `program` (the game player or its server) for `target` in
/// `workspace` (cargo does nothing when it's current), telling `progress`
/// as crates finish, and returns the program. Stops (killing cargo) once
/// `stop` is set.
pub fn compile_program(
    program: Program,
    workspace: &Path,
    target_dir: &Path,
    target: ExportTarget,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(Compiling),
) -> Result<PathBuf, String> {
    let cargo = cargo_program();
    let rust_target = rust_target(target);
    let web = target == ExportTarget::Web;
    let (package, word) = match (program, web) {
        // The web player is a library the page loads (`crates/player-web`).
        (Program::Player, true) => (WEB_PACKAGE, program.word()),
        _ => (program.package(), program.word()),
    };
    let toolchain = if web {
        progress(Compiling {
            text: "Setting up the web player's compilers (wasi-sdk is downloaded once)".to_owned(),
            fraction: 0.0,
        });
        Some(web::toolchain(workspace)?)
    } else {
        None
    };
    let folder = toolchain
        .as_ref()
        .map_or(workspace, |toolchain| toolchain.folder.as_path());
    progress(Compiling {
        text: format!("Checking the {word} is up to date"),
        fraction: 0.0,
    });
    let needed = crates_needed(&cargo, workspace, package, rust_target);
    let mut command = Command::new(&cargo);
    command
        .current_dir(folder)
        .args(["build", "--profile", PLAYER_PROFILE, "-p", package]);
    if !web {
        command.args(["--bin", package]);
    }
    for (name, value) in toolchain.iter().flat_map(|toolchain| &toolchain.env) {
        command.env(name, value);
    }
    // No folder of this computer (its user's name) goes into the program.
    let web_flags = toolchain
        .iter()
        .flat_map(|toolchain| &toolchain.env)
        .find_map(|(name, value)| {
            (name == "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS")
                .then(|| value.to_string_lossy().into_owned())
        });
    let home = std::env::home_dir();
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|home| home.join(".cargo")));
    command
        .env(
            "CARGO_ENCODED_RUSTFLAGS",
            private_path_flags(
                inherited_rustflags(web_flags.as_deref()),
                &[
                    (home.as_deref(), "~"),
                    (cargo_home.as_deref(), "cargo"),
                    (Some(workspace), "axcenity"),
                    (Some(target_dir), "target"),
                ],
            ),
        )
        .env_remove("RUSTFLAGS");
    command
        .args(["--message-format", "json-render-diagnostics"])
        .arg("--target-dir")
        .arg(target_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // `cargo run` gives the editor these for itself; the player's
        // build picks its own.
        .env_remove("CARGO_PRIMARY_PACKAGE")
        .env_remove("CARGO_MANIFEST_DIR");
    // The commit it's from, so one that changes no code doesn't build it
    // again (`release/build.rs` reads this instead of git's `HEAD`). A
    // release build's own setting stays.
    if std::env::var_os("AXCENITY_BUILD_COMMIT").is_none()
        && std::env::var_os("AXCENITY_OFFICIAL_BUILD").is_none()
        && let Some(commit) = code_commit(workspace)
    {
        command.env("AXCENITY_BUILD_COMMIT", commit);
    }
    if let Some(triple) = rust_target {
        command.args(["--target", triple]);
        if target == ExportTarget::Windows {
            mingw_environment(&mut command);
        }
    }
    no_window(&mut command);
    let mut child = command.spawn().map_err(|err| {
        format!(
            "could not run cargo (`{}`) to compile the {word}: {err}. Install Rust from \
             rustup.rs, or build from an installed editor.",
            cargo.display()
        )
    })?;
    // The compiler's own messages (errors, "Blocking waiting for file
    // lock") come on stderr: the newest is shown, the last ones kept for an
    // error.
    let stderr = child.stderr.take().expect("piped");
    let errors = Arc::new(Mutex::new(Vec::<String>::new()));
    let reading = {
        let errors = Arc::clone(&errors);
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let mut errors = errors.lock().unwrap_or_else(|e| e.into_inner());
                errors.push(line);
                if errors.len() > 40 {
                    errors.remove(0);
                }
            }
        })
    };
    let stdout = child.stdout.take().expect("piped");
    let mut built = None;
    let mut done = 0usize;
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        if stop.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("stopped".to_owned());
        }
        let Ok(message) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        if message["reason"] != "compiler-artifact" {
            continue;
        }
        let build_script = message["target"]["kind"]
            .as_array()
            .is_some_and(|kinds| kinds.iter().any(|kind| kind == "custom-build"));
        if build_script {
            continue;
        }
        done += 1;
        let name = message["target"]["name"].as_str().unwrap_or_default();
        if message["package_id"]
            .as_str()
            .is_some_and(|id| id.contains(package))
            // A library's target is named with `_`.
            && (name == package || name == package.replace('-', "_"))
        {
            if let Some(program) = message["executable"].as_str() {
                built = Some(PathBuf::from(program));
            } else if web {
                // A library's files: the `.wasm` is the engine.
                built = message["filenames"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|file| file.as_str())
                    .find(|file| file.ends_with(".wasm"))
                    .map(PathBuf::from);
            }
        }
        let fraction = needed.map_or(0.5, |needed| (done as f32 / needed.max(1) as f32).min(0.99));
        let text = match needed {
            Some(needed) => format!(
                "Compiling the {word}: {name} ({} of about {needed} crates)",
                done.min(needed)
            ),
            None => format!("Compiling the {word}: {name}"),
        };
        progress(Compiling { text, fraction });
    }
    let status = child
        .wait()
        .map_err(|err| format!("cargo stopped unexpectedly: {err}"))?;
    let _ = reading.join();
    if !status.success() {
        let errors = errors.lock().unwrap_or_else(|e| e.into_inner());
        return Err(explain_failure(program, target, rust_target, &errors));
    }
    let built =
        built.ok_or_else(|| format!("cargo built the {word} but didn't say where it is"))?;
    match &toolchain {
        Some(toolchain) => {
            progress(Compiling {
                text: "Making the web player's page".to_owned(),
                fraction: 0.99,
            });
            web::finish(toolchain, workspace, target_dir, &built)
        }
        None => Ok(built),
    }
}

/// The error for a player that didn't compile: a hint for a missing cross
/// toolchain, then cargo's last lines.
fn explain_failure(
    program: Program,
    target: ExportTarget,
    rust_target: Option<&str>,
    errors: &[String],
) -> String {
    let all = errors.join("\n");
    let mut text = format!(
        "the {} {} didn't compile.",
        target.directory(),
        program.word()
    );
    if let Some(triple) = rust_target {
        if all.contains("can't find crate for `std`")
            || all.contains("can't find crate for `core`")
            || all.contains("target may not be installed")
        {
            text.push_str(&format!(
                " Rust's {triple} target isn't installed: run `rustup target add {triple}`."
            ));
        } else if target == ExportTarget::Windows {
            text.push_str(
                " Compiling for Windows from here needs MinGW-w64 (Fedora: `sudo dnf install \
                 mingw64-gcc mingw64-gcc-c++`; Ubuntu: `sudo apt install mingw-w64`) and \
                 `rustup target add x86_64-pc-windows-gnu`.",
            );
        } else if target == ExportTarget::Linux {
            text.push_str(
                " Compiling for Linux from another system needs a Linux linker and libraries: \
                 build the Linux version from the editor on Linux instead.",
            );
        }
    }
    let tail: Vec<&str> = errors
        .iter()
        .map(String::as_str)
        .filter(|line| !line.trim().is_empty())
        .rev()
        .take(8)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if !tail.is_empty() {
        text.push_str("\n\ncargo said:\n");
        text.push_str(&tail.join("\n"));
    }
    text
}

/// The engine commit a player program was built from (`--version
/// --json`), for the player this computer can run; `None` when it can't
/// be asked.
pub fn player_commit(player: &Path) -> Option<String> {
    let mut command = Command::new(player);
    command
        .args(["--version", "--json"])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    no_window(&mut command);
    let output = command.output().ok()?;
    let info: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    info["commit"].as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A player compiled here names none of this computer's folders: the
    /// flags keep what was set and rename the home folder, cargo's
    /// downloads, the engine's source and the build folder, the most
    /// specific last (rustc uses the last that matches), spaces and all.
    #[test]
    fn a_compiled_player_is_told_to_leave_out_this_computers_folders() {
        let home = Path::new("/home/jane doe");
        let cargo = home.join(".cargo");
        let workspace = home.join("Projects/Axcenity Engine");
        let target = workspace.join("target");
        let flags = private_path_flags(
            vec!["-Ctarget-cpu=native".to_owned()],
            &[
                (Some(home), "~"),
                (Some(&cargo), "cargo"),
                (None, "nowhere"),
                (Some(&workspace), "axcenity"),
                (Some(&target), "target"),
            ],
        );
        let flags: Vec<String> = flags.split('\x1f').map(str::to_owned).collect();
        assert_eq!(
            flags,
            [
                "-Ctarget-cpu=native".to_owned(),
                format!("--remap-path-prefix={}=~", home.display()),
                format!("--remap-path-prefix={}=cargo", cargo.display()),
                format!("--remap-path-prefix={}=axcenity", workspace.display()),
                format!("--remap-path-prefix={}=target", target.display()),
            ]
        );
    }

    /// P2.4: a commit to the docs leaves the programs' commit as it was;
    /// one to code moves it.
    #[test]
    fn only_a_commit_to_code_makes_the_player_older() {
        let root =
            std::env::temp_dir().join(format!("axcenity-code-commit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("crates/player")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();
        let git = |args: &[&str]| {
            let done = Command::new("git")
                .current_dir(&root)
                .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
                .args(args)
                .output()
                .expect("git runs");
            assert!(done.status.success(), "{args:?}: {done:?}");
            String::from_utf8(done.stdout).unwrap().trim().to_owned()
        };
        let commit = |message: &str| {
            git(&["add", "-A"]);
            git(&["commit", "-q", "-m", message]);
            git(&["rev-parse", "HEAD"])
        };
        git(&["init", "-q"]);
        fs::write(root.join("crates/player/lib.rs"), "// one").unwrap();
        let code = commit("code");
        assert_eq!(code_commit(&root).as_deref(), Some(code.as_str()));
        fs::write(root.join("docs/guide.md"), "words").unwrap();
        fs::write(root.join("README.md"), "words").unwrap();
        let docs = commit("docs");
        assert_ne!(docs, code);
        assert_eq!(code_commit(&root).as_deref(), Some(code.as_str()));
        fs::write(root.join("crates/player/lib.rs"), "// two").unwrap();
        let newer = commit("more code");
        assert_eq!(code_commit(&root).as_deref(), Some(newer.as_str()));
        assert_eq!(code_commit(&root.join("crates/player/none")), None);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_editor_in_a_source_trees_target_folder_finds_the_tree() {
        let root = std::env::temp_dir().join(format!("axcenity-player-src-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("crates/player")).unwrap();
        fs::write(root.join("Cargo.toml"), "[workspace]").unwrap();
        fs::write(root.join("crates/player/Cargo.toml"), "[package]").unwrap();
        for editor in [
            "target/debug/axcenity-editor",
            "target/release/axcenity-editor",
            "target/relaunch/debug/axcenity-editor",
            "target/x86_64-pc-windows-gnu/release/axcenity-editor.exe",
        ] {
            assert_eq!(
                source_tree(&root.join(editor)),
                Some((root.clone(), root.join("target"))),
                "{editor}"
            );
        }
        assert_eq!(source_tree(&root.join("bin/axcenity-editor")), None);
        // From the source tree every OS's player is compiled, except a
        // Mac's away from a Mac; an installed editor uses what it ships.
        let editor = root.join("target/debug/axcenity-editor");
        for target in [
            ExportTarget::Windows,
            ExportTarget::Linux,
            ExportTarget::MacOS,
        ] {
            let source = player_source(target, &editor);
            if target == ExportTarget::MacOS && ExportTarget::current() != ExportTarget::MacOS {
                assert!(matches!(source, PlayerSource::Unavailable(_)));
            } else {
                assert_eq!(
                    source,
                    PlayerSource::Compiled {
                        workspace: root.clone(),
                        target_dir: root.join("target"),
                    }
                );
            }
        }
        let installed = root.join("opt/axcenity-editor");
        assert!(matches!(
            player_source(ExportTarget::current(), &installed),
            PlayerSource::Unavailable(why) if why.contains("beside the editor")
        ));
        fs::create_dir_all(root.join("opt")).unwrap();
        fs::write(
            root.join("opt")
                .join(ExportTarget::current().program_file(Program::Player)),
            b"player",
        )
        .unwrap();
        assert_eq!(
            player_source(ExportTarget::current(), &installed),
            PlayerSource::Shipped(
                root.join("opt")
                    .join(ExportTarget::current().program_file(Program::Player))
            )
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_cross_target_says_how_to_add_it() {
        let text = explain_failure(
            Program::Player,
            ExportTarget::Windows,
            Some("x86_64-pc-windows-gnu"),
            &["error[E0463]: can't find crate for `std`".to_owned()],
        );
        assert!(
            text.contains("rustup target add x86_64-pc-windows-gnu"),
            "{text}"
        );
        assert!(text.contains("can't find crate"), "{text}");
    }
}
