//! Cooked textures (roadmap L2): a texture file's mip levels made ahead of
//! time in a GPU block format, so loading it is a file read and an upload.
//!
//! The editor cooks (the `axcenity-cook` crate, which holds the encoder);
//! everything else only reads. A cooked file sits in this computer's
//! `.axcenity/imported/textures/` (see [`cooked_path`]) and remembers the
//! source file it was made from ([`SourceStamp`]), so an edited texture is
//! never shown stale: [`read_cooked`] gives `None` and the source is decoded
//! as before. A cooked [`Image`] decodes its source's pixels only if
//! something on the CPU asks for them ([`Image::rgba`]).
//!
//! A built game may leave a source out (G12, cooked-only games): the file is
//! there but empty, and [`COOKED_ONLY_FILE`] lists it, so its cooked copy
//! counts as current and the CPU's pixels are decoded from the cooked top
//! level instead ([`decode_top_level`]).

use axcenity_platform::fs;
use axcenity_platform::fs::PathExt as _;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, Weak};
use std::time::UNIX_EPOCH;

use crate::model::{Image, ImageOrigin, PixelSource};
use crate::safe_path;

/// Where cooked textures go, inside the project folder. Like the rest of
/// `.axcenity/`, it's this computer's: not exported or backed up.
pub const COOKED_FOLDER: &str = ".axcenity/imported/textures";

/// In a built game, the texture files whose sources were left out (each
/// shipped empty) because their cooked copy stands in for them: one project
/// path a line. Only a game's packer writes it (G12).
pub const COOKED_ONLY_FILE: &str = ".axcenity/imported/cooked-only.txt";

/// The file extension of a cooked texture.
pub const COOKED_EXTENSION: &str = "axtex";

/// "AXTEX", then the format version.
const MAGIC: &[u8; 8] = b"AXTEX\0\0\x01";

/// The GPU block formats a texture is cooked into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CookedFormat {
    /// BC7: 16 bytes for each 4×4 block of RGBA, a quarter of RGBA8. Read
    /// through an sRGB view for colors and a plain one for values, like
    /// RGBA8. Every desktop GPU has it.
    Bc7,
    /// BC5: 16 bytes for each 4×4 block of two channels, red and green,
    /// each kept with twice BC7's care. For normal maps: blue is worked out
    /// from them when drawn (a unit normal's X and Y give its Z).
    Bc5,
}

impl CookedFormat {
    fn code(self) -> u32 {
        match self {
            CookedFormat::Bc7 => 1,
            CookedFormat::Bc5 => 2,
        }
    }

    fn from_code(code: u32) -> Option<CookedFormat> {
        match code {
            1 => Some(CookedFormat::Bc7),
            2 => Some(CookedFormat::Bc5),
            _ => None,
        }
    }

    /// The bytes of a `width`×`height` level: every 4×4 block, a part
    /// block at an edge counting whole.
    pub fn level_bytes(self, width: u32, height: u32) -> usize {
        match self {
            CookedFormat::Bc7 | CookedFormat::Bc5 => {
                width.div_ceil(4) as usize * height.div_ceil(4) as usize * 16
            }
        }
    }
}

/// A texture's mip levels in a block format, largest first, each half the
/// last (at least 1), down to 1×1.
pub struct CookedTexture {
    pub format: CookedFormat,
    pub width: u32,
    pub height: u32,
    pub levels: Vec<Vec<u8>>,
    /// Whether any pixel of the source is see-through (alpha below 255).
    pub has_alpha: bool,
    /// The source's [`sampled_average`], so loading a model can tell a
    /// normal map from a bump map without decoding it.
    pub average: [u8; 4],
}

impl CookedTexture {
    /// The size of mip `level`.
    pub fn level_size(&self, level: usize) -> (u32, u32) {
        ((self.width >> level).max(1), (self.height >> level).max(1))
    }

    /// How many levels a `width`×`height` texture has, down to 1×1.
    pub fn level_count(width: u32, height: u32) -> usize {
        (32 - width.max(height).max(1).leading_zeros()) as usize
    }

    /// Whether the levels are the right number and size for the format.
    fn is_whole(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.levels.len() == Self::level_count(self.width, self.height)
            && self.levels.iter().enumerate().all(|(level, bytes)| {
                let (width, height) = self.level_size(level);
                bytes.len() == self.format.level_bytes(width, height)
            })
    }
}

/// The source file a cooked texture was made from: its length and modified
/// time, which are checked first, and a hash of its bytes, which decides
/// when only the time differs (a copied or unpacked project).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceStamp {
    pub len: u64,
    /// Nanoseconds since 1970, or 0 when the system doesn't say.
    pub modified: u64,
    pub hash: u64,
}

impl SourceStamp {
    /// The stamp of a source file's `bytes`, read at `path`.
    pub fn of(path: &Path, bytes: &[u8]) -> SourceStamp {
        SourceStamp {
            len: bytes.len() as u64,
            modified: fs::metadata(path).map_or(0, |meta| modified_nanos(&meta)),
            hash: content_hash(bytes),
        }
    }
}

pub(crate) fn modified_nanos(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_nanos() as u64)
}

/// A quick 64-bit hash of `bytes`, eight at a time, to tell whether a file
/// changed. Not for anything an attacker picks.
pub fn content_hash(bytes: &[u8]) -> u64 {
    let (words, rest) = bytes.as_chunks::<8>();
    let mut hasher = ContentHasher::new(bytes.len() as u64);
    for word in words {
        hasher.word(u64::from_le_bytes(*word));
    }
    let mut last = [0u8; 8];
    last[..rest.len()].copy_from_slice(rest);
    hasher.word(u64::from_le_bytes(last));
    hasher.finish()
}

/// [`content_hash`] fed a word at a time, for data that isn't one slice
/// of bytes (such as a mesh's corners and triangles).
pub(crate) struct ContentHasher(u64);

impl ContentHasher {
    const K: u64 = 0x9E37_79B9_7F4A_7C15;

    /// Starts a hash of data `len` long.
    pub(crate) fn new(len: u64) -> Self {
        Self(len.wrapping_mul(Self::K))
    }

    pub(crate) fn word(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(23) ^ word).wrapping_mul(Self::K);
    }

    /// Two 32-bit values as one word.
    pub(crate) fn pair(&mut self, low: u32, high: u32) {
        self.word(u64::from(low) | (u64::from(high) << 32));
    }

    pub(crate) fn finish(self) -> u64 {
        // Spread the last words' bits through the whole hash.
        let mut hash = self.0;
        hash ^= hash >> 29;
        hash = hash.wrapping_mul(Self::K);
        hash ^ (hash >> 32)
    }
}

