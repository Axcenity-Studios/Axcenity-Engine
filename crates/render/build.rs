//! Fingerprints the renderer's shaders (`src/*.wgsl`) for the disk
//! pipeline cache (`src/pipeline_cache.rs`): a cache written by other
//! shaders is started again rather than kept growing.

// A build script runs on the computer that builds, where std has files.
#![allow(clippy::disallowed_methods)]

use std::fs;
use std::path::Path;

fn main() {
    let folder = Path::new("src");
    println!("cargo:rerun-if-changed=src");
    let mut shaders: Vec<_> = fs::read_dir(folder)
        .expect("render's src folder")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "wgsl"))
        .collect();
    shaders.sort();
    // FNV-1a, 64-bit: stable across Rust versions, unlike `DefaultHasher`.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for path in shaders {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = fs::read(&path).expect("a readable shader");
        for byte in name.bytes().chain(text) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    println!("cargo:rustc-env=AXCENITY_SHADER_HASH={hash:016x}");
}
