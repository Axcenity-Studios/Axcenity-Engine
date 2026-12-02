//! AXCENITY PATCH: DXC's output kept on disk between launches.
//!
//! wgpu keeps compiled DirectX 12 shaders only in memory, so every launch
//! runs naga and DXC again for every shader: about 10 s on 8 threads on a
//! Radeon 610M, 0.9 s on an RX 9070 XT (Axcenity's
//! `docs/research/cross-platform-expansion/windows-checks.md`). DXIL doesn't
//! depend on the card, so a file per shader, named by a hash of everything
//! that decides it and holding that key in full, lets later launches skip
//! the compiler. A file that doesn't match its key exactly is ignored.
//! Nothing is kept until the host names a folder
//! ([`set_shader_cache_folder`]).

use std::path::{Path, PathBuf};
use std::string::String;
use std::sync::OnceLock;
use std::vec::Vec;

static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// Keeps DXC's output in `folder` from now on (made when first written).
/// Returns false if a folder was already set, which stays.
pub fn set_shader_cache_folder(folder: PathBuf) -> bool {
    FOLDER.set(folder).is_ok()
}

/// What starts every file, and changes when its layout does.
const MAGIC: &[u8; 8] = b"AXDXIL01";

/// Everything that decides a shader's DXIL: this wgpu-hal (and so the DXC
/// it links), the compile switches, the stage, shader model, entry point
/// and the HLSL naga wrote.
pub(super) fn key(
    switches: &str,
    stage: &str,
    shader_model: &str,
    entry_point: &str,
    source: &str,
) -> Option<Vec<u8>> {
    FOLDER.get()?;
    let mut key = String::new();
    for part in [
        env!("CARGO_PKG_VERSION"),
        switches,
        stage,
        shader_model,
        entry_point,
        source,
    ] {
        key.push_str(part);
        key.push('\0');
    }
    Some(key.into_bytes())
}

/// The DXIL kept for `key`, if a file holds exactly that key.
pub(super) fn load(key: &[u8]) -> Option<Vec<u8>> {
    let bytes = std::fs::read(file_for(key)?).ok()?;
    let rest = bytes.strip_prefix(MAGIC.as_slice())?;
    let (kept_key, rest) = take_sized(rest)?;
    let (dxil, rest) = take_sized(rest)?;
    (kept_key == key && rest.is_empty() && !dxil.is_empty()).then(|| dxil.to_vec())
}

/// Keeps `dxil` for `key`. Written to a file of its own first and renamed
/// into place, so a reader never sees half a file; failures are ignored
/// (the shader is compiled again next time).
pub(super) fn store(key: &[u8], dxil: &[u8]) {
    let Some(path) = file_for(key) else {
        return;
    };
    let Some(folder) = path.parent() else {
        return;
    };
    if std::fs::create_dir_all(folder).is_err() {
        return;
    }
    let mut bytes = Vec::with_capacity(MAGIC.len() + 16 + key.len() + dxil.len());
    bytes.extend_from_slice(MAGIC);
    for part in [key, dxil] {
        bytes.extend_from_slice(&(part.len() as u64).to_le_bytes());
        bytes.extend_from_slice(part);
    }
    let writing = path.with_extension(std::format!(
        "{}.{:?}.part",
        std::process::id(),
        std::thread::current().id()
    ));
    if std::fs::write(&writing, &bytes).is_err() || std::fs::rename(&writing, &path).is_err() {
        let _ = std::fs::remove_file(&writing);
    }
}

fn file_for(key: &[u8]) -> Option<PathBuf> {
    Some(folder()?.join(std::format!("{:016x}.dxil", fnv1a(key))))
}

fn folder() -> Option<&'static Path> {
    FOLDER.get().map(PathBuf::as_path)
}

/// A length (8 bytes, little-endian) and that many bytes.
fn take_sized(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (length, rest) = bytes.split_first_chunk::<8>()?;
    let length = usize::try_from(u64::from_le_bytes(*length)).ok()?;
    (rest.len() >= length).then(|| rest.split_at(length))
}

/// FNV-1a, 64 bits: names the file; the key inside decides a match.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}
