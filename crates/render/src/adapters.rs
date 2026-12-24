//! Which graphics card and API to draw with.
//!
//! On Windows the renderer prefers DirectX 12 to Vulkan. With wgpu 30,
//! Vulkan on an AMD RX 9070 XT drew the owner's projects 25–75% slower on
//! the GPU (and up to 177% slower a frame), while DirectX 12 matched what
//! wgpu 25 managed (`docs/rendering/pipeline.md`, "Graphics API").
//! `WGPU_BACKEND=vulkan` (or `dx12`, `metal`, `gl`) picks one by hand.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Logs an error if `device` is lost (a driver reset or timeout, the card
/// removed), which otherwise passes silently and leaves the picture frozen
/// (engineering audit EA08-7). `who` names the program or part in the log.
/// Uncaptured errors keep wgpu's default, a panic, which the crash report
/// records with a backtrace.
pub fn watch_device(device: &wgpu::Device, who: &'static str) {
    device.set_device_lost_callback(move |reason, message| {
        if reason != wgpu::DeviceLostReason::Destroyed {
            log::error!("{who}: the graphics device was lost ({reason:?}): {message}");
        }
    });
}

/// A wgpu instance for every API this machine has, or only the ones
/// `WGPU_BACKEND` names.
pub fn instance() -> wgpu::Instance {
    keep_compiled_shaders();
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env())
}

/// DirectX 12: keeps DXC's compiled shaders in the pipeline cache's folder
/// (`Pipelines\DXIL`), so later launches skip the compiler, which took
/// about 10 s at every start on a Radeon 610M and 0.9 s on an RX 9070 XT
/// (`vendor/wgpu-hal`, `docs/research/cross-platform-expansion/windows-checks.md`).
/// `AXCENITY_PIPELINE_CACHE=off` turns it off too.
fn keep_compiled_shaders() {
    #[cfg(windows)]
    if let Some(folder) = crate::pipeline_cache::folder() {
        // A second instance in the same process finds it set: fine.
        wgpu::hal::dx12::set_shader_cache_folder(folder.join("DXIL"));
    }
}

/// The graphics card to draw with: the best of `instance`'s that can draw
/// to `surface` (when there is one), by [`preference`]. Falls back to
/// wgpu's own choice if none is listed.
pub async fn adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, wgpu::RequestAdapterError> {
    let adapters = instance.enumerate_adapters(wgpu::Backends::all()).await;
    if let Some(best) = pick(&adapters, surface) {
        return Ok(best);
    }
    let found = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            force_fallback_adapter: false,
            // Bucketing hides a GPU's exact limits from untrusted web
            // content; a desktop engine wants the real ones.
            apply_limit_buckets: false,
        })
        .await;
    if let Err(err) = &found
        && surface.is_none()
        && gpu_required()
    {
        panic!(
            "no graphics adapter ({err}), and {REQUIRE_GPU}=1 says GPU tests must run, not skip"
        );
    }
    found
}

/// Set to `1` (the platform checks, `scripts/check-platform.*`, do so by
/// default), a GPU test that finds no graphics adapter fails instead of
/// skipping (engineering audit EA08-3). Every test helper opens its device
/// through [`adapter`] with no surface, so this is the one place that
/// checks it. Set it to `0` on a machine that has no GPU, not even Mesa's
/// software Vulkan (lavapipe).
pub const REQUIRE_GPU: &str = "AXCENITY_REQUIRE_GPU";

/// Whether [`REQUIRE_GPU`] is `1`.
pub fn gpu_required() -> bool {
    required_by(std::env::var(REQUIRE_GPU).ok().as_deref())
}

fn required_by(value: Option<&str>) -> bool {
    value.is_some_and(|value| value.trim() == "1")
}

/// The best of `adapters` that can draw to `surface`, by [`preference`];
/// for eframe's adapter selector too.
pub fn pick(
    adapters: &[wgpu::Adapter],
    surface: Option<&wgpu::Surface<'_>>,
) -> Option<wgpu::Adapter> {
    adapters
        .iter()
        .filter(|adapter| surface.is_none_or(|surface| adapter.is_surface_supported(surface)))
        .max_by_key(|adapter| preference(&adapter.get_info(), cfg!(target_os = "windows")))
        .cloned()
}

