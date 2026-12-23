//! Built-in files a web page fetches after the engine has started, instead
//! of carrying them in the engine's download (browser plan W4).
//!
//! On desktop and phones a built-in file (a font, a photographed surface)
//! is in the program, as `include_bytes!` puts it there. In a web page the
//! bigger ones are files beside the engine (`engine/<path>`), which the
//! page fetches while the game starts and hands over with [`arrive`]; until
//! then the game draws without them (a part shows its plain colour, text
//! its default font). [`embedded!`](crate::embedded) names one either way,
//! and [`Embedded::bytes`] reads it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

/// A built-in file, by its path under the repository's `assets/`.
#[derive(Clone, Copy, Debug)]
pub enum Embedded {
    /// In the program.
    Here(&'static [u8], &'static str),
    /// Fetched by the page after the engine starts.
    Fetched(&'static str),
}

impl Embedded {
    /// The file's bytes: always for one in the program, once it has arrived
    /// for one the page fetches.
    pub fn bytes(&self) -> Option<&'static [u8]> {
        match *self {
            Embedded::Here(bytes, _) => Some(bytes),
            Embedded::Fetched(path) => arrived(path),
        }
    }

    /// Its path under `assets/`, which is also its path under a web build's
    /// `engine/` folder.
    pub fn path(&self) -> &'static str {
        match *self {
            Embedded::Here(_, path) | Embedded::Fetched(path) => path,
        }
    }
}

/// A built-in file under the repository's `assets/`: in the program, or in
/// a web page fetched after the engine starts ([`Embedded`]). The path is a
/// string literal (or `concat!` of them), such as `"fonts/Inter-Bold.ttf"`; the calling crate must
/// be a folder of `crates/`.
#[cfg(not(target_arch = "wasm32"))]
#[macro_export]
macro_rules! embedded {
    ($path:expr) => {
        $crate::streamed::Embedded::Here(
            include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/", $path)),
            $path,
        )
    };
}

/// A built-in file under the repository's `assets/`, fetched by the web
/// page after the engine starts ([`Embedded`]).
#[cfg(target_arch = "wasm32")]
#[macro_export]
macro_rules! embedded {
    ($path:expr) => {
        $crate::streamed::Embedded::Fetched($path)
    };
}

static ARRIVED: Mutex<Option<HashMap<String, &'static [u8]>>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn files() -> MutexGuard<'static, Option<HashMap<String, &'static [u8]>>> {
    ARRIVED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The page fetched the built-in file at `path`. It stays for the life of
/// the page, as a file in the program does.
pub fn arrive(path: &str, bytes: Vec<u8>) {
    let bytes: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    files()
        .get_or_insert_with(HashMap::new)
        .insert(path.to_owned(), bytes);
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

fn arrived(path: &str) -> Option<&'static [u8]> {
    files().as_ref()?.get(path).copied()
}

/// Goes up by one each time a file arrives, so what was made without one
/// can be made again.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fetched_file_reads_once_it_has_arrived() {
        let file = Embedded::Fetched("tests/arrives-later.bin");
        assert_eq!(file.bytes(), None);
        let before = generation();
        arrive("tests/arrives-later.bin", vec![1, 2, 3]);
        assert_eq!(file.bytes(), Some(&[1u8, 2, 3][..]));
        assert!(generation() > before);
        assert_eq!(file.path(), "tests/arrives-later.bin");
        let here = Embedded::Here(b"abc", "tests/here.bin");
        assert_eq!(here.bytes(), Some(&b"abc"[..]));
    }
}