/// `name` with anything but letters, digits, `-`, `_` and `.` made `_`,
/// to start a cached file's name.
pub(crate) fn plain_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Where the cooked copy of the project file `relative` goes: the file's
/// name and a hash of its whole path, so two `Color.png`s in different
/// folders don't meet.
pub fn cooked_path(project: &Path, relative: &str) -> PathBuf {
    project
        .join(COOKED_FOLDER)
        .join(format!("{}.{COOKED_EXTENSION}", cache_stem(relative)))
}

/// How every cached file made from the project file `relative` starts: its
/// name and a hash of its whole path (`Color.png-0123456789abcdef`).
pub(crate) fn cache_stem(relative: &str) -> String {
    let relative = relative.replace('\\', "/");
    let name = relative.rsplit('/').next().unwrap_or_default();
    let name: String = plain_name(name).chars().take(64).collect();
    let hash = content_hash(relative.to_lowercase().as_bytes());
    format!("{name}-{hash:016x}")
}

/// Where the cooked copy of `relative` goes inside the project, with `/`
/// between folders: [`cooked_path`] without the project folder, for
/// putting it in a packed game.
pub fn cooked_relative_path(relative: &str) -> String {
    cooked_path(Path::new(""), relative)
        .to_string_lossy()
        .replace('\\', "/")
}

/// The cooked file's bytes: [`MAGIC`], the stamp, the format, size and
/// facts, each level's length, then the levels. Little-endian.
pub fn encode_cooked(stamp: SourceStamp, texture: &CookedTexture) -> Vec<u8> {
    let data: usize = texture.levels.iter().map(Vec::len).sum();
    let mut out = Vec::with_capacity(64 + texture.levels.len() * 8 + data);
    out.extend_from_slice(MAGIC);
    for value in [stamp.len, stamp.modified, stamp.hash] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    for value in [
        texture.format.code(),
        texture.width,
        texture.height,
        u32::from(texture.has_alpha),
        texture.levels.len() as u32,
    ] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&texture.average);
    for level in &texture.levels {
        out.extend_from_slice(&(level.len() as u64).to_le_bytes());
    }
    for level in &texture.levels {
        out.extend_from_slice(level);
    }
    out
}

/// [`encode_cooked`]'s `bytes` with no level wider or taller than `size`:
/// the largest levels are dropped, so the next one down is the texture
/// (a build profile's texture size cap, P2.3). The stamp stays, so the
/// copy is still current for its source. `None` when it's already small
/// enough or isn't a cooked texture.
pub fn cooked_at_most(bytes: &[u8], size: u32) -> Option<Vec<u8>> {
    let (stamp, mut texture) = decode_cooked(bytes).ok()?;
    let mut dropped = 0;
    while texture.width.max(texture.height) > size.max(1) && texture.levels.len() > 1 {
        texture.levels.remove(0);
        texture.width = (texture.width >> 1).max(1);
        texture.height = (texture.height >> 1).max(1);
        dropped += 1;
    }
    (dropped > 0).then(|| encode_cooked(stamp, &texture))
}

/// A cooked file's start: everything before the levels' bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Header {
    stamp: SourceStamp,
    format: CookedFormat,
    width: u32,
    height: u32,
    has_alpha: bool,
    average: [u8; 4],
    /// Each level's bytes, largest first.
    lengths: Vec<u64>,
}

/// The fixed part of a header, before the levels' lengths.
const HEADER_START: usize = MAGIC.len() + 24 + 20 + 4;

impl Header {
    /// Reads a header from the start of a cooked file, or says why it
    /// isn't one. `more` gives the next bytes of the file.
    fn read(mut more: impl FnMut(usize) -> Result<Vec<u8>, String>) -> Result<Header, String> {
        let start = more(HEADER_START)?;
        if &start[..MAGIC.len()] != MAGIC {
            return Err("it isn't a cooked texture of this version".to_owned());
        }
        let u64_at = |at: usize| u64::from_le_bytes(start[at..at + 8].try_into().expect("8 bytes"));
        let u32_at = |at: usize| u32::from_le_bytes(start[at..at + 4].try_into().expect("4 bytes"));
        let at = MAGIC.len();
        let stamp = SourceStamp {
            len: u64_at(at),
            modified: u64_at(at + 8),
            hash: u64_at(at + 16),
        };
        let at = at + 24;
        let [format, width, height, has_alpha, count] =
            [0, 1, 2, 3, 4].map(|index| u32_at(at + index * 4));
        let average: [u8; 4] = start[at + 20..at + 24].try_into().expect("4 bytes");
        let format = CookedFormat::from_code(format).ok_or("its format isn't known")?;
        if count > 32 {
            return Err("it has too many levels".to_owned());
        }
        let lengths = more(count as usize * 8)?
            .chunks_exact(8)
            .map(|bytes| u64::from_le_bytes(bytes.try_into().expect("8 bytes")))
            .collect();
        Ok(Header {
            stamp,
            format,
            width,
            height,
            has_alpha: has_alpha != 0,
            average,
            lengths,
        })
    }

    /// Whether `other` heads the same levels: everything but the source's
    /// modified time, which a load may restamp (`is_current_at`).
    fn same_levels(&self, other: &Header) -> bool {
        let stamp = SourceStamp {
            modified: other.stamp.modified,
            ..self.stamp
        };
        Header {
            stamp,
            ..self.clone()
        } == *other
    }

    /// Where the levels' bytes start in the file.
    fn data_start(&self) -> u64 {
        (HEADER_START + self.lengths.len() * 8) as u64
    }

    /// The texture its levels from `first` on make, read by `more`.
    fn texture_from(
        &self,
        first: usize,
        mut more: impl FnMut(usize) -> Result<Vec<u8>, String>,
    ) -> Result<CookedTexture, String> {
        let mut levels = Vec::with_capacity(self.lengths.len().saturating_sub(first));
        for &length in self.lengths.iter().skip(first) {
            let length = usize::try_from(length).map_err(|_| "a level is too big")?;
            levels.push(more(length)?);
        }
        let texture = CookedTexture {
            format: self.format,
            width: (self.width >> first).max(1),
            height: (self.height >> first).max(1),
            levels,
            has_alpha: self.has_alpha,
            average: self.average,
        };
        if !texture.is_whole() {
            return Err("its levels don't match its size".to_owned());
        }
        Ok(texture)
    }
}

/// Reads [`encode_cooked`]'s bytes back, or says why they're not a whole
/// cooked texture.
pub fn decode_cooked(bytes: &[u8]) -> Result<(SourceStamp, CookedTexture), String> {
    let mut at = 0;
    let mut more = |count: usize| -> Result<Vec<u8>, String> {
        let part = bytes
            .get(at..at + count)
            .ok_or("the cooked texture is cut short")?;
        at += count;
        Ok(part.to_vec())
    };
    let header = Header::read(&mut more)?;
    let texture = header.texture_from(0, &mut more)?;
    Ok((header.stamp, texture))
}

