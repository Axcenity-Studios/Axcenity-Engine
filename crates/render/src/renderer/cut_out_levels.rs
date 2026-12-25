//! A leaf cut-out's coverage kept as it's drawn smaller (Castaño's
//! coverage-preserving alpha, 2010). A needle or leaf atlas's alpha is
//! whole or clear; its mip levels average that into greys, and the cutoff
//! keeps less of each smaller level: a pine's needles turned into a few
//! sprays at 10 m (4 to 5 levels down on a 1080p screen) and into bare
//! twigs past that. Non-leaf cut-outs keep their coverage under TAA with a
//! hashed cutoff that relies on those averaged levels (shader.wgsl's
//! `far_cut_threshold`), so the levels themselves are left as they are.
//!
//! Instead, for each leaf texture, the share of its largest level the
//! cutoff keeps is measured, and for each smaller level the opacity that
//! keeps the same share (from the level's histogram). The shader cuts a
//! leaf at the cutoff times that opacity over the cutoff
//! (`leaf_coverage`): its `scales` here, one a level, interpolated between
//! the levels the pixel reads. Leaves stay cut against a fixed threshold,
//! so their crowns hold still as they sway.
//!
//! The levels are read away from the frame while frames are shown
//! (`texture_jobs.rs`): until they arrive the leaf is cut as before, and
//! its material is made again when they do.

use std::sync::Arc;

use rustc_hash::FxHashMap;

use super::texture_jobs::{TextureJobs, jobs_on};
use super::types::{GpuTexture, MapsUniform, SHADING_STANDARD};
use crate::{DrawItem, TextureSource};

/// How many levels, from the largest, have a scale of their own: smaller
/// ones take the last (shader.wgsl's `leaf_coverage`). 12 reach a 2048
/// texture's 1×1.
pub(super) const COVERAGE_LEVELS: usize = 12;

/// The least and most a level's opacity is scaled by: a level of a nearly
/// clear atlas can average to almost nothing, and one scaled without limit
/// cuts its texels' faint edges in as whole leaves.
const LEAST_SCALE: f32 = 0.25;
const MOST_SCALE: f32 = 4.0;

/// Where a cut-out's opacity is in its texture, and the cutoff it's cut at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct AlphaRead {
    /// 0 to 3: red, green, blue or alpha.
    pub(super) channel: usize,
    /// Whether the opacity is 1 minus the channel.
    pub(super) invert: bool,
    pub(super) cutoff: f32,
}

/// What each level of a cut-out's texture scales its opacity by to keep
/// the share its largest level covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Coverage {
    /// By level, from the texture's full size: 1 at its largest.
    pub(super) scales: [f32; COVERAGE_LEVELS],
    /// The texture's full width, to line its levels up with those on the
    /// GPU (the texture quality can leave the largest out).
    pub(super) width: u32,
}

/// The coverage of `texture`'s levels: decoded from its BC7 levels if it
/// has them (so the levels measured are those drawn), or else made from its
/// pixels as the renderer makes its mipmaps (`gpu::mip_levels`).
pub(super) fn coverage_of(texture: &dyn TextureSource, read: AlphaRead) -> Coverage {
    let (width, height) = texture.size();
    let held = texture.bc7_levels().len();
    if held > 0 {
        let decoded: Option<Vec<Vec<u8>>> = (0..held)
            .map(|level| texture.bc7_level_rgba(level))
            .collect();
        if let Some(levels) = decoded {
            let first = texture.levels_left_out() as usize;
            return Coverage {
                scales: scales_of(levels.iter().map(Vec::as_slice), first, read),
                width,
            };
        }
    }
    let levels = super::gpu::mip_levels(width, height, texture.rgba());
    Coverage {
        scales: scales_of(levels.iter().map(|(_, _, pixels)| pixels.as_ref()), 0, read),
        width,
    }
}

/// [`Coverage::scales`] for `levels` (RGBA, largest first), the first of
/// which is `first` levels down from the full size: the levels above it
/// keep 1, and those past the last keep its scale.
pub(super) fn scales_of<'a>(
    levels: impl Iterator<Item = &'a [u8]>,
    first: usize,
    read: AlphaRead,
) -> [f32; COVERAGE_LEVELS] {
    let mut scales = [1.0; COVERAGE_LEVELS];
    let mut share = None;
    let mut level = first;
    for pixels in levels {
        let histogram = histogram(pixels, read);
        let total: u32 = histogram.iter().sum();
        if total == 0 {
            break;
        }
        // The share the largest level held keeps: each smaller level keeps it.
        let share = *share.get_or_insert_with(|| kept_share(&histogram, total, read.cutoff));
        if level > first && level < COVERAGE_LEVELS {
            scales[level] = scale_keeping(&histogram, total, share, read.cutoff);
        }
        level += 1;
    }
    let last = scales[level.saturating_sub(1).min(COVERAGE_LEVELS - 1)];
    for scale in scales.iter_mut().skip(level) {
        *scale = last;
    }
    scales
}

