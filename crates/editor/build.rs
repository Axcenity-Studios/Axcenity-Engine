//! Builds the repository's release files (`releases/`) into the editor, so
//! the Version Explorer (`src/version_explorer.rs`) works offline and on a
//! build that has never been online. Writes `release_files.rs` in OUT_DIR:
//! each file's path relative to `releases/` and its text, for
//! `axcenity_release::History::from_sources`. Reruns only when `releases/`
//! changes.
//!
//! Also builds in the documentation (`documentation/`, the Learn and
//! Documentation pages, `src/start/docs.rs`): `doc_files.rs` lists each
//! Markdown file's path relative to `documentation/` and its text. The
//! generated API pages (`documentation/api/`) are left out: the editor's
//! API Reference shows the same entries.
//!
//! And gives the program's main thread an 8 MiB stack on Windows
//! (`main_thread_stack`).

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let releases = manifest_dir.join("../../releases");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", releases.display());

    let mut files = Vec::new();
    for sub in ["history", "unreleased", "features"] {
        files.extend(toml_files(&releases.join(sub), sub));
    }
    for file in ["issues.toml", "formats.toml"] {
        let path = releases.join(file);
        if path.is_file() {
            files.push((file.to_owned(), path));
        }
    }
    files.sort();

    let mut out = String::from(
        "/// The release files built in: path relative to `releases/`, and text.\n\
         pub const RELEASE_FILES: &[(&str, &str)] = &[\n",
    );
    for (name, path) in &files {
        let path = path.canonicalize().unwrap();
        writeln!(
            out,
            "    ({name:?}, include_str!({:?})),",
            path.display().to_string()
        )
        .unwrap();
    }
    out.push_str("];\n");
    let target = PathBuf::from(env::var("OUT_DIR").unwrap()).join("release_files.rs");
    fs::write(target, out).unwrap();

    write_doc_files(&manifest_dir.join("../../documentation"));
    main_thread_stack();
}

/// The main thread's stack, in bytes: the 8 MiB Linux and macOS give it.
const MAIN_THREAD_STACK: u64 = 8 * 1024 * 1024;

/// Windows gives a program's main thread the stack its executable asks for,
/// 1 MiB unless told otherwise. A debug editor builds its whole state
/// (`EditorApp::new`, several hundred KiB) there and overflows before the
/// window opens, so the linker is told to ask for as much as Linux and
/// macOS give. Only address space is set aside: pages are used as the stack
/// grows into them.
fn main_thread_stack() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:{MAIN_THREAD_STACK}");
    } else {
        // MinGW's linkers (GNU ld and LLVM's lld).
        println!("cargo:rustc-link-arg-bins=-Wl,--stack,{MAIN_THREAD_STACK}");
    }
}

/// Writes `doc_files.rs`: every `.md` and `.png` under `documentation/` but `api/`.
fn write_doc_files(root: &Path) {
    println!("cargo:rerun-if-changed={}", root.display());
    let mut files = Vec::new();
    let mut images = Vec::new();
    collect_doc_assets(root, root, &mut files, &mut images);
    files.sort();
    images.sort();
    let mut out = String::from(
        "/// The documentation built in: path relative to `documentation/`, and text.\n\
         pub const DOC_FILES: &[(&str, &str)] = &[\n",
    );
    for (name, path) in &files {
        let path = path.canonicalize().unwrap();
        writeln!(
            out,
            "    ({name:?}, include_str!({:?})),",
            path.display().to_string()
        )
        .unwrap();
    }
    out.push_str("];\n\n");
    out.push_str(
        "/// The documentation images built in: path relative to `documentation/`, and PNG bytes.\n\
         pub const DOC_IMAGES: &[(&str, &[u8])] = &[\n",
    );
    for (name, path) in &images {
        let path = path.canonicalize().unwrap();
        writeln!(
            out,
            "    ({name:?}, include_bytes!({:?})),",
            path.display().to_string()
        )
        .unwrap();
    }
    out.push_str("];\n");
    let target = PathBuf::from(env::var("OUT_DIR").unwrap()).join("doc_files.rs");
    fs::write(target, out).unwrap();
}

/// The `.md` and `.png` files under `dir`, named relative to `root` with `/`. Cargo
/// only watches a folder's own entries, so each folder is watched too.
fn collect_doc_assets(
    root: &Path,
    dir: &Path,
    files: &mut Vec<(String, PathBuf)>,
    images: &mut Vec<(String, PathBuf)>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for path in entries.filter_map(Result::ok).map(|e| e.path()) {
        let relative = path
            .strip_prefix(root)
            .unwrap()
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        if path.is_dir() {
            if relative != "api" && !relative.starts_with('.') {
                println!("cargo:rerun-if-changed={}", path.display());
                collect_doc_assets(root, &path, files, images);
            }
        } else if path.extension().is_some_and(|e| e == "md") {
            println!("cargo:rerun-if-changed={}", path.display());
            files.push((relative, path));
        } else if path.extension().is_some_and(|e| e == "png") {
            println!("cargo:rerun-if-changed={}", path.display());
            images.push((relative, path));
        }
    }
}

/// The `.toml` files in `dir`, named `<sub>/<file>`.
fn toml_files(dir: &Path, sub: &str) -> Vec<(String, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .map(|p| {
            let name = format!("{sub}/{}", p.file_name().unwrap().to_string_lossy());
            (name, p)
        })
        .collect()
}