/// The widest or tallest level of a cooked texture held in memory once
/// loaded: larger levels stay in the cooked file ([`LeftOut`]) until the
/// renderer wants them. `AXCENITY_WHOLE_TEXTURES_IN_MEMORY=1` holds every
/// level, to compare.
pub const HELD_SIZE: u32 = 1024;

/// How many of a `width`×`height` texture's largest levels a load leaves
/// in its file: those wider or taller than [`HELD_SIZE`].
fn levels_to_leave_out(width: u32, height: u32) -> usize {
    static WHOLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *WHOLE.get_or_init(|| std::env::var_os("AXCENITY_WHOLE_TEXTURES_IN_MEMORY").is_some()) {
        return 0;
    }
    let count = CookedTexture::level_count(width, height);
    let larger = (0..count)
        .take_while(|&level| (width >> level).max(height >> level) > HELD_SIZE)
        .count()
        .min(count.saturating_sub(1));
    // The first level held must be whole 4×4 blocks, to start a texture on
    // the GPU (the top level always is: cooking needs it).
    (0..=larger)
        .rev()
        .find(|&level| (width >> level).is_multiple_of(4) && (height >> level).is_multiple_of(4))
        .unwrap_or(0)
}

/// The largest levels of a cooked texture that a load left in its file,
/// and where they are there, so they're read only when wanted.
#[derive(Clone, Debug)]
pub struct LeftOut {
    path: PathBuf,
    header: Header,
}

impl LeftOut {
    /// How many of the largest levels are left in the file.
    pub fn count(&self) -> usize {
        levels_to_leave_out(self.header.width, self.header.height).min(self.header.lengths.len())
    }

    /// The whole texture's width and height (its first level's).
    pub fn full_size(&self) -> (u32, u32) {
        (self.header.width, self.header.height)
    }

    /// The left-out levels from `from` on, largest first, read from the
    /// file (`None` if it's gone or has been cooked again since). Slow:
    /// call it away from the frame.
    pub fn read(&self, from: usize) -> Option<Vec<Vec<u8>>> {
        use std::io::{Read, Seek, SeekFrom};
        let count = self.count();
        if from >= count {
            return Some(Vec::new());
        }
        let mut file = fs::File::open(&self.path).ok()?;
        let mut more = |count: usize| -> Result<Vec<u8>, String> {
            let mut bytes = vec![0; count];
            file.read_exact(&mut bytes)
                .map_err(|error| error.to_string())?;
            Ok(bytes)
        };
        if !Header::read(&mut more).ok()?.same_levels(&self.header) {
            return None;
        }
        let skip: u64 = self.header.lengths[..from].iter().sum();
        file.seek(SeekFrom::Start(self.header.data_start() + skip))
            .ok()?;
        let mut levels = Vec::with_capacity(count - from);
        for &length in &self.header.lengths[from..count] {
            let mut bytes = vec![0; usize::try_from(length).ok()?];
            file.read_exact(&mut bytes).ok()?;
            levels.push(bytes);
        }
        Some(levels)
    }
}

/// Reads the cooked file at `path` for drawing: its stamp, the levels it
/// holds in memory (those no larger than [`HELD_SIZE`]), and where the
/// rest are, if any were left out. Only the bytes held are read.
pub(crate) fn read_held(path: &Path) -> Option<(SourceStamp, CookedTexture, Option<LeftOut>)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = fs::File::open(path).ok()?;
    let mut more = |count: usize| -> Result<Vec<u8>, String> {
        let mut bytes = vec![0; count];
        file.read_exact(&mut bytes)
            .map_err(|error| error.to_string())?;
        Ok(bytes)
    };
    let header = Header::read(&mut more).ok()?;
    let first = levels_to_leave_out(header.width, header.height).min(header.lengths.len());
    let skip: u64 = header.lengths[..first].iter().sum();
    file.seek(SeekFrom::Start(header.data_start() + skip))
        .ok()?;
    let mut more = |count: usize| -> Result<Vec<u8>, String> {
        let mut bytes = vec![0; count];
        file.read_exact(&mut bytes)
            .map_err(|error| error.to_string())?;
        Ok(bytes)
    };
    let texture = header.texture_from(first, &mut more).ok()?;
    let stamp = header.stamp;
    let left_out = (first > 0).then(|| LeftOut {
        path: path.to_owned(),
        header,
    });
    Some((stamp, texture, left_out))
}

/// Writes the cooked copy of `relative` (see [`cooked_path`]). It's written
/// beside and then renamed into place, so a reader never sees half of it.
pub fn write_cooked(
    project: &Path,
    relative: &str,
    stamp: SourceStamp,
    texture: &CookedTexture,
) -> io::Result<()> {
    write_whole(
        &cooked_path(project, relative),
        &encode_cooked(stamp, texture),
    )
}

/// Writes `bytes` to `path` (making its folder) so that a reader finds the
/// old file or the whole new one, never part of it.
pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    // Named for this writer, so two cooking the same file at once (the
    // editor's thread and Build Game) don't write into one file.
    static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let write = WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let partial = path.with_extension(format!(
        "{}-{write}.partial",
        axcenity_platform::process_id()
    ));
    fs::write(&partial, bytes)?;
    fs::rename(&partial, path).inspect_err(|_| {
        let _ = fs::remove_file(&partial);
    })
}

/// The cooked copy of the project file `relative`, if there's one made from
/// the file as it is now. Anything else (none, damaged, or from an older
/// version of the file) is `None`, and the file is decoded instead.
pub fn read_cooked(project: &Path, relative: &str) -> Option<CookedTexture> {
    let path = cooked_path(project, relative);
    let bytes = fs::read(&path).ok()?;
    let (stamp, texture) = decode_cooked(&bytes).ok()?;
    is_current_at(project, relative, stamp, &path).then_some(texture)
}

/// Whether `relative` has a current cooked copy. Only the cooked file's
/// start is read.
pub fn is_cooked(project: &Path, relative: &str) -> bool {
    cooked_format(project, relative).is_some()
}

/// The format of `relative`'s current cooked copy, if it has one. Only the
/// cooked file's start is read.
pub fn cooked_format(project: &Path, relative: &str) -> Option<CookedFormat> {
    cooked_header(project, relative).map(|(format, _, _)| format)
}

