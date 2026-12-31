//! Asset libraries: Git repositories of assets that every project can use,
//! such as a studio's building pieces (Settings ▸ Asset libraries,
//! `docs/editor/assets.md`).
//!
//! A library is laid out like a project, everything under `assets/`
//! (`assets/models/fixtures/porch/Bench.glb`,
//! `assets/prefabs/fixtures/porch/Bench.prefab.json`), so it works like the
//! global assets (`global_assets.rs`): the Assets panel lists its assets
//! in a section of their own, and using one copies it, with the files it
//! needs, into the project at the same path. Projects stay self-contained:
//! built games, shared projects and Collaborate sessions carry the copies,
//! and the player never reads a library.
//!
//! Each library is a copy of the repository's newest commit (no history)
//! in its own folder under the editor's data folder, made and updated by
//! the installed `git`. A private GitHub repository opens with the
//! editor's GitHub sign-in (Collaborate), else a signed-in GitHub CLI,
//! else whatever sign-in Git itself keeps. The list of libraries
//! (`libraries.json`) holds names and addresses only: an address with a
//! user name or password in it is refused, so no token is ever saved.

use std::path::{Path, PathBuf};

use axcenity_repo::{Git, GitError};
use serde::{Deserialize, Serialize};

/// The list of libraries, in the libraries' folder.
const LIST_FILE: &str = "libraries.json";

/// One library: what it's called here and where it comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Library {
    /// Its folder's name and the Assets panel section's heading.
    pub name: String,
    /// The repository's address, as `git clone` takes it.
    pub address: String,
}

/// Where the libraries are: the editor's data folder, beside its settings.
pub fn default_root() -> Option<PathBuf> {
    eframe::storage_dir(crate::APP_ID).map(|data| data.join("Asset Libraries"))
}

/// The libraries listed in `root` (none if there's no list yet).
pub fn load(root: &Path) -> Vec<Library> {
    std::fs::read_to_string(root.join(LIST_FILE))
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<Library>>(&text).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|library| folder_name_ok(&library.name) && check_address(&library.address).is_ok())
        .collect()
}

/// Writes the list of `libraries` to `root`.
pub fn save(root: &Path, libraries: &[Library]) -> Result<(), String> {
    std::fs::create_dir_all(root)
        .map_err(|err| format!("could not make the asset libraries' folder: {err}"))?;
    let text = serde_json::to_string_pretty(libraries).map_err(|err| err.to_string())?;
    std::fs::write(root.join(LIST_FILE), text)
        .map_err(|err| format!("could not save the list of asset libraries: {err}"))
}

/// The folder `library`'s files are in.
pub fn folder(root: &Path, library: &Library) -> PathBuf {
    root.join(&library.name)
}

/// The libraries in `root` that have been downloaded, each with its
/// folder: what the Assets panel lists.
pub fn downloaded(root: &Path) -> Vec<(Library, PathBuf)> {
    load(root)
        .into_iter()
        .map(|library| {
            let folder = folder(root, &library);
            (library, folder)
        })
        .filter(|(_, folder)| folder.join("assets").is_dir())
        .collect()
}

/// Where the engine keeps its own library of starter furniture, under
/// the engine's `assets` folder. It's laid out like the downloaded ones (its
/// files under its own `assets/`, such as
/// `assets/models/furniture/kitchen/Sink.glb`), so its pieces are copied
/// into a project at those paths when they're used.
pub const STARTER_FURNITURE_FOLDER: &str = "assets/furniture-library";

/// The engine's starter furniture library: looked for in the engine source
/// the program was built from, then in the working folder, then beside
/// the program and in each folder above it (an installed engine keeps its
/// `assets` next to the program). `None` when there's none, or nothing in it.
pub fn starter_furniture() -> Option<PathBuf> {
    let mut roots = Vec::new();
    // `CARGO_MANIFEST_DIR` is `<workspace>/crates/editor` at build time.
    if let Some(workspace) = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2)
        && workspace.join("crates/editor/Cargo.toml").is_file()
    {
        roots.push(workspace.to_path_buf());
    }
    if let Ok(folder) = std::env::current_dir() {
        roots.push(folder);
    }
    if let Ok(program) = std::env::current_exe() {
        roots.extend(program.ancestors().skip(1).map(Path::to_path_buf));
    }
    roots
        .into_iter()
        .map(|root| root.join(STARTER_FURNITURE_FOLDER))
        .find(|folder| folder.join("assets").is_dir())
}