/// How many of `pixels`' texels have each opacity, 0 to 255.
fn histogram(pixels: &[u8], read: AlphaRead) -> [u32; 256] {
    let mut histogram = [0; 256];
    for texel in pixels.chunks_exact(4) {
        let value = texel[read.channel.min(3)];
        histogram[usize::from(if read.invert { 255 - value } else { value })] += 1;
    }
    histogram
}

/// Whether a texel of opacity `value` is kept at `cutoff`, as the shader
/// tests it (cut when under).
fn kept(value: usize, cutoff: f32) -> bool {
    value as f32 / 255.0 >= cutoff
}

/// The share of texels kept at `cutoff`.
fn kept_share(histogram: &[u32; 256], total: u32, cutoff: f32) -> f32 {
    let kept: u32 = (0..256)
        .filter(|&value| kept(value, cutoff))
        .map(|value| histogram[value])
        .sum();
    kept as f32 / total as f32
}

/// What a level's opacity is scaled by so that `cutoff` keeps `share` of
/// its texels: the cutoff over the opacity that `share` of them reach.
/// A share all or nothing keeps 1, as nothing is gained.
fn scale_keeping(histogram: &[u32; 256], total: u32, share: f32, cutoff: f32) -> f32 {
    if share <= 0.0 || share >= 1.0 || cutoff <= 0.0 {
        return 1.0;
    }
    let wanted = share * total as f32;
    let mut reached = 0;
    for value in (0..256).rev() {
        reached += histogram[value];
        if reached as f32 >= wanted {
            if value == 0 {
                return MOST_SCALE;
            }
            // From the bin's lower edge, so the texels at it are kept
            // whatever the rounding (and a little of filtering's spread).
            let reached = (value as f32 - 0.5) / 255.0;
            return (cutoff / reached).clamp(LEAST_SCALE, MOST_SCALE);
        }
    }
    1.0
}

/// Whether leaves are cut at the plain cutoff, as before their coverage
/// was kept (`AXCENITY_NO_LEAF_COVERAGE=1`), to compare in one build.
fn coverage_off() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os("AXCENITY_NO_LEAF_COVERAGE").is_some())
}

/// Which of a material's textures holds a leaf cut-out's opacity (in
/// [`MATERIAL_TEXTURES`](super::types::MATERIAL_TEXTURES) order: its
/// opacity map's, or its base colour's alpha), and how it's read, for an
/// item drawn as one: a Standard cut-out with translucency, which the
/// shader cuts at a fixed threshold (`far_cut_threshold`). `None` for
/// anything else, fences and railings among them.
pub(super) fn leaf_alpha(maps: &MapsUniform, item: &DrawItem) -> Option<(usize, AlphaRead)> {
    let cutoff = item.material.alpha_cutoff;
    let leaf = maps.shading[0] == SHADING_STANDARD && maps.shading[1] > 0.0;
    if !leaf || coverage_off() || cutoff <= 0.0 || cutoff >= 1.0 {
        return None;
    }
    let own_map = maps.settings[3] > 0.5;
    let channel = if own_map {
        (0..4)
            .find(|&channel| maps.opacity[channel] > 0.5)
            .unwrap_or(0)
    } else {
        3
    };
    let read = AlphaRead {
        channel,
        invert: own_map && maps.invert[3] > 0.5,
        cutoff,
    };
    Some((if own_map { 6 } else { 0 }, read))
}

/// [`Coverage::scales`] as the shader reads them (`Maps::coverage`) for
/// its texture on the GPU, whose largest level the texture quality may
/// have left out: level 0 is `texture`'s largest. All 1 without
/// `coverage`.
pub(super) fn shader_scales(coverage: Option<&Coverage>, texture: &GpuTexture) -> [[f32; 4]; 3] {
    let mut out = [[1.0; 4]; 3];
    let Some(coverage) = coverage else {
        return out;
    };
    // How many levels down from the full size the GPU's largest starts.
    let (mut width, mut skip) = (coverage.width.max(1), 0);
    while width > texture.base.0.max(1) && skip < COVERAGE_LEVELS {
        width = (width / 2).max(1);
        skip += 1;
    }
    for (level, scale) in out.as_flattened_mut().iter_mut().enumerate() {
        *scale = coverage.scales[(level + skip).min(COVERAGE_LEVELS - 1)];
    }
    out
}

