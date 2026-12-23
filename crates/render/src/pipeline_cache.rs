//! The disk pipeline cache (PI-3, `docs/rendering/performance.md`): the
//! driver's compiled pipelines kept between runs, where wgpu offers them
//! (`Features::PIPELINE_CACHE`, Vulkan only; DirectX 12 and Metal keep
//! the driver's own cache).
//!
//! One file per card (`wgpu::util::pipeline_cache_key`) in the user's cache
//! folder ([`folder`]). Our header in front of wgpu's data says which
//! engine, shaders, card and driver wrote it and holds a CRC-32 of the
//! rest, so a file another build wrote is started again (it would only
//! grow) and a damaged one is never handed to the driver. wgpu checks its
//! own header too, and a cache it turns down is replaced by an empty one.
//! Files are written whole (a `.partial` file renamed over the old one),
//! so instances running at once each leave a whole file: the last wins.
//!
//! Every pipeline in the renderer passes [`of`]`(device)` as its `cache`:
//! `None` until a cache is open for that device, which is always correct.

use axcenity_platform::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::JoinHandle;
use web_time::Instant;

/// A folder to keep pipeline caches in instead of the user's cache folder,
/// or `off` for none.
pub const ENV: &str = "AXCENITY_PIPELINE_CACHE";

/// The most a cache file may hold. A cache past it is deleted and started
/// again on the next run (Vulkan can't shrink one).
pub const MAX_BYTES: usize = 256 << 20;

const MAGIC: &[u8; 8] = b"AXPCACHE";
/// Bump when the header's layout changes.
const FORMAT: u32 = 1;
/// The engine's version and its shaders' fingerprint (`build.rs`).
const ENGINE: &str = env!("CARGO_PKG_VERSION");
const SHADERS: &str = env!("AXCENITY_SHADER_HASH");

/// What opening the cache found on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// A whole cache this build wrote, handed to the driver.
    Loaded,
    /// No file yet: a first run on this card.
    Missing,
    /// Another engine version, other shaders, card or driver wrote it.
    Stale,
    /// Its checksum or length is wrong.
    Damaged,
    /// Bigger than [`MAX_BYTES`].
    TooLarge,
    /// wgpu or the driver turned the data down.
    Refused,
    /// The file couldn't be read.
    Unreadable,
}

impl Found {
    pub fn label(self) -> &'static str {
        match self {
            Found::Loaded => "loaded",
            Found::Missing => "none yet",
            Found::Stale => "from another build, started again",
            Found::Damaged => "damaged, started again",
            Found::TooLarge => "too large, started again",
            Found::Refused => "turned down by the driver, started again",
            Found::Unreadable => "unreadable, started again",
        }
    }
}

/// What the cache did this run, for the log and performance reports.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CacheStats {
    pub found: Found,
    /// The driver data handed over at the start.
    pub loaded_bytes: usize,
    /// How long reading and checking the file took.
    pub load_ms: f64,
    /// The driver data last written (0 before the first save).
    pub saved_bytes: usize,
    pub saves: u32,
    pub failed_saves: u32,
}

/// The folder pipeline caches are kept in: [`ENV`] when set, else the
/// platform's cache folder (`%LOCALAPPDATA%\Axcenity\Cache\Pipelines` on
/// Windows, `~/Library/Caches/Axcenity/Pipelines` on macOS,
/// `$XDG_CACHE_HOME/axcenity/pipelines` or `~/.cache/axcenity/pipelines`
/// on Linux; the cache folder is `axcenity_platform`'s, which an Android or
/// iOS host sets). `None` when [`ENV`] is `off` or nothing says where.
pub fn folder() -> Option<PathBuf> {
    folder_with(std::env::var_os(ENV), axcenity_platform::cache_folder)
}

/// [`folder`], from [`ENV`]'s value and the platform's cache folder.
fn folder_with(
    env: Option<std::ffi::OsString>,
    cache_folder: impl FnOnce() -> Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(dir) = env.filter(|value| !value.is_empty()) {
        return (dir != "off").then(|| PathBuf::from(dir));
    }
    Some(cache_folder()?.join(axcenity_platform::folder_name("Pipelines")))
}

/// Who wrote a cache: a file whose identity differs is started again.
fn identity(info: &wgpu::AdapterInfo) -> String {
    format!(
        "engine {ENGINE}; shaders {SHADERS}; card {:04x}:{:04x} {}; driver {} {}",
        info.vendor, info.device, info.name, info.driver, info.driver_info
    )
}

/// The file: magic, format, identity, then wgpu's data and a CRC-32 of the
/// identity and data.
fn encode(identity: &str, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(32 + identity.len() + data.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&FORMAT.to_le_bytes());
    out.extend_from_slice(&(identity.len() as u32).to_le_bytes());
    out.extend_from_slice(identity.as_bytes());
    out.extend_from_slice(&(data.len() as u64).to_le_bytes());
    out.extend_from_slice(&checksum(identity.as_bytes(), data).to_le_bytes());
    out.extend_from_slice(data);
    out
}