/// `text` as an address `git clone` takes, or why it can't be used.
/// `owner/name` means that repository on GitHub. An address carrying a
/// user name or password (`https://name:token@host/…`) is refused: the
/// list would keep it in a plain file.
pub fn check_address(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Paste the repository's address.".to_owned());
    }
    if text.starts_with('-') || text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("That isn't a repository address.".to_owned());
    }
    if let Some((scheme, rest)) = text.split_once("://") {
        let host = rest.split('/').next().unwrap_or_default();
        match scheme.to_ascii_lowercase().as_str() {
            "https" | "http" if host.contains('@') => Err(
                "This address has a user name or password in it. Paste it without them: \
                 a private GitHub repository opens with your GitHub sign-in."
                    .to_owned(),
            ),
            "ssh"
                if host
                    .split_once('@')
                    .is_some_and(|(user, _)| user.contains(':')) =>
            {
                Err("This address has a password in it. Paste it without one.".to_owned())
            }
            "https" | "http" | "ssh" | "git" | "file" if !rest.is_empty() => Ok(text.to_owned()),
            _ => Err("Use an https:// (or ssh://) address.".to_owned()),
        }
    } else if let Some((user_host, path)) = text.split_once(':')
        && user_host.contains('@')
        && !path.is_empty()
    {
        // `git@github.com:owner/name.git`.
        Ok(text.to_owned())
    } else if let Some((owner, name)) = axcenity_repo::github::parse_repo_ref(text) {
        Ok(axcenity_repo::github::clone_url(&owner, &name))
    } else {
        Err("Paste the address as GitHub shows it under Code, such as \
             https://github.com/owner/name, or just owner/name."
            .to_owned())
    }
}

/// A name for the library at `address`: its repository's name, with a
/// number after it if one of `taken` has it.
pub fn name_for(address: &str, taken: &[Library]) -> String {
    let last = address
        .trim_end_matches('/')
        .rsplit(['/', ':'])
        .next()
        .unwrap_or_default();
    let last = last.strip_suffix(".git").unwrap_or(last);
    let mut base: String = last
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | ' ') {
                c
            } else {
                '-'
            }
        })
        .collect();
    base = base.trim_matches(['-', ' ']).to_owned();
    if base.is_empty() {
        base = "Library".to_owned();
    }
    let free = |name: &str| !taken.iter().any(|t| t.name.eq_ignore_ascii_case(name));
    if free(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|name| free(name))
        .unwrap_or(base)
}

/// True for a name that's one plain folder, not a path.
fn folder_name_ok(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', ':']) && name != ".."
}

/// `git` for `address`: with the editor's GitHub token (else the GitHub
/// CLI's) for a GitHub address, so a private repository opens; for any
/// other host, Git's own sign-in. `token` is asked for only when needed.
pub fn git_for(address: &str, token: impl FnOnce() -> Option<axcenity_repo::Secret>) -> Git {
    let git = Git::system();
    if !is_github(address) {
        return git;
    }
    match token().or_else(axcenity_repo::credentials::github_cli_token) {
        Some(token) => git.with_token(Some(token)),
        None => git,
    }
}

fn is_github(address: &str) -> bool {
    let lower = address.to_ascii_lowercase();
    lower.starts_with("https://github.com/") || lower.starts_with("git@github.com:")
}

/// Downloads `address` as a new library in `root`, adds it to the list
/// and returns it. The copy is made in a hidden folder and moved into
/// place only once it's complete, so a failed download leaves nothing.
pub fn add(git: &Git, root: &Path, address: &str) -> Result<Library, String> {
    let address = check_address(address)?;
    let mut list = load(root);
    if list.iter().any(|library| library.address == address) {
        return Err("That library is already added.".to_owned());
    }
    let library = Library {
        name: name_for(&address, &list),
        address,
    };
    std::fs::create_dir_all(root)
        .map_err(|err| format!("could not make the asset libraries' folder: {err}"))?;
    let target = folder(root, &library);
    let partial = root.join(format!(".downloading-{}", library.name));
    let _ = std::fs::remove_dir_all(&partial);
    if let Err(err) = git.clone_latest(&library.address, &partial) {
        let _ = std::fs::remove_dir_all(&partial);
        return Err(explain(&err));
    }
    if !partial.join("assets").is_dir() {
        let _ = std::fs::remove_dir_all(&partial);
        return Err(
            "That repository has no assets folder, so there's nothing to list. \
                    An asset library is laid out like a project: its models in \
                    assets/models, its prefabs in assets/prefabs."
                .to_owned(),
        );
    }
    let _ = std::fs::remove_dir_all(&target);
    std::fs::rename(&partial, &target)
        .map_err(|err| format!("could not keep the download: {err}"))?;
    list.push(library.clone());
    save(root, &list)?;
    Ok(library)
}

