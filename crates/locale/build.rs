//! Embeds the translation changes in `assets/locales/changes/` (one file a
//! pull request, `docs/editor/translations.md`) beside the catalogs: each
//! is read as part of every language's catalog until
//! `scripts/i18n/strings.py fold` folds it in.

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("set by Cargo"));
    let changes = manifest.join("../../assets/locales/changes");
    // A folder: Cargo looks at every file in it, so an added file counts.
    println!("cargo:rerun-if-changed={}", changes.display());
    let mut files: Vec<PathBuf> = std::fs::read_dir(&changes)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    files.sort();
    let mut out = String::from("&[\n");
    for file in files {
        let file = file.canonicalize().expect("listed just now");
        out.push_str(&format!(
            "    include_str!({:?}),\n",
            file.display().to_string()
        ));
    }
    out.push_str("]\n");
    let target = PathBuf::from(std::env::var("OUT_DIR").expect("set by Cargo")).join("changes.rs");
    std::fs::write(target, out).expect("OUT_DIR is writable");
}
