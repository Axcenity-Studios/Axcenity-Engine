//! What a project plugin is, as a fingerprint for trusting it (REM-P0-05,
//! EA06-10). A plugin that came with a project runs only after the person
//! trusts it on their computer; the editor keeps the fingerprint they
//! trusted, and a plugin whose files changed since is asked about again.

use std::io;
use std::path::Path;

use sha2::{Digest, Sha256};

/// A SHA-256 over every file in the plugin's `folder` (its relative path,
/// size and bytes, in path order), as lowercase hex. Folders are followed;
/// symbolic links are left out, as nothing loads code through them.
pub fn content_hash(folder: &Path) -> io::Result<String> {
    let mut files = Vec::new();
    collect(folder, folder, &mut files)?;
    files.sort();
    let mut hash = Sha256::new();
    for relative in &files {
        let bytes = std::fs::read(folder.join(relative))?;
        hash.update(relative.as_bytes());
        hash.update([0]);
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(&bytes);
    }
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn collect(root: &Path, folder: &Path, files: &mut Vec<String>) -> io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_dir() {
            collect(root, &path, files)?;
        } else if kind.is_file()
            && let Ok(relative) = path.strip_prefix(root)
        {
            files.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_changes_with_any_file_and_only_then() {
        let folder =
            std::env::temp_dir().join(format!("axcenity-plugin-trust-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("lib")).unwrap();
        std::fs::write(folder.join("plugin.json"), r#"{"name":"A","version":"1"}"#).unwrap();
        std::fs::write(folder.join("init.lua"), "print('a')").unwrap();
        std::fs::write(folder.join("lib/util.lua"), "return 1").unwrap();
        let first = content_hash(&folder).unwrap();
        assert_eq!(first.len(), 64);
        assert_eq!(content_hash(&folder).unwrap(), first);

        std::fs::write(folder.join("lib/util.lua"), "return 2").unwrap();
        let changed = content_hash(&folder).unwrap();
        assert_ne!(changed, first);
        std::fs::write(folder.join("lib/util.lua"), "return 1").unwrap();
        assert_eq!(content_hash(&folder).unwrap(), first);

        std::fs::write(
            folder.join("plugin.json"),
            r#"{"name":"A","version":"1","permissions":["files"]}"#,
        )
        .unwrap();
        assert_ne!(content_hash(&folder).unwrap(), first);
        std::fs::write(folder.join("plugin.json"), r#"{"name":"A","version":"1"}"#).unwrap();
        // A new file counts too, even one that's never loaded yet.
        std::fs::write(folder.join("extra.lua"), "").unwrap();
        assert_ne!(content_hash(&folder).unwrap(), first);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