/// Gets the newest version of `library`. Projects keep the copies they
/// have; [`refresh_project`] brings them up to date.
pub fn update(git: &Git, root: &Path, library: &Library) -> Result<(), String> {
    git.update_latest(&folder(root, library))
        .map_err(|err| explain(&err))
}

/// Takes `library` out of the list and deletes its download. Projects that
/// used its assets keep their copies.
pub fn remove(root: &Path, library: &Library) -> Result<(), String> {
    let list: Vec<Library> = load(root)
        .into_iter()
        .filter(|l| l.name != library.name)
        .collect();
    save(root, &list)?;
    let folder = folder(root, library);
    if folder.exists() {
        std::fs::remove_dir_all(&folder)
            .map_err(|err| format!("could not delete the library's files: {err}"))?;
    }
    Ok(())
}

/// The commit a library is at and when it was made (seconds since 1970),
/// for its row in Settings.
pub fn version(folder: &Path) -> Option<(String, u64)> {
    let git = Git::system();
    let commit = git.log(folder, "HEAD", 1).ok()?.into_iter().next()?;
    Some((commit.sha.chars().take(7).collect(), commit.time))
}

/// Copies the library's newer version of every file `project` already
/// took from it (same path, different content), so a project picks up a
/// library's update. Returns how many files changed.
pub fn refresh_project(library: &Path, project: &Path) -> Result<usize, String> {
    let mut changed = 0;
    let mut waiting = vec![library.join("assets")];
    while let Some(dir) = waiting.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if path.is_dir() {
                waiting.push(path);
                continue;
            }
            let Ok(inside) = path.strip_prefix(library) else {
                continue;
            };
            let mine = project.join(inside);
            if !mine.is_file() || same_content(&path, &mine) {
                continue;
            }
            std::fs::copy(&path, &mine)
                .map_err(|err| format!("could not copy `{}`: {err}", inside.display()))?;
            changed += 1;
        }
    }
    Ok(changed)
}

fn same_content(a: &Path, b: &Path) -> bool {
    let size = |path: &Path| std::fs::metadata(path).map(|m| m.len()).ok();
    size(a) == size(b) && std::fs::read(a).ok() == std::fs::read(b).ok()
}