/// wgpu's data from a file [`encode`] wrote for `identity`.
fn decode<'a>(file: &'a [u8], identity: &str) -> Result<&'a [u8], Found> {
    let mut rest = file;
    let mut take = |count: usize| {
        let (head, tail) = rest.split_at_checked(count).ok_or(Found::Damaged)?;
        rest = tail;
        Ok::<_, Found>(head)
    };
    if take(MAGIC.len())? != MAGIC {
        return Err(Found::Damaged);
    }
    if u32::from_le_bytes(take(4)?.try_into().unwrap()) != FORMAT {
        return Err(Found::Stale);
    }
    let length = u32::from_le_bytes(take(4)?.try_into().unwrap()) as usize;
    let written_by = take(length)?;
    let size = u64::from_le_bytes(take(8)?.try_into().unwrap());
    let sum = u32::from_le_bytes(take(4)?.try_into().unwrap());
    if size != rest.len() as u64 || checksum(written_by, rest) != sum {
        return Err(Found::Damaged);
    }
    if written_by != identity.as_bytes() {
        return Err(Found::Stale);
    }
    Ok(rest)
}

fn checksum(identity: &[u8], data: &[u8]) -> u32 {
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(identity);
    hasher.update(data);
    hasher.finalize()
}

/// Reads `path` for `identity`: the data to hand over, or why there's none.
fn read(path: &Path, identity: &str) -> Result<Vec<u8>, Found> {
    match fs::metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(Found::Missing),
        Err(_) => return Err(Found::Unreadable),
        Ok(meta) if meta.len() > (MAX_BYTES + 64 * 1024) as u64 => return Err(Found::TooLarge),
        Ok(_) => {}
    }
    let file = fs::read(path).map_err(|_| Found::Unreadable)?;
    decode(&file, identity).map(<[u8]>::to_vec)
}

/// Writes `bytes` to `path` whole: into a file of this process's own, then
/// renamed over `path`, so a reader (or another instance) never sees half
/// a file.
fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let partial = path.with_extension(format!(
        "{}-{}.partial",
        axcenity_platform::process_id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let written = fs::write(&partial, bytes).and_then(|()| fs::rename(&partial, path));
    if written.is_err() {
        let _ = fs::remove_file(&partial);
    }
    written
}

/// The caches open now, by device, for [`of`].
static OPEN: Mutex<Vec<(wgpu::Device, wgpu::PipelineCache)>> = Mutex::new(Vec::new());

/// The pipeline cache open for `device`, to pass as a pipeline's `cache`;
/// `None` when there's none.
///
/// wgpu's devices compare by their id in their own instance, so a device
/// of another instance can equal the one a cache was opened for: a
/// `TextureRenderer`'s (the editor's thumbnails, tests), each with an
/// instance of its own and none asking for the cache. Handed that cache,
/// wgpu panics ("Cannot get non-existent resource PipelineCacheId"), which
/// failed 5 to 13 of the render crate's tests at random when run together
/// on Vulkan. Only a device opened with `Features::PIPELINE_CACHE`
/// ([`with_pipeline_cache`]: the window's or the editor's, one a process)
/// is given one.
pub fn of(device: &wgpu::Device) -> Option<wgpu::PipelineCache> {
    if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
        return None;
    }
    let open = OPEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    open.iter()
        .find(|(open, _)| open == device)
        .map(|(_, cache)| cache.clone())
}

/// Asks for wgpu's pipeline cache feature where the card offers it (Vulkan),
/// unless [`ENV`] is `off`. Every device whose pipelines should be kept
/// opens through this.
pub fn with_pipeline_cache(adapter: &wgpu::Adapter, descriptor: &mut wgpu::DeviceDescriptor<'_>) {
    if adapter.features().contains(wgpu::Features::PIPELINE_CACHE) && folder().is_some() {
        descriptor.required_features |= wgpu::Features::PIPELINE_CACHE;
    }
}

/// An open pipeline cache and the file it came from. Pipelines made while
/// it's open use it; [`DiskPipelineCache::save`] writes what they added.
pub struct DiskPipelineCache {
    device: wgpu::Device,
    cache: wgpu::PipelineCache,
    path: PathBuf,
    identity: String,
    stats: CacheStats,
    saving: Option<JoinHandle<io::Result<()>>>,
}

impl DiskPipelineCache {
    /// Opens the cache for `device` (made from the card `info` describes) in
    /// [`folder`]. `None` where there's no folder, the device lacks
    /// `Features::PIPELINE_CACHE` (only Vulkan has it) or wgpu names no
    /// file for the card.
    pub fn open(device: &wgpu::Device, info: &wgpu::AdapterInfo) -> Option<Self> {
        Self::open_in(device, info, &folder()?)
    }