/// The coverage of each leaf texture met, worked out the first time it's
/// met (see the module's comment).
pub(super) struct CutOutLevels {
    jobs: TextureJobs<Coverage, AlphaRead>,
    known: FxHashMap<u64, Coverage>,
}

impl Default for CutOutLevels {
    fn default() -> Self {
        Self {
            jobs: TextureJobs::with_argument(
                "leaf cut-outs: coverage by level",
                |texture, read| coverage_of(texture, read),
            ),
            known: FxHashMap::default(),
        }
    }
}

impl CutOutLevels {
    /// `texture`'s coverage read as `read` says, if it's known. Otherwise
    /// it's worked out: on a thread of its own while frames are shown
    /// (`in_background`, unless `AXCENITY_RAY_TEXTURES_IN_FRAME` is set),
    /// `None` until it's done; or else here. A texture is measured at the
    /// cutoff it's first met with.
    pub(super) fn of(
        &mut self,
        texture: &Arc<dyn TextureSource>,
        read: AlphaRead,
        in_background: bool,
    ) -> Option<&Coverage> {
        let key = texture.key();
        if !self.known.contains_key(&key) {
            if in_background && jobs_on() {
                self.jobs.start_with(texture, read);
                return None;
            }
            self.known.insert(key, coverage_of(texture.as_ref(), read));
        }
        self.known.get(&key)
    }

    /// The keys of the textures whose coverage was worked out since last
    /// asked: their materials are made again.
    pub(super) fn arrived(&mut self) -> Vec<u64> {
        self.jobs
            .done()
            .into_iter()
            .map(|(key, coverage)| {
                self.known.insert(key, coverage);
                key
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALPHA: AlphaRead = AlphaRead {
        channel: 3,
        invert: false,
        cutoff: 0.5,
    };

    /// A needle atlas: 64² texels, a line a texel wide every 4 columns
    /// (a quarter covered), whole on the line and clear off it.
    fn needles() -> Vec<u8> {
        (0..64 * 64)
            .flat_map(|index| [255, 255, 255, if index % 4 == 0 { 255 } else { 0 }])
            .collect()
    }

    #[test]
    fn a_needle_atlas_keeps_its_coverage_level_by_level() {
        let pixels = needles();
        let levels = super::super::gpu::mip_levels(64, 64, &pixels);
        let scales = scales_of(levels.iter().map(|(_, _, p)| p.as_ref()), 0, ALPHA);
        assert_eq!(scales[0], 1.0);
        // Two levels down every texel is the atlas's average, a quarter:
        // it's cut at a quarter, so it's kept whole (as the needles
        // cover a quarter of it, the most one level can keep of them).
        assert!((scales[2] - 2.0).abs() < 0.05, "{scales:?}");
        for level in 0..COVERAGE_LEVELS {
            let (_, _, pixels) = &levels[level.min(levels.len() - 1)];
            let histogram = histogram(pixels, ALPHA);
            let total = histogram.iter().sum();
            let at = (ALPHA.cutoff / scales[level]).min(1.0);
            let kept = kept_share(&histogram, total, at);
            assert!(
                kept >= 0.25 - 1e-3,
                "level {level} keeps {kept}: {scales:?}"
            );
        }
    }

    #[test]
    fn a_whole_or_clear_texture_keeps_its_scale_of_one() {
        let solid = vec![255u8; 16 * 16 * 4];
        let levels = super::super::gpu::mip_levels(16, 16, &solid);
        let scales = scales_of(levels.iter().map(|(_, _, p)| p.as_ref()), 0, ALPHA);
        assert_eq!(scales, [1.0; COVERAGE_LEVELS]);
    }

    #[test]
    fn levels_left_out_keep_one_and_those_past_the_last_keep_its_scale() {
        let pixels = needles();
        let levels = super::super::gpu::mip_levels(64, 64, &pixels);
        // As if the largest two were left out of the file.
        let scales = scales_of(levels.iter().map(|(_, _, p)| p.as_ref()), 2, ALPHA);
        assert_eq!(&scales[..3], &[1.0; 3]);
        // 64² has 7 levels; held from the 3rd, the 9th on keep the last.
        assert_eq!(scales[9], scales[8]);
        assert_eq!(scales[COVERAGE_LEVELS - 1], scales[8]);
    }
}