/// The format, width and height of `relative`'s current cooked copy, if it
/// has one: its top level may be smaller than the file when its import
/// preset limits the size (R12). Only the cooked file's start is read.
pub fn cooked_header(project: &Path, relative: &str) -> Option<(CookedFormat, u32, u32)> {
    use std::io::Read;
    let mut start = [0u8; MAGIC.len() + 24 + 12];
    let path = cooked_path(project, relative);
    let read = fs::File::open(&path).and_then(|mut file| file.read_exact(&mut start));
    if read.is_err() || &start[..MAGIC.len()] != MAGIC {
        return None;
    }
    let word = |at: usize| {
        let at = MAGIC.len() + at * 8;
        u64::from_le_bytes(start[at..at + 8].try_into().expect("8 bytes"))
    };
    let stamp = SourceStamp {
        len: word(0),
        modified: word(1),
        hash: word(2),
    };
    let int = |at: usize| {
        let at = MAGIC.len() + 24 + at * 4;
        u32::from_le_bytes(start[at..at + 4].try_into().expect("4 bytes"))
    };
    let format = CookedFormat::from_code(int(0))?;
    is_current_at(project, relative, stamp, &path).then_some((format, int(1), int(2)))
}

/// The width and height of the texture file `relative`, read from its
/// header without decoding it.
pub fn texture_file_size(project: &Path, relative: &str) -> Option<(u32, u32)> {
    let path = project.join(safe_path(relative)?);
    image::ImageReader::open(path).ok()?.into_dimensions().ok()
}

/// Deletes `relative`'s cooked copy, if it has one: for a texture whose
/// import preset keeps it uncompressed (R12). True if one was there.
pub fn remove_cooked(project: &Path, relative: &str) -> bool {
    fs::remove_file(cooked_path(project, relative)).is_ok()
}

/// Whether the project file `relative` is still what `stamp` was made from:
/// the same file, or one a built game left out for its cooked copy.
pub(crate) fn is_current(project: &Path, relative: &str, stamp: SourceStamp) -> bool {
    freshness(project, relative, stamp) != Freshness::Stale
}

/// [`is_current`] for the cooked file at `cooked`, which `stamp` was read
/// from. When only the source's modified time changed (a branch switched
/// and back, a sync tool, an unpacked zip), its bytes are read and hashed
/// once, and the cooked file's stamp takes the new time, so the next check
/// doesn't read the source again (EA04-08).
pub(crate) fn is_current_at(
    project: &Path,
    relative: &str,
    stamp: SourceStamp,
    cooked: &Path,
) -> bool {
    match freshness(project, relative, stamp) {
        Freshness::Stale => false,
        Freshness::Current => true,
        Freshness::Rehashed(modified) => {
            // Failing (a read-only folder) only means hashing again next time.
            let _ = restamp(cooked, modified);
            true
        }
    }
}

/// What [`freshness`] found.
#[derive(Debug, PartialEq, Eq)]
enum Freshness {
    Stale,
    Current,
    /// The same bytes under a new modified time, which the stamp should take.
    Rehashed(u64),
}

fn freshness(project: &Path, relative: &str, stamp: SourceStamp) -> Freshness {
    let Some(source) = safe_path(relative).map(|path| project.join(path)) else {
        return Freshness::Stale;
    };
    let Ok(meta) = fs::metadata(&source) else {
        return Freshness::Stale;
    };
    // An emptied file that isn't on the list (or a list that's there but
    // a file put back) is judged as any other.
    if meta.len() == 0 && left_out(project, relative) {
        return Freshness::Current;
    }
    if stamp.len != meta.len() {
        return Freshness::Stale;
    }
    let modified = modified_nanos(&meta);
    if stamp.modified == modified {
        return Freshness::Current;
    }
    #[cfg(test)]
    SOURCE_READS.with(|reads| reads.set(reads.get() + 1));
    if fs::read(&source).is_ok_and(|bytes| content_hash(&bytes) == stamp.hash) {
        Freshness::Rehashed(modified)
    } else {
        Freshness::Stale
    }
}

/// Where the stamp's `modified` word is in every cooked file: each starts
/// with an 8-byte magic, then the stamp's length, modified time and hash
/// (textures, [`encode_cooked`]; embedded-image notes; and the model
/// caches, `model::stamped::Cache::header`).
const MODIFIED_AT: u64 = 8 + 8;

/// Writes `stamp` over the stamp in a cooked file's `bytes` (any of them:
/// see [`MODIFIED_AT`]), for a source the file stays current for although
/// its bytes changed: a built game's model without its embedded images
/// (P2.3), whose cached copies don't hold them. Too short bytes are left
/// alone.
pub fn restamp_cached(bytes: &mut [u8], stamp: SourceStamp) {
    let Some(words) = bytes.get_mut(8..32) else {
        return;
    };
    for (word, value) in words
        .chunks_exact_mut(8)
        .zip([stamp.len, stamp.modified, stamp.hash])
    {
        word.copy_from_slice(&value.to_le_bytes());
    }
}

/// Writes `modified` over the stamp's modified time in the cooked file at
/// `path`, in place: 8 bytes. A reader that meets it half written finds
/// the time different and hashes the source, as before.
fn restamp(path: &Path, modified: u64) -> io::Result<()> {
    use std::io::{Seek, SeekFrom, Write};
    let mut file = fs::OpenOptions::new().write(true).open(path)?;
    file.seek(SeekFrom::Start(MODIFIED_AT))?;
    file.write_all(&modified.to_le_bytes())
}

