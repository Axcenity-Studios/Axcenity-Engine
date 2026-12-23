//! Asset files that are byte-for-byte the same (roadmap R12): the same
//! texture or model imported twice under different names. Asset Check
//! lists each extra copy, and Merge points everything at one copy and
//! deletes the other (`asset_refs::plan_merge`). Nothing here writes.

use axcenity_platform::fs;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hasher};
use std::io::{self, Read};
use std::path::Path;

use crate::terrain_files::TERRAIN_FOLDER;
use axcenity_assets::{AUDIO_EXTENSIONS, TEXTURE_EXTENSIONS};

use crate::validate::files_under;

/// Whether `file` is a texture, a self-contained model or a sound.
fn heavy(file: &str) -> bool {
    let Some((_, extension)) = file.rsplit_once('.') else {
        return false;
    };
    let extension = extension.to_ascii_lowercase();
    ["glb", "fbx"].contains(&extension.as_str())
        || TEXTURE_EXTENSIONS.contains(&extension.as_str())
        || AUDIO_EXTENSIONS.contains(&extension.as_str())
}

/// Files of the same content: the copy to keep first (the shortest path,
/// then the first by name), then the others, and the size of one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Duplicates {
    pub keep: String,
    pub copies: Vec<String>,
    pub bytes: u64,
}

/// Every set of identical textures, models (`.glb`, `.fbx`; not `.gltf`,
/// which names files beside it) and sounds under `assets/`, biggest
/// first: the files a project can carry twice by importing the same thing
/// again. Left out: Terrains' data folders (each Terrain owns its own),
/// small JSON assets (clips, materials: Keep Both makes copies of those on
/// purpose) and empty files (the stand-ins a cooked-only build leaves).
pub fn find_duplicates(folder: &Path) -> Vec<Duplicates> {
    let terrain = format!("{TERRAIN_FOLDER}/");
    let mut by_size: HashMap<u64, Vec<String>> = HashMap::new();
    for file in files_under(folder, "assets") {
        if !heavy(&file) || file.starts_with(&terrain) {
            continue;
        }
        let Ok(meta) = fs::metadata(folder.join(&file)) else {
            continue;
        };
        if meta.is_file() && meta.len() > 0 {
            by_size.entry(meta.len()).or_default().push(file);
        }
    }
    let mut found = Vec::new();
    for (bytes, files) in by_size {
        if files.len() < 2 {
            continue;
        }
        // Same size: hash each as it streams by, then compare the files
        // whose hashes match, a chunk at a time, so a hash collision can't
        // make two different files one. Only a chunk of each file is in
        // memory at once, however many big files share a size (EA04-02).
        let mut by_hash: HashMap<u64, Vec<String>> = HashMap::new();
        for file in files {
            if let Ok(hash) = stream_hash(&folder.join(&file)) {
                by_hash.entry(hash).or_default().push(file);
            }
        }
        let mut groups: Vec<Vec<String>> = Vec::new();
        for (_, files) in by_hash {
            if files.len() < 2 {
                continue;
            }
            let mut classes: Vec<Vec<String>> = Vec::new();
            for file in files {
                let class = classes.iter_mut().find(|class| {
                    same_bytes(&folder.join(&class[0]), &folder.join(&file)).unwrap_or(false)
                });
                match class {
                    Some(class) => class.push(file),
                    None => classes.push(vec![file]),
                }
            }
            groups.extend(classes);
        }
        for mut same in groups {
            if same.len() < 2 {
                continue;
            }
            same.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
            let keep = same.remove(0);
            found.push(Duplicates {
                keep,
                copies: same,
                bytes,
            });
        }
    }
    found.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.keep.cmp(&b.keep)));
    found
}

/// How much of a file is read at once.
const CHUNK: usize = 64 * 1024;

/// A hash of the file at `path`, read a chunk at a time.
fn stream_hash(path: &Path) -> io::Result<u64> {
    let mut file = fs::File::open(path)?;
    let mut buffer = vec![0u8; CHUNK];
    let mut hasher = DefaultHasher::new();
    loop {
        let read = fill(&mut file, &mut buffer)?;
        if read == 0 {
            return Ok(hasher.finish());
        }
        hasher.write(&buffer[..read]);
    }
}

/// Whether the files at `a` and `b` hold the same bytes, compared a chunk
/// at a time.
fn same_bytes(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut a, mut b) = (fs::File::open(a)?, fs::File::open(b)?);
    let (mut left, mut right) = (vec![0u8; CHUNK], vec![0u8; CHUNK]);
    loop {
        let (read_a, read_b) = (fill(&mut a, &mut left)?, fill(&mut b, &mut right)?);
        if left[..read_a] != right[..read_b] {
            return Ok(false);
        }
        if read_a == 0 {
            return Ok(true);
        }
    }
}

/// Reads into `buffer` until it's full or the file ends; how much it read.
fn fill(file: &mut impl Read, buffer: &mut [u8]) -> io::Result<usize> {
    let mut read = 0;
    while read < buffer.len() {
        match file.read(&mut buffer[read..]) {
            Ok(0) => break,
            Ok(n) => read += n,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
            Err(err) => return Err(err),
        }
    }
    Ok(read)
}
