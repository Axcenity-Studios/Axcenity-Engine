//! The asset resolver USD files are opened with: openusd's own, refusing
//! what a file someone else made must not open (SH-003). A layer's
//! references, payloads and sublayers name other files; openusd's default
//! resolver opens any of them, so a downloaded `.usda` could name a
//! network share (`\\server\share\x.usda`, which on Windows signs in to
//! that computer with the person's account), a device (`/dev/zero`, read
//! without end) or a pipe (which never answers). Those are refused; plain
//! files anywhere are opened as before, since asset libraries reference
//! layers in sibling folders. Texture files are confined further, to the
//! model's folders (`textures.rs`).

use std::borrow::Cow;
use std::io;
use std::path::Path;
use std::time::SystemTime;

use openusd::ar::{Asset, AssetInfo, DefaultResolver, ResolvedPath, Resolver};

pub(crate) struct Confined(DefaultResolver);

impl Confined {
    pub(crate) fn new() -> Self {
        Self(DefaultResolver::new())
    }
}

/// The file a path is in: the outer package of `pkg.usdz[inner]`, or the
/// path itself.
fn outer(path: &str) -> &str {
    path.split('[').next().unwrap_or(path).trim()
}

/// A network or device path, decided from its spelling alone so nothing is
/// contacted: `\\server\share`, `//server/share`, `\\.\device`,
/// `\\?\UNC\server`. `\\?\C:\…` (what Windows gives for a canonical local
/// path) is local.
pub(crate) fn is_remote(path: &str) -> bool {
    let path = outer(path).replace('/', "\\");
    if let Some(rest) = path.strip_prefix("\\\\?\\") {
        let rest = rest.as_bytes();
        return !(rest.len() >= 2 && rest[0].is_ascii_alphabetic() && rest[1] == b':');
    }
    path.starts_with("\\\\")
}

/// True if the file `resolved` is in is a plain file (not a device, pipe
/// or folder) on this computer.
fn plain_file(resolved: &ResolvedPath) -> bool {
    let path = outer(resolved.to_str().unwrap_or_default());
    !is_remote(path) && std::fs::metadata(Path::new(path)).is_ok_and(|meta| meta.is_file())
}

impl Resolver for Confined {
    fn create_identifier(&self, asset_path: &str, anchor: Option<&ResolvedPath>) -> String {
        if is_remote(asset_path) {
            // As written, without asking the filesystem: `resolve` refuses it.
            return asset_path.to_owned();
        }
        self.0.create_identifier(asset_path, anchor)
    }

    fn resolve(&self, asset_path: &str) -> Option<ResolvedPath> {
        if is_remote(asset_path) {
            return None;
        }
        self.0.resolve(asset_path).filter(plain_file)
    }

    fn resolve_for_new_asset(&self, _asset_path: &str) -> Option<ResolvedPath> {
        // Converting only reads.
        None
    }

    fn open_asset(&self, resolved_path: &ResolvedPath) -> io::Result<Box<dyn Asset>> {
        if !plain_file(resolved_path) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("{resolved_path} isn't a file on this computer"),
            ));
        }
        self.0.open_asset(resolved_path)
    }

    fn get_extension<'a>(&self, asset_path: &'a str) -> &'a str {
        self.0.get_extension(asset_path)
    }

    fn is_context_dependent_path(&self, asset_path: &str) -> bool {
        self.0.is_context_dependent_path(asset_path)
    }

    fn in_memory_identifier<'a>(&self, asset_path: &'a str) -> Cow<'a, str> {
        self.0.in_memory_identifier(asset_path)
    }

    fn get_asset_info(&self, asset_path: &str, resolved_path: &ResolvedPath) -> AssetInfo {
        self.0.get_asset_info(asset_path, resolved_path)
    }

    fn get_modification_timestamp(
        &self,
        asset_path: &str,
        resolved_path: &ResolvedPath,
    ) -> Option<SystemTime> {
        if !plain_file(resolved_path) {
            return None;
        }
        self.0.get_modification_timestamp(asset_path, resolved_path)
    }

    fn identity(&self) -> String {
        format!("axcenity-confined:{}", self.0.identity())
    }

    fn cache_id(&self) -> Option<u64> {
        self.0.cache_id()
    }
}