// How often this thread read a source to hash it, for tests.
#[cfg(test)]
thread_local! {
    pub(crate) static SOURCE_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Whether the built game in `project` left out `relative`'s source for its
/// cooked copy ([`COOKED_ONLY_FILE`]). The list is read once per folder.
fn left_out(project: &Path, relative: &str) -> bool {
    type Lists = Mutex<HashMap<PathBuf, Arc<std::collections::HashSet<String>>>>;
    static LISTS: LazyLock<Lists> = LazyLock::new(Lists::default);
    let list = {
        let mut lists = LISTS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        lists
            .entry(project.to_owned())
            .or_insert_with(|| {
                let text = fs::read_to_string(project.join(COOKED_ONLY_FILE)).unwrap_or_default();
                Arc::new(text.lines().map(str::to_owned).collect())
            })
            .clone()
    };
    list.contains(&relative.replace('\\', "/"))
}

/// The cooked texture's top level as RGBA8 (4 bytes a pixel, rows from the
/// top), decoded from its block format on the CPU, for a texture whose
/// source a built game left out. Close to the source, not equal: BC7 and BC5
/// lose a little. BC5 holds only red and green (a normal map's X and Y), so
/// blue is worked out from them as the renderer does and alpha is opaque.
pub fn decode_top_level(texture: &CookedTexture) -> Option<Vec<u8>> {
    let (width, height) = (texture.width as usize, texture.height as usize);
    let level = texture.levels.first()?;
    let mut pixels = vec![0u32; width * height];
    let decoded = match texture.format {
        CookedFormat::Bc7 => texture2ddecoder::decode_bc7(level, width, height, &mut pixels),
        CookedFormat::Bc5 => texture2ddecoder::decode_bc5(level, width, height, &mut pixels),
    };
    decoded.ok()?;
    let mut rgba = Vec::with_capacity(width * height * 4);
    {
        for &pixel in &pixels {
            // The decoder's pixels are blue, green, red, alpha in memory.
            let [blue, green, red, alpha] = pixel.to_le_bytes();
            match texture.format {
                CookedFormat::Bc7 => rgba.extend_from_slice(&[red, green, blue, alpha]),
                CookedFormat::Bc5 => {
                    let unit = |value: u8| value as f32 / 127.5 - 1.0;
                    let (x, y) = (unit(red), unit(green));
                    let z = (1.0 - x * x - y * y).max(0.0).sqrt();
                    let blue = ((z + 1.0) * 127.5).round() as u8;
                    rgba.extend_from_slice(&[red, green, blue, 255]);
                }
            }
        }
    }
    Some(rgba)
}

/// One BC7 level's `blocks`, `width` by `height` pixels, decoded to RGBA8
/// (4 bytes a pixel, rows from the top) on the CPU, or `None` if they
/// don't hold that many pixels.
pub fn decode_bc7_level(blocks: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let (width, height) = (width.max(1) as usize, height.max(1) as usize);
    let mut pixels = vec![0u32; width * height];
    texture2ddecoder::decode_bc7(blocks, width, height, &mut pixels).ok()?;
    // The decoder's pixels are blue, green, red, alpha in memory.
    Some(
        pixels
            .iter()
            .flat_map(|pixel| {
                let [blue, green, red, alpha] = pixel.to_le_bytes();
                [red, green, blue, alpha]
            })
            .collect(),
    )
}

/// The project file `relative` as a cooked [`Image`], if it has a current
/// cooked copy. Its pixels are decoded from the file only if asked for.
pub(crate) fn cooked_image(project: &Path, relative: &str) -> Option<Image> {
    let path = cooked_path(project, relative);
    let (stamp, texture, left_out) = read_held(&path)?;
    if !is_current_at(project, relative, stamp, &path) {
        return None;
    }
    let source = project.join(safe_path(relative)?);
    let origin = ImageOrigin::File(relative.replace('\\', "/"));
    Some(Image::from_cooked(texture, left_out, PixelSource::File(source)).with_origin(origin))
}

/// A texture embedded in a model as `bytes`, from the cooked copy of the
/// project file `relative` that importing copied those bytes out to, if
/// that copy was made from the same bytes and the file is still there.
pub(crate) fn cooked_embedded_image(project: &Path, relative: &str, bytes: &[u8]) -> Option<Image> {
    let source = project.join(safe_path(relative)?);
    if !source.fs_is_file() {
        return None;
    }
    let (stamp, texture, left_out) = read_held(&cooked_path(project, relative))?;
    let origin = ImageOrigin::CookedEmbedded {
        path: relative.replace('\\', "/"),
        hash: stamp.hash,
    };
    (stamp.len == bytes.len() as u64 && stamp.hash == content_hash(bytes)).then(|| {
        Image::from_cooked(texture, left_out, PixelSource::File(source)).with_origin(origin)
    })
}

/// The cooked copy of the project file `relative`, if it was made from
/// bytes with this `hash` (an embedded texture's, see
/// [`cooked_embedded_image`]) and that file is still there.
pub(crate) fn cooked_embedded_by_hash(project: &Path, relative: &str, hash: u64) -> Option<Image> {
    let source = project.join(safe_path(relative)?);
    if !source.fs_is_file() {
        return None;
    }
    let (stamp, texture, left_out) = read_held(&cooked_path(project, relative))?;
    let origin = ImageOrigin::CookedEmbedded {
        path: relative.replace('\\', "/"),
        hash,
    };
    (stamp.hash == hash).then(|| {
        Image::from_cooked(texture, left_out, PixelSource::File(source)).with_origin(origin)
    })
}

/// The start of the name of every image cooked from inside a model (see
/// [`embedded_cooked_path`]).
pub(crate) const EMBEDDED_PREFIX: &str = "embedded-";

/// Where the cooked copy of an image embedded in a model goes, by the hash
/// of the image's bytes. One copy serves every model in the project that
/// embeds those bytes (packs often embed one texture in many models). A
/// model's note (see [`mark_embedded_cooked`]) lists the copies it uses,
/// and `remove_orphaned_copies` deletes those no note lists.
pub fn embedded_cooked_path(project: &Path, hash: u64) -> PathBuf {
    project
        .join(COOKED_FOLDER)
        .join(format!("{EMBEDDED_PREFIX}{hash:016x}.{COOKED_EXTENSION}"))
}

/// [`embedded_cooked_path`] without the project folder, with `/` between
/// folders, for putting it in a packed game.
pub fn embedded_cooked_relative_path(hash: u64) -> String {
    format!("{COOKED_FOLDER}/{EMBEDDED_PREFIX}{hash:016x}.{COOKED_EXTENSION}")
}

/// Writes the cooked copy of the image `bytes` embedded in a model. It's
/// stamped with the image's own bytes (length and hash), not the model's:
/// the copy stays current whatever else in the model changes.
pub fn write_embedded_cooked(
    project: &Path,
    bytes: &[u8],
    texture: &CookedTexture,
) -> io::Result<()> {
    let stamp = SourceStamp {
        len: bytes.len() as u64,
        modified: 0,
        hash: content_hash(bytes),
    };
    write_whole(
        &embedded_cooked_path(project, stamp.hash),
        &encode_cooked(stamp, texture),
    )
}

/// The format of the cooked copy of the image `bytes` embedded in a model,
/// if it has one. Only the cooked file's start is read.
pub fn embedded_cooked_format(project: &Path, bytes: &[u8]) -> Option<CookedFormat> {
    use std::io::Read;
    let hash = content_hash(bytes);
    let mut start = [0u8; MAGIC.len() + 24 + 4];
    fs::File::open(embedded_cooked_path(project, hash))
        .and_then(|mut file| file.read_exact(&mut start))
        .ok()?;
    let word = |at: usize| {
        let at = MAGIC.len() + at * 8;
        u64::from_le_bytes(start[at..at + 8].try_into().expect("8 bytes"))
    };
    let at = MAGIC.len() + 24;
    let format = u32::from_le_bytes(start[at..at + 4].try_into().expect("4 bytes"));
    (&start[..MAGIC.len()] == MAGIC && word(0) == bytes.len() as u64 && word(2) == hash)
        .then(|| CookedFormat::from_code(format))
        .flatten()
}

/// The image `bytes` embedded in the project model file `model`, from its
/// cooked copy (see [`embedded_cooked_path`]), if there's one made from
/// those bytes. `file` is the name it goes by. Its pixels are decoded from
/// the model only if asked for.
pub(crate) fn cooked_in_model(
    project: &Path,
    model: &str,
    bytes: &[u8],
    file: Option<String>,
) -> Option<Arc<Image>> {
    embedded_cooked_format(project, bytes)?;
    cooked_in_model_by_hash(project, model, content_hash(bytes), file)
}

/// The cooked copy of an image embedded in `model`, made from bytes with
/// this `hash`, if there's one and the model is still there. While it's in
/// use, every model that asks for the same copy gets the same image, so
/// it's read and uploaded once.
pub(crate) fn cooked_in_model_by_hash(
    project: &Path,
    model: &str,
    hash: u64,
    file: Option<String>,
) -> Option<Arc<Image>> {
    let source = project.join(safe_path(model)?);
    if !source.fs_is_file() {
        return None;
    }
    let path = embedded_cooked_path(project, hash);
    shared_cooked(&path, || {
        let (stamp, texture, left_out) = read_held(&path)?;
        (stamp.hash == hash).then(|| {
            let mut image = Image::from_cooked(
                texture,
                left_out,
                PixelSource::InModel {
                    model: source,
                    hash,
                },
            )
            .with_origin(ImageOrigin::InModel { hash });
            image.file = file;
            image
        })
    })
}

/// Cooked images in use, by their cooked file. Weak, so an image goes when
/// the last model using it does.
static SHARED_COOKED: LazyLock<Mutex<HashMap<PathBuf, Weak<Image>>>> =
    LazyLock::new(Default::default);

/// The image cooked into `path` if one is in use, or else `load`'s, kept
/// for the next to ask. Two models loading on different threads may both
/// load it; the first one kept is used by both.
fn shared_cooked(path: &Path, load: impl FnOnce() -> Option<Image>) -> Option<Arc<Image>> {
    let in_use = || -> Option<Arc<Image>> { SHARED_COOKED.lock().ok()?.get(path)?.upgrade() };
    if let Some(image) = in_use() {
        return Some(image);
    }
    let image = Arc::new(load()?);
    let Ok(mut images) = SHARED_COOKED.lock() else {
        return Some(image);
    };
    if let Some(first) = images.get(path).and_then(Weak::upgrade) {
        return Some(first);
    }
    images.retain(|_, image| image.strong_count() > 0);
    images.insert(path.to_owned(), Arc::downgrade(&image));
    Some(image)
}

/// The cooked copies of images embedded in the project model file `model`
/// that its note lists (see [`mark_embedded_cooked`]) and that are there,
/// as project paths with `/` between folders, then the note itself.
pub fn embedded_cooked_files(project: &Path, model: &str) -> Vec<String> {
    let Some(note) = read_note_at(&embedded_note_path(project, model)) else {
        return Vec::new();
    };
    let mut found: Vec<String> = note
        .hashes
        .iter()
        .filter(|&&hash| embedded_cooked_path(project, hash).fs_is_file())
        .map(|&hash| embedded_cooked_relative_path(hash))
        .collect();
    found.sort();
    found.dedup();
    found.push(format!("{COOKED_FOLDER}/{}", embedded_note_name(model)));
    found
}

/// The end of the name of a model's note (see [`mark_embedded_cooked`]).
pub(crate) const EMBEDDED_NOTE_END: &str = "-embedded.done";

fn embedded_note_name(model: &str) -> String {
    format!("{}{EMBEDDED_NOTE_END}", cache_stem(model))
}

/// What a model's note says (see [`mark_embedded_cooked`]).
pub(crate) struct EmbeddedNote {
    /// The model file as it was when noted.
    stamp: SourceStamp,
    /// Whether every embedded image was cooked or can't be.
    complete: bool,
    /// The hashes of the images it embeds that have cooked copies.
    pub(crate) hashes: Vec<u64>,
}

/// What a note says when every image was cooked or can't be. 2 since
/// odd-sized images are cooked too (2026-11-29): a note saying 1 left them
/// RGBA, so its model is looked at once more (its copies are current, so
/// only those images are cooked).
const COMPLETE: u64 = 2;

/// Reads a note written by [`mark_embedded_cooked`] at `path`.
pub(crate) fn read_note_at(path: &Path) -> Option<EmbeddedNote> {
    let bytes = fs::read(path).ok()?;
    let header = MAGIC.len() + 32;
    if bytes.len() < header || &bytes[..MAGIC.len()] != MAGIC {
        return None;
    }
    let words: Vec<u64> = bytes[MAGIC.len()..]
        .chunks_exact(8)
        .map(|word| u64::from_le_bytes(word.try_into().expect("8 bytes")))
        .collect();
    Some(EmbeddedNote {
        stamp: SourceStamp {
            len: words[0],
            modified: words[1],
            hash: words[2],
        },
        complete: words[3] == COMPLETE,
        hashes: words[4..].to_vec(),
    })
}

fn embedded_note_path(project: &Path, model: &str) -> PathBuf {
    project.join(COOKED_FOLDER).join(embedded_note_name(model))
}

/// Notes which cooked copies the images embedded in the project model file
/// `model`, as it is now (`stamp`), use: those made from bytes with these
/// `hashes`. They're kept while the note is. When `complete` (every image
/// was cooked, or can't be), cooking skips the model until it changes or
/// one of the copies goes.
pub fn mark_embedded_cooked(
    project: &Path,
    model: &str,
    stamp: SourceStamp,
    complete: bool,
    hashes: &[u64],
) -> io::Result<()> {
    let mut out = MAGIC.to_vec();
    let complete = if complete { COMPLETE } else { 0 };
    for value in [stamp.len, stamp.modified, stamp.hash, complete] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    for hash in hashes {
        out.extend_from_slice(&hash.to_le_bytes());
    }
    write_whole(&embedded_note_path(project, model), &out)
}

/// Whether [`mark_embedded_cooked`] noted `model` as it is now and
/// complete, and each copy it named is still there.
pub fn embedded_cooked_done(project: &Path, model: &str) -> bool {
    let path = embedded_note_path(project, model);
    read_note_at(&path).is_some_and(|note| {
        note.complete
            && is_current_at(project, model, note.stamp, &path)
            && note
                .hashes
                .iter()
                .all(|&hash| embedded_cooked_path(project, hash).fs_is_file())
    })
}

/// The average of about 4,096 pixels spread over `rgba` (`width` a row;
/// every pixel of a small image), for telling what a map holds at a
/// glance. The pixels follow the R2 sequence over the picture, as the
/// renderer's `spread_pixels` does: before 2026-12-06 this read every
/// `pixels / 4096`th pixel in order, which on a 2048-wide picture is only
/// columns 0 and 1024 (on a leaf atlas, the gaps between its cells).
pub fn sampled_average(rgba: &[u8], width: u32) -> [u8; 4] {
    const SAMPLES: usize = 4096;
    // 1/g and 1/g² for g the plastic number, the root of g³ = g + 1.
    const STEP: [f64; 2] = [0.754_877_666_246_693, 0.569_840_290_998_053];
    let pixels = rgba.as_chunks::<4>().0;
    let width = (width as usize).clamp(1, pixels.len().max(1));
    let height = pixels.len() / width;
    let mut sums = [0u64; 4];
    let mut count = 0u64;
    let mut add = |pixel: &[u8; 4]| {
        for (sum, &value) in sums.iter_mut().zip(pixel) {
            *sum += u64::from(value);
        }
        count += 1;
    };
    if pixels.len() <= SAMPLES || height == 0 {
        pixels.iter().for_each(&mut add);
    } else {
        for i in 0..SAMPLES {
            let at = |step: f64, size: usize| {
                let unit = (0.5 + step * i as f64).fract();
                ((unit * size as f64) as usize).min(size - 1)
            };
            add(&pixels[at(STEP[1], height) * width + at(STEP[0], width)]);
        }
    }
    sums.map(|sum| (sum / count.max(1)) as u8)
}

/// Whether any pixel of `rgba` is see-through.
pub fn has_alpha(rgba: &[u8]) -> bool {
    rgba.as_chunks::<4>().0.iter().any(|pixel| pixel[3] < 255)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn the_sampled_average_sees_a_whole_atlas_not_a_few_columns() {
        // A 2048 × 2048 atlas: white cells with black gaps every 512
        // columns. Reading every 1024th pixel saw only the gaps.
        let (width, height) = (2048usize, 2048usize);
        let mut rgba = vec![255u8; width * height * 4];
        for y in 0..height {
            for x in (0..width).filter(|x| x % 512 < 16) {
                rgba[(y * width + x) * 4..][..3].fill(0);
            }
        }
        let [red, ..] = sampled_average(&rgba, width as u32);
        // 1 - 16/512 of the picture is white: about 247.
        assert!((240..=252).contains(&red), "{red}");
    }

    fn checker(width: u32, height: u32) -> CookedTexture {
        let levels = (0..CookedTexture::level_count(width, height))
            .map(|level| {
                let (w, h) = ((width >> level).max(1), (height >> level).max(1));
                vec![level as u8; CookedFormat::Bc7.level_bytes(w, h)]
            })
            .collect();
        CookedTexture {
            format: CookedFormat::Bc7,
            width,
            height,
            levels,
            has_alpha: true,
            average: [1, 2, 3, 4],
        }
    }

    #[test]
    fn a_large_cooked_texture_holds_its_small_levels_and_reads_the_rest_back() {
        let folder = folder("held");
        let path = folder.join("rock.axtex");
        let stamp = SourceStamp {
            len: 1,
            modified: 2,
            hash: 3,
        };
        let whole = checker(4096, 2048);
        fs::write(&path, encode_cooked(stamp, &whole)).unwrap();
        let (read_stamp, held, left_out) = read_held(&path).unwrap();
        assert_eq!(read_stamp, stamp);
        // 4096 and 2048 wide stay in the file; 1024 down is held.
        let left_out = left_out.expect("levels left out");
        assert_eq!(left_out.count(), 2);
        assert_eq!(left_out.full_size(), (4096, 2048));
        assert_eq!((held.width, held.height), (1024, 512));
        assert_eq!(held.levels, whole.levels[2..]);
        assert_eq!(left_out.read(0).unwrap(), whole.levels[..2]);
        assert_eq!(left_out.read(1).unwrap(), whole.levels[1..2]);
        assert!(left_out.read(2).unwrap().is_empty());
        // A load may restamp the source's time; the levels still read.
        let mut restamped = stamp;
        restamped.modified = 9;
        fs::write(&path, encode_cooked(restamped, &whole)).unwrap();
        assert!(left_out.read(0).is_some());
        // Cooked again from another source: the old levels aren't there.
        let mut other = stamp;
        other.hash = 4;
        fs::write(&path, encode_cooked(other, &whole)).unwrap();
        assert!(left_out.read(0).is_none());
        // A texture no larger than the held size is held whole.
        fs::write(&path, encode_cooked(stamp, &checker(1024, 1024))).unwrap();
        let (_, held, left_out) = read_held(&path).unwrap();
        assert!(left_out.is_none());
        assert_eq!(held.levels.len(), 11);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn levels_are_left_out_only_down_to_one_of_whole_blocks() {
        // 2,000 halves to 1,000, which is whole blocks: one level stays out.
        assert_eq!(levels_to_leave_out(2000, 2000), 1);
        // 2,052 halves to 1,026 and 513, neither whole blocks: none.
        assert_eq!(levels_to_leave_out(2052, 2052), 0);
        // 4,100's halves 2,050 and 1,025 aren't whole blocks, 512 is.
        assert_eq!(levels_to_leave_out(4100, 4100), 3);
        assert_eq!(levels_to_leave_out(8192, 8192), 3);
        assert_eq!(levels_to_leave_out(1024, 64), 0);
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-cooked-{name}-{}",
            axcenity_platform::process_id()
        ));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("assets/textures")).unwrap();
        folder
    }

    #[test]
    fn a_cooked_texture_reads_back_as_written() {
        let texture = checker(64, 16);
        let stamp = SourceStamp {
            len: 10,
            modified: 20,
            hash: 30,
        };
        let (read_stamp, read) = decode_cooked(&encode_cooked(stamp, &texture)).unwrap();
        assert_eq!(read_stamp, stamp);
        assert_eq!(read.levels, texture.levels);
        assert_eq!((read.width, read.height), (64, 16));
        assert_eq!(read.levels.len(), 7, "64, 32, 16, 8, 4, 2, 1 wide");
        assert!(read.has_alpha);
        assert_eq!(read.average, [1, 2, 3, 4]);
    }

    /// P2.3: a size cap drops the largest levels and keeps the rest and
    /// the stamp; a texture already small enough is left alone.
    #[test]
    fn a_size_cap_drops_the_largest_levels() {
        let texture = checker(64, 16);
        let stamp = SourceStamp {
            len: 10,
            modified: 20,
            hash: 30,
        };
        let bytes = encode_cooked(stamp, &texture);
        let capped = cooked_at_most(&bytes, 16).expect("smaller");
        let (read_stamp, read) = decode_cooked(&capped).unwrap();
        assert_eq!(read_stamp, stamp);
        assert_eq!((read.width, read.height), (16, 4));
        assert_eq!(read.levels, texture.levels[2..]);
        assert_eq!(cooked_at_most(&bytes, 64), None);
        assert_eq!(cooked_at_most(b"not a texture", 16), None);
    }

    #[test]
    fn a_cut_or_mismatched_cooked_file_is_refused() {
        let bytes = encode_cooked(
            SourceStamp {
                len: 1,
                modified: 1,
                hash: 1,
            },
            &checker(8, 8),
        );
        assert!(decode_cooked(&bytes[..bytes.len() - 1]).is_err());
        assert!(decode_cooked(b"PNG").is_err());
        let mut wrong = checker(8, 8);
        wrong.levels.pop();
        let bytes = encode_cooked(
            SourceStamp {
                len: 1,
                modified: 1,
                hash: 1,
            },
            &wrong,
        );
        assert!(decode_cooked(&bytes).is_err());
    }

    #[test]
    fn a_cooked_copy_is_used_only_while_its_source_is_unchanged() {
        let project = folder("current");
        let relative = "assets/textures/wood.png";
        let source = project.join(relative);
        fs::write(&source, b"first version").unwrap();
        let stamp = SourceStamp::of(&source, b"first version");
        write_cooked(&project, relative, stamp, &checker(8, 8)).unwrap();
        assert!(is_cooked(&project, relative));

        // Copied or unpacked: a new time, the same bytes. Still current.
        let moved = SourceStamp {
            modified: stamp.modified ^ 1,
            ..stamp
        };
        write_cooked(&project, relative, moved, &checker(8, 8)).unwrap();
        assert!(is_cooked(&project, relative));

        // Edited, same length: the hash decides.
        fs::write(&source, b"other version").unwrap();
        let mut stale = SourceStamp::of(&source, b"first version");
        stale.modified ^= 1;
        write_cooked(&project, relative, stale, &checker(8, 8)).unwrap();
        assert!(!is_cooked(&project, relative));

        fs::remove_file(&source).unwrap();
        assert!(!is_cooked(&project, relative), "no source, no cooked copy");
        let _ = fs::remove_dir_all(project);
    }

    /// The modified time in the stamp of the cooked file at `path`.
    pub(crate) fn stamped_time(path: &Path) -> u64 {
        let bytes = fs::read(path).unwrap();
        let at = MODIFIED_AT as usize;
        u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap())
    }

    /// Gives the file at `path` a modified time `seconds` later, bytes kept.
    pub(crate) fn touch_later(path: &Path, seconds: u64) {
        let file = fs::File::options().write(true).open(path).unwrap();
        let then = file.metadata().unwrap().modified().unwrap();
        file.set_modified(then + std::time::Duration::from_secs(seconds))
            .unwrap();
    }

    pub(crate) fn source_reads() -> usize {
        SOURCE_READS.with(std::cell::Cell::get)
    }

    #[test]
    fn a_source_touched_but_unchanged_is_hashed_once_and_restamped() {
        // EA04-08: a branch switched and back, or a sync tool, gives the
        // source a new time. The first check hashes it; later ones don't.
        let project = folder("restamp");
        let relative = "assets/textures/wood.png";
        let source = project.join(relative);
        fs::write(&source, b"same bytes").unwrap();
        let stamp = SourceStamp::of(&source, b"same bytes");
        write_cooked(&project, relative, stamp, &checker(8, 8)).unwrap();
        touch_later(&source, 60);
        let now = modified_nanos(&fs::metadata(&source).unwrap());
        assert_ne!(now, stamp.modified);

        let before = source_reads();
        assert!(read_cooked(&project, relative).is_some());
        assert_eq!(
            source_reads(),
            before + 1,
            "the first read hashes the source"
        );
        let cooked = cooked_path(&project, relative);
        assert_eq!(stamped_time(&cooked), now);
        assert!(read_cooked(&project, relative).is_some());
        assert!(is_cooked(&project, relative));
        assert_eq!(source_reads(), before + 1, "later reads trust the new time");
        // The rest of the file is as it was.
        let (stamp_now, texture) = decode_cooked(&fs::read(&cooked).unwrap()).unwrap();
        assert_eq!((stamp_now.len, stamp_now.hash), (stamp.len, stamp.hash));
        assert_eq!(texture.levels, checker(8, 8).levels);

        // An edit of the same length is still caught, and not restamped.
        fs::write(&source, b"new  bytes").unwrap();
        touch_later(&source, 120);
        assert!(read_cooked(&project, relative).is_none());
        assert_eq!(stamped_time(&cooked), now);
        let _ = fs::remove_dir_all(project);
    }

    #[test]
    fn a_bc5_copy_reads_back_and_says_its_format() {
        let project = folder("bc5");
        let relative = "assets/textures/Wood_Normal.png";
        let source = project.join(relative);
        fs::write(&source, b"normal map").unwrap();
        let mut texture = checker(8, 8);
        texture.format = CookedFormat::Bc5;
        let stamp = SourceStamp::of(&source, b"normal map");
        write_cooked(&project, relative, stamp, &texture).unwrap();
        assert_eq!(cooked_format(&project, relative), Some(CookedFormat::Bc5));
        let read = read_cooked(&project, relative).unwrap();
        assert_eq!(read.format, CookedFormat::Bc5);
        assert_eq!(read.levels, texture.levels);

        fs::write(&source, b"edited map").unwrap();
        assert_eq!(cooked_format(&project, relative), None, "out of date");
        let _ = fs::remove_dir_all(project);
    }

    #[test]
    fn cooked_paths_differ_by_folder_and_stay_inside_the_cache() {
        let project = Path::new("project");
        let a = cooked_path(project, "assets/a/Color.png");
        let b = cooked_path(project, "assets/b/Color.png");
        assert_ne!(a, b);
        assert!(a.starts_with(project.join(COOKED_FOLDER)));
        assert_eq!(a, cooked_path(project, "assets\\a\\Color.png"));
        assert_eq!(
            Path::new("project").join(cooked_relative_path("assets/a/Color.png")),
            a
        );
        assert!(cooked_relative_path("assets/a/Color.png").starts_with(".axcenity/imported/"));
        let name = a.file_name().unwrap().to_str().unwrap();
        assert!(
            name.starts_with("Color.png-") && name.ends_with(".axtex"),
            "{name}"
        );
    }

    #[test]
    fn the_content_hash_sees_every_byte() {
        let base = vec![7u8; 1001];
        let hash = content_hash(&base);
        for at in [0, 500, 999, 1000] {
            let mut changed = base.clone();
            changed[at] ^= 1;
            assert_ne!(content_hash(&changed), hash, "byte {at}");
        }
        assert_ne!(content_hash(&base[..1000]), hash);
    }
}