/// How much an adapter is wanted: a real graphics card before a built-in
/// or software one, then (`windows`) DirectX 12 before Vulkan before the
/// rest, elsewhere Vulkan or Metal before the rest. Higher is better.
fn preference(info: &wgpu::AdapterInfo, windows: bool) -> (u8, u8) {
    let kind = match info.device_type {
        wgpu::DeviceType::DiscreteGpu => 3,
        wgpu::DeviceType::IntegratedGpu => 2,
        wgpu::DeviceType::VirtualGpu | wgpu::DeviceType::Other => 1,
        wgpu::DeviceType::Cpu => 0,
    };
    let api = match info.backend {
        wgpu::Backend::Dx12 if windows => 3,
        wgpu::Backend::Vulkan | wgpu::Backend::Metal => 2,
        wgpu::Backend::Dx12 => 1,
        _ => 0,
    };
    (kind, api)
}

/// Whether the next device is opened with hardware ray tracing: the
/// saved `GraphicsSettings::ray_tracing`, which hosts hand in before they
/// open one ([`want_ray_tracing`]).
static RAY_TRACING_WANTED: AtomicBool = AtomicBool::new(false);
/// Whether an adapter offered hardware ray tracing to [`with_ray_queries`],
/// opened with it or not, so the settings can say it's there to turn on.
static RAY_TRACING_OFFERED: AtomicBool = AtomicBool::new(false);

/// Opens later devices with hardware ray tracing (through
/// [`with_ray_queries`]) if `on`. Hosts call it with the saved
/// `GraphicsSettings::ray_tracing()` before the device exists; changing the
/// setting takes effect at the next start.
pub fn want_ray_tracing(on: bool) {
    RAY_TRACING_WANTED.store(on, Ordering::Relaxed);
}

/// Whether the adapter a device was last opened on can ray trace, whether
/// or not it was opened with it.
pub fn adapter_can_ray_trace() -> bool {
    RAY_TRACING_OFFERED.load(Ordering::Relaxed)
}

/// The PCI vendor (high half) and device of the card a device was last
/// opened on, by [`with_ray_queries`]; 0 before that and for software
/// drawing. A renderer made from a device alone (`TextureRenderer::new`)
/// has no adapter to ask, so [`opened_card_memory`] reads the card's
/// memory by these.
static OPENED_CARD: AtomicU64 = AtomicU64::new(0);

/// The memory, in bytes, of the card a device was last opened on, where
/// the system says ([`crate::video_memory`]): what the memory budgets are
/// worked out from. `None` before any device was opened through
/// [`with_ray_queries`], for software drawing and for a card that doesn't
/// say.
pub fn opened_card_memory() -> Option<u64> {
    let card = OPENED_CARD.load(Ordering::Relaxed);
    crate::video_memory::read((card >> 32) as u32, card as u32)
}

/// The smallest GPU the engine is checked against (cross-platform
/// expansion AXP1-F): WebGPU's default limits, compute shaders, and none of
/// the optional features a desktop GPU adds: no BC-compressed textures
/// (cooked textures are decoded), no timestamps (no GPU timing) and no ray
/// queries. A phone's GPU through Vulkan 1.1 or Metal has at least this.
/// Tests open devices with it, so every fallback a smaller GPU takes runs.
pub fn small_gpu() -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor {
        label: Some("small GPU"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        ..Default::default()
    }
}

/// The storage buffers a shader stage may read on a device opened with
/// ray queries: ray traced GI's pass with hardware rays reads nine.
pub const RAY_TRACED_STORAGE_BUFFERS: u32 = 9;

/// The environment variable that overrides the hardware ray tracing
/// setting: `1` opens devices with it, `0` without it.
pub const RAY_TRACING_VARIABLE: &str = "AXCENITY_RAY_TRACING";

/// What [`RAY_TRACING_VARIABLE`] forces, if it's set to `0` or `1`, so a
/// host can say why the setting isn't followed.
pub fn ray_tracing_override() -> Option<bool> {
    match std::env::var(RAY_TRACING_VARIABLE).as_deref() {
        Ok("0") => Some(false),
        Ok("1") => Some(true),
        _ => None,
    }
}