/// A Git failure in words for the person, with what to do about it.
fn explain(err: &GitError) -> String {
    match err {
        GitError::Auth(_) => "The repository refused access, or there's none at that address. \
             For a private GitHub repository, sign in with GitHub first (Collaborate › Sign in \
             with GitHub), or sign in to Git on this computer."
            .to_owned(),
        GitError::Network(_) => {
            "Couldn't reach the repository. Check the internet connection and try again.".to_owned()
        }
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("axcenity-libraries-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn run(dir: &Path, args: &[&str]) {
        let status = std::process::Command::new("git")
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args([
                "-c",
                "init.defaultBranch=main",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(status.status.success(), "git {args:?}: {status:?}");
    }

    fn write(dir: &Path, path: &str, text: &str) {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A repository with one model in it, and its `file://` address.
    fn source(name: &str) -> (PathBuf, String) {
        let repo = temp(name).join("Building-Pieces");
        std::fs::create_dir_all(&repo).unwrap();
        run(&repo, &["init", "--quiet"]);
        write(&repo, "assets/models/fixtures/porch/Bench.glb", "bench");
        write(&repo, "README.md", "not listed");
        run(&repo, &["add", "--all"]);
        run(&repo, &["commit", "--quiet", "-m", "first"]);
        let address = format!("file://{}", repo.to_string_lossy().replace('\\', "/"));
        (repo, address)
    }

    #[test]
    fn addresses_with_a_password_in_them_are_refused() {
        assert_eq!(
            check_address(" owner/name "),
            Ok("https://github.com/owner/name.git".to_owned())
        );
        assert!(check_address("https://github.com/owner/name").is_ok());
        assert!(check_address("git@github.com:owner/name.git").is_ok());
        assert!(check_address("ssh://git@example.com/name.git").is_ok());
        for bad in [
            "",
            "https://x-access-token:gho_secret@github.com/owner/name.git",
            "https://name@github.com/owner/name.git",
            "ssh://git:secret@example.com/name.git",
            "--upload-pack=evil",
            "ftp://example.com/name",
            "https://github.com/owner/name\nhost=evil",
            "not an address",
        ] {
            assert!(check_address(bad).is_err(), "{bad:?} refused");
        }
    }

    #[test]
    fn names_come_from_the_repository_and_never_repeat() {
        let taken = vec![Library {
            name: "Axcenity-Architectural-Assets".to_owned(),
            address: "a".to_owned(),
        }];
        assert_eq!(
            name_for(
                "https://github.com/o/Axcenity-Architectural-Assets.git",
                &[]
            ),
            "Axcenity-Architectural-Assets"
        );
        assert_eq!(
            name_for("https://gitlab.com/o/axcenity-architectural-assets", &taken),
            "axcenity-architectural-assets 2"
        );
        assert_eq!(name_for("git@host:../..", &[]), "Library");
    }

    #[test]
    fn a_library_downloads_updates_and_refreshes_a_project() {
        let (repo, address) = source("source");
        let root = temp("root");
        let git = Git::system();

        let library = add(&git, &root, &address).unwrap();
        assert_eq!(library.name, "Building-Pieces");
        assert_eq!(load(&root), vec![library.clone()]);
        let folder = folder(&root, &library);
        assert!(
            folder
                .join("assets/models/fixtures/porch/Bench.glb")
                .is_file()
        );
        assert_eq!(downloaded(&root).len(), 1);
        assert!(version(&folder).is_some());
        assert!(add(&git, &root, &address).is_err(), "added once");

        // A project uses the bench; the library then gets a newer one.
        let project = temp("project");
        assert_eq!(
            crate::global_assets::use_in(
                &folder,
                &project,
                "assets/models/fixtures/porch/Bench.glb"
            ),
            Ok(1)
        );
        write(
            &repo,
            "assets/models/fixtures/porch/Bench.glb",
            "better bench",
        );
        write(&repo, "assets/models/fixtures/porch/Swing.glb", "swing");
        run(&repo, &["add", "--all"]);
        run(&repo, &["commit", "--quiet", "-m", "second"]);
        update(&git, &root, &library).unwrap();
        assert!(
            folder
                .join("assets/models/fixtures/porch/Swing.glb")
                .is_file()
        );

        // Only what the project already has is refreshed.
        assert_eq!(refresh_project(&folder, &project), Ok(1));
        let bench = project.join("assets/models/fixtures/porch/Bench.glb");
        assert_eq!(std::fs::read_to_string(bench).unwrap(), "better bench");
        assert!(
            !project
                .join("assets/models/fixtures/porch/Swing.glb")
                .exists()
        );
        assert_eq!(refresh_project(&folder, &project), Ok(0));

        remove(&root, &library).unwrap();
        assert!(load(&root).is_empty());
        assert!(!folder.exists());
    }

    #[test]
    fn a_repository_without_an_assets_folder_is_not_added() {
        let repo = temp("plain").join("Plain");
        std::fs::create_dir_all(&repo).unwrap();
        run(&repo, &["init", "--quiet"]);
        write(&repo, "README.md", "hello");
        run(&repo, &["add", "--all"]);
        run(&repo, &["commit", "--quiet", "-m", "first"]);
        let address = format!("file://{}", repo.to_string_lossy().replace('\\', "/"));
        let root = temp("plain-root");
        let err = add(&Git::system(), &root, &address).unwrap_err();
        assert!(err.contains("no assets folder"), "{err}");
        assert!(load(&root).is_empty());
        assert_eq!(
            std::fs::read_dir(&root).unwrap().count(),
            0,
            "nothing left behind"
        );
    }
}