    /// [`DiskPipelineCache::open`] in `folder`.
    pub fn open_in(device: &wgpu::Device, info: &wgpu::AdapterInfo, folder: &Path) -> Option<Self> {
        if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
            return None;
        }
        let path = folder.join(wgpu::util::pipeline_cache_key(info)?);
        let identity = identity(info);
        let reading = Instant::now();
        let read = read(&path, &identity);
        let load_ms = reading.elapsed().as_secs_f64() * 1000.0;
        let (cache, found, loaded_bytes) = match read {
            Ok(data) => match create(device, Some(&data)) {
                Some(cache) => (cache, Found::Loaded, data.len()),
                None => (create(device, None)?, Found::Refused, 0),
            },
            Err(found) => (create(device, None)?, found, 0),
        };
        let stats = CacheStats {
            found,
            loaded_bytes,
            load_ms,
            saved_bytes: 0,
            saves: 0,
            failed_saves: 0,
        };
        log::info!(
            "pipeline cache {}: {} ({:.1} MB in {load_ms:.0} ms)",
            path.display(),
            found.label(),
            loaded_bytes as f64 / 1e6,
        );
        let mut open = OPEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        open.retain(|(open, _)| open != device);
        open.push((device.clone(), cache.clone()));
        Some(Self {
            device: device.clone(),
            cache,
            path,
            identity,
            stats,
            saving: None,
        })
    }

    pub fn stats(&self) -> CacheStats {
        self.stats
    }

    /// Writes the cache to disk on a thread if pipelines were added since it
    /// was loaded or last saved. A cache past [`MAX_BYTES`] is deleted, so
    /// the next run starts it again.
    pub fn save(&mut self) {
        self.finish_saving();
        let Some(data) = self.cache.get_data() else {
            return;
        };
        let known = if self.stats.saves == 0 {
            self.stats.loaded_bytes
        } else {
            self.stats.saved_bytes
        };
        if data.len() == known {
            return;
        }
        if data.len() > MAX_BYTES {
            log::warn!(
                "pipeline cache is {:.0} MB, over its {} MB limit: deleted, to start again next run",
                data.len() as f64 / 1e6,
                MAX_BYTES >> 20
            );
            let _ = fs::remove_file(&self.path);
            self.stats.saved_bytes = data.len();
            return;
        }
        self.stats.saved_bytes = data.len();
        self.stats.saves += 1;
        let path = self.path.clone();
        let file = encode(&self.identity, &data);
        self.saving = std::thread::Builder::new()
            .name("pipeline cache".into())
            .spawn(move || write_whole(&path, &file))
            .ok();
    }

    /// Waits for a save still writing, counting it if it failed.
    fn finish_saving(&mut self) {
        if let Some(saving) = self.saving.take() {
            match saving.join() {
                Ok(Ok(())) => {}
                Ok(Err(error)) => {
                    self.stats.failed_saves += 1;
                    log::warn!("could not save the pipeline cache: {error}");
                }
                Err(_) => self.stats.failed_saves += 1,
            }
        }
    }
}

impl Drop for DiskPipelineCache {
    fn drop(&mut self) {
        self.save();
        self.finish_saving();
        let mut open = OPEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        open.retain(|(open, _)| open != &self.device);
    }
}

/// The one `unsafe` call of the pipeline cache (approved 2026-11-29):
/// wgpu's `create_pipeline_cache`, handed only data our checksum passed and
/// whose identity matches this engine, card and driver. `None` if wgpu
/// turns the data down or the device fails.
#[allow(unsafe_code)]
fn create(device: &wgpu::Device, data: Option<&[u8]>) -> Option<wgpu::PipelineCache> {
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    // SAFETY: wgpu asks that `data` came from `PipelineCache::get_data` on a
    // card with the same `pipeline_cache_key`. It did: it's read from the
    // file of that key, only if its CRC-32 matches (so it's what we wrote)
    // and its header names this engine, its shaders, card and driver. wgpu then
    // checks its own header (magic, version, backend, card, driver key and
    // length) and Vulkan the driver's, and either turns down data that
    // doesn't fit rather than reading it.
    let cache = unsafe {
        device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
            label: Some("axcenity pipeline cache"),
            data,
            fallback: true,
        })
    };
    let refused = popped(validation.pop()) || popped(memory.pop());
    (!refused).then_some(cache)
}

/// Whether an error scope's pop caught an error. wgpu's native pops are
/// ready at once; one that isn't counts as an error.
fn popped(pop: impl std::future::Future<Output = Option<wgpu::Error>>) -> bool {
    let mut pop = std::pin::pin!(pop);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match pop.as_mut().poll(&mut context) {
        std::task::Poll::Ready(error) => {
            if let Some(error) = &error {
                log::warn!("pipeline cache turned down: {error}");
            }
            error.is_some()
        }
        std::task::Poll::Pending => true,
    }
}

#[cfg(test)]
mod tests;