/// Adds hardware ray tracing to `descriptor` when it's wanted
/// ([`want_ray_tracing`]) and `adapter` has it: wgpu's ray queries (an
/// experimental wgpu feature) and the adapter's acceleration structure
/// limits. It's off by default: a device opened with it behaves
/// differently even while no ray traced effect is on (a white square
/// flashed in the editor's viewport on an RX 9070 XT under DirectX 12).
/// `AXCENITY_RAY_TRACING=1` opens devices with it whatever the setting,
/// and `=0` without it.
///
/// Every device is opened through here, so it also notes which card that
/// is, for [`opened_card_memory`], and asks for indirect draws that start
/// at an item's instance where the adapter has them, which virtual
/// geometry needs (`renderer/virtual_geometry.rs`).
// The one unsafe call is wgpu's opt-in to its experimental features.
#[allow(unsafe_code)]
pub fn with_ray_queries(adapter: &wgpu::Adapter, descriptor: &mut wgpu::DeviceDescriptor<'_>) {
    let info = adapter.get_info();
    let card = match info.device_type {
        wgpu::DeviceType::Cpu => 0,
        _ => (u64::from(info.vendor) << 32) | u64::from(info.device),
    };
    OPENED_CARD.store(card, Ordering::Relaxed);
    let offered = adapter
        .features()
        .contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY);
    RAY_TRACING_OFFERED.store(offered, Ordering::Relaxed);
    descriptor.required_features |= adapter.features() & wgpu::Features::INDIRECT_FIRST_INSTANCE;
    let wanted =
        ray_tracing_override().unwrap_or_else(|| RAY_TRACING_WANTED.load(Ordering::Relaxed));
    if !wanted || !offered {
        return;
    }
    descriptor.required_features |= wgpu::Features::EXPERIMENTAL_RAY_QUERY;
    descriptor.required_limits = descriptor
        .required_limits
        .clone()
        .using_acceleration_structure_values(adapter.limits());
    // Ray traced GI's pass with hardware rays reads nine storage buffers
    // (`renderer/ray_gi.rs`); every GPU with ray queries has far more.
    let storage = &mut descriptor
        .required_limits
        .max_storage_buffers_per_shader_stage;
    *storage = (*storage)
        .max(RAY_TRACED_STORAGE_BUFFERS)
        .min(adapter.limits().max_storage_buffers_per_shader_stage);
    // SAFETY: wgpu marks ray queries experimental: its API may change and
    // misuse may not be caught. The renderer only builds acceleration
    // structures and traces rays while a ray traced effect is on, through
    // `renderer/ray_tracing.rs`, whose tests run on every backend we have.
    descriptor.experimental_features = unsafe { wgpu::ExperimentalFeatures::enabled() };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_tests_are_required_only_by_a_1() {
        assert!(required_by(Some("1")));
        assert!(required_by(Some(" 1\n")));
        for value in [None, Some("0"), Some(""), Some("yes")] {
            assert!(!required_by(value), "{value:?}");
        }
    }

    fn info(device_type: wgpu::DeviceType, backend: wgpu::Backend) -> wgpu::AdapterInfo {
        wgpu::AdapterInfo::new(device_type, backend)
    }

    #[test]
    fn windows_picks_directx_12_and_a_real_card_comes_first() {
        let card = wgpu::DeviceType::DiscreteGpu;
        let dx12 = preference(&info(card, wgpu::Backend::Dx12), true);
        let vulkan = preference(&info(card, wgpu::Backend::Vulkan), true);
        assert!(dx12 > vulkan);
        assert!(
            preference(&info(card, wgpu::Backend::Vulkan), false)
                > preference(&info(card, wgpu::Backend::Gl), false)
        );
        let built_in = preference(
            &info(wgpu::DeviceType::IntegratedGpu, wgpu::Backend::Dx12),
            true,
        );
        assert!(
            vulkan > built_in,
            "a discrete card on Vulkan beats a built-in one on DX12"
        );
        let software = preference(&info(wgpu::DeviceType::Cpu, wgpu::Backend::Vulkan), false);
        assert!(software < preference(&info(card, wgpu::Backend::Gl), false));
    }
}
