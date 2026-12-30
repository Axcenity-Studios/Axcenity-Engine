//! Lamps' shadow views kept between frames.
//!
//! A spot light's view and each face of a point light's are drawn again
//! only where what they're drawn from has changed. A lamp that stays where
//! it is, with casters that stay where they are, keeps last frame's layer
//! of its shadow map, as the sun's far cascades keep theirs while they take
//! turns. Casters that move every frame (posed, or swaying in the wind) are
//! drawn every frame, over a kept copy of the still ones: the still casters
//! are drawn alone into [`KeptLayers`] when they change, and each frame that
//! layer is copied into the map and the moving casters drawn over it. A
//! shadow map keeps the nearest depth whatever the order, so that's the
//! same map as drawing them all.
//!
//! The sun's cascades are kept too (2026-12-30), without a second map: a
//! cascade whose matrix and still casters are as when its layer was drawn
//! keeps that layer if nothing in it moves, and otherwise draws again only
//! the part of the layer where its moving casters' shadows are now or were
//! when it was last drawn ([`plan_sun`], [`SunDraw::InPart`]): that part is
//! set back to the far depth and every caster reaching it is drawn into
//! it, through a scissor, which gives that part as a whole redraw would.
//! The rest of the layer holds only still casters, as before. A cascade
//! whose moving casters cover much of it (a windy forest) is drawn whole.
//!
//! What a view's still casters are is summed up as one number,
//! [`fingerprint`], kept with the layer ([`super::ShadowMap::drawn_from`]).
//! It holds everything the shadow shaders read (`vs_shadow`,
//! `vs_shadow_cut_out` and `fs_shadow_cut_out`), so a kept layer holds the
//! depths drawing it again would give.

use std::hash::{Hash, Hasher};

use glam::Mat4;
use rustc_hash::FxHasher;

use super::MeshKey;
use super::culling::Sphere;
use super::lighting::ViewCasters;
use super::types::InstanceRaw;

/// Whether lamps' shadow views are drawn again every frame, as they were
/// until 2026-11-26: `AXCENITY_NO_LAMP_SHADOW_KEEP` asks for it, to
/// measure what keeping them saves (`docs/rendering/lights.md`).
pub(super) fn redrawn_every_frame() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| std::env::var_os("AXCENITY_NO_LAMP_SHADOW_KEEP").is_some())
}

/// Whether the sun's cascades are drawn again every frame even while
/// nothing in them moves, as they were until 2026-12-30:
/// `AXCENITY_NO_SUN_SHADOW_KEEP` asks for it, to measure what keeping them
/// saves (`docs/rendering/shadows.md`).
pub(super) fn sun_redrawn_every_frame() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| std::env::var_os("AXCENITY_NO_SUN_SHADOW_KEEP").is_some())
}

/// Whether `AXCENITY_SHADOW_MOVERS=1` asks for the shadow casters that
/// count as moving to be printed now (every 2 seconds): how many and why,
/// the biggest with their mesh, centre and radius, and what each sun
/// cascade did (to find what keeps a cascade from being kept or drawn in
/// part).
pub(super) fn movers_due() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    if !*ASKED.get_or_init(|| std::env::var_os("AXCENITY_SHADOW_MOVERS").is_some_and(|v| v == "1"))
    {
        return false;
    }
    let mut last = LAST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let due = last.is_none_or(|at| at.elapsed().as_secs_f32() >= 2.0);
    if due {
        *last = Some(std::time::Instant::now());
    }
    due
}

/// What a sun cascade does with its layer this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SunDraw {
    /// Draws every caster into the layer, cleared first.
    All,
    /// Nothing in it changed or moves: the layer is kept as it is.
    Kept,
    /// Sets this rectangle of the layer (texels: left, top, right,
    /// bottom) back to the far depth and draws the casters reaching it
    /// there, through a scissor: where its moving casters' shadows are and
    /// were.
    InPart([u32; 4]),
}

/// What a sun cascade's layer was last drawn from: its still casters'
/// [`fingerprint`] (with the matrix), and the rectangle its moving
/// casters' shadows were drawn in, if it had any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SunKept {
    pub(super) print: u64,
    pub(super) moving: Option<[u32; 4]>,
}

/// The most of a cascade's layer, as a share of its texels, that's drawn
/// again in part: past it the whole layer is drawn.
pub(super) const IN_PART_MOST: f32 = 0.4;

/// What a sun cascade does this frame (see [`SunDraw`]), from its still
/// casters' fingerprint (`print`, `None` to draw everything), the
/// rectangle its moving casters' shadows fall in now (`moving`) and what
/// its layer was last drawn from (`kept`, which becomes this frame's), in
/// a map `size` texels across.
pub(super) fn plan_sun(
    kept: &mut Option<SunKept>,
    print: Option<u64>,
    moving: Option<[u32; 4]>,
    size: u32,
) -> SunDraw {
    let Some(print) = print else {
        *kept = None;
        return SunDraw::All;
    };
    let before = kept.replace(SunKept { print, moving });
    match before {
        Some(before) if before.print == print => match union(before.moving, moving) {
            None => SunDraw::Kept,
            Some(part) if area(part) as f32 <= IN_PART_MOST * (size as f32).powi(2) => {
                SunDraw::InPart(part)
            }
            Some(_) => SunDraw::All,
        },
        _ => SunDraw::All,
    }
}

pub(super) fn area([left, top, right, bottom]: [u32; 4]) -> u64 {
    u64::from(right.saturating_sub(left)) * u64::from(bottom.saturating_sub(top))
}

pub(super) fn union(a: Option<[u32; 4]>, b: Option<[u32; 4]>) -> Option<[u32; 4]> {
    match (a, b) {
        (Some(a), Some(b)) => Some([
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]),
        (a, b) => a.or(b),
    }
}

/// The texels of a `size`-texel layer drawn with `matrix` (an orthographic
/// cascade's) that a caster in `sphere` can cast on, as left, top, right
/// and bottom, two texels wider each way than its sphere; `None` if it
/// reaches none of them.
pub(super) fn sphere_texels(matrix: Mat4, (center, radius): Sphere, size: u32) -> Option<[u32; 4]> {
    let clip = matrix * center.extend(1.0);
    let reach = glam::Vec2::new(
        matrix.row(0).truncate().length(),
        matrix.row(1).truncate().length(),
    ) * radius;
    let size_f = size as f32;
    // Clip x from -1 (left) to 1, y from 1 (top) to -1.
    let left = ((clip.x - reach.x) * 0.5 + 0.5) * size_f - 2.0;
    let right = ((clip.x + reach.x) * 0.5 + 0.5) * size_f + 2.0;
    let top = (0.5 - (clip.y + reach.y) * 0.5) * size_f - 2.0;
    let bottom = (0.5 - (clip.y - reach.y) * 0.5) * size_f + 2.0;
    let held = |v: f32| v.clamp(0.0, size_f);
    let rect = [
        held(left.floor()) as u32,
        held(top.floor()) as u32,
        held(right.ceil()) as u32,
        held(bottom.ceil()) as u32,
    ];
    (rect[0] < rect[2] && rect[1] < rect[3]).then_some(rect)
}

/// The rectangle a sun view's moving casters (the groups after
/// `view.still_groups`) and where plants are bent (`view.bent`) cast on in
/// its layer, if they cast on any.
pub(super) fn moving_texels(matrix: Mat4, view: &ViewCasters, size: u32) -> Option<[u32; 4]> {
    let first = view
        .groups
        .get(view.still_groups)
        .map_or(view.spheres.len(), |(_, range)| range.start as usize);
    (view.spheres[first.min(view.spheres.len())..].iter())
        .chain(&view.bent)
        .filter_map(|sphere| sphere_texels(matrix, *sphere, size))
        .fold(None, |all, rect| union(all, Some(rect)))
}

/// The view's casters that can cast on `part` of its layer (texels, see
/// [`SunDraw::InPart`]), grouped as before.
pub(super) fn casters_reaching(
    view: &ViewCasters,
    matrix: Mat4,
    part: [u32; 4],
    size: u32,
) -> ViewCasters {
    let all: Vec<&InstanceRaw> = view.instances.iter().flatten().collect();
    let reaches = |sphere: Sphere| {
        sphere_texels(matrix, sphere, size).is_some_and(|rect| {
            rect[0] < part[2] && part[0] < rect[2] && rect[1] < part[3] && part[1] < rect[3]
        })
    };
    let mut kept = ViewCasters::default();
    let mut instances = Vec::new();
    for (index, (group, range)) in view.groups.iter().enumerate() {
        let start = instances.len() as u32;
        let range = range.start as usize..range.end as usize;
        for (raw, &sphere) in all[range.clone()].iter().zip(&view.spheres[range]) {
            if reaches(sphere) {
                instances.push(**raw);
                kept.spheres.push(sphere);
            } else {
                kept.left_out += 1;
            }
        }
        let end = instances.len() as u32;
        if end > start {
            kept.groups.push((*group, start..end));
        }
        if index + 1 == view.still_groups {
            kept.still_groups = kept.groups.len();
        }
    }
    kept.left_out += view.left_out;
    kept.instances = vec![instances];
    kept
}

/// How many frames a mesh whose corners were written over (cloth, a rope)
/// counts as moving after ([`super::lighting::Movers::lately`]): a cloth
/// that settles, or one simulated less often than the frames are drawn,
/// doesn't flip between still and moving, which draws a cascade whole
/// each time.
pub(super) const BENT_FOR: u64 = 30;

/// Whether a caster's shadow moves every frame: it's posed (its corners
/// are worked out each frame; `skin`'s second number is 1, or pending), or
/// it sways while the wind blows (`windy`: it moves with the clock).
pub(super) fn moves(raw: &InstanceRaw, windy: bool) -> bool {
    let posed = raw.skin[1] != 0 && !super::foliage::at_rest_with_data(raw.skin[1]);
    posed || (windy && raw.sway[2] > 0.0)
}

/// A lamp map's still casters, drawn alone, layer by layer (made with the
/// map's size and layers).
pub(super) struct KeptLayers {
    pub(super) texture: wgpu::Texture,
    pub(super) layers: Vec<wgpu::TextureView>,
    /// The fingerprint each layer was drawn from, `None` for one not
    /// drawn yet.
    pub(super) drawn_from: Vec<Option<u64>>,
    /// Its depth texture's size, counted with the map's.
    pub(super) bytes: u64,
}

/// What one lamp view does with its layer this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LampDraw {
    /// Draws every caster into the layer: a cascade, or a lamp's view
    /// while they're asked to be drawn every frame.
    All,
    /// Nothing changed: the layer is kept as it is.
    Kept,
    /// Draws its still casters into the layer (it has no moving ones).
    Still,
    /// Copies its kept still casters into the layer and draws the moving
    /// ones over them, first drawing the still casters into the kept layer
    /// if `still` (they changed, or weren't drawn there yet).
    Over { still: bool },
}

/// What a lamp layer's view does this frame, from its still casters'
/// fingerprint (`print`, `None` to draw everything) and whether it has
/// moving casters; `layer` and `kept` are what the layer and its kept copy
/// were last drawn from, and become this frame's.
pub(super) fn plan(
    layer: &mut Option<u64>,
    kept: &mut Option<u64>,
    print: Option<u64>,
    moving: bool,
) -> LampDraw {
    match (print, moving) {
        (None, _) => {
            *layer = None;
            LampDraw::All
        }
        (Some(print), false) if *layer == Some(print) => LampDraw::Kept,
        (Some(print), false) => {
            *layer = Some(print);
            LampDraw::Still
        }
        (Some(print), true) => {
            *layer = None;
            let still = *kept != Some(print);
            *kept = Some(print);
            LampDraw::Over { still }
        }
    }
}

/// What each of a lamp `map`'s views does with its layer this frame (see
/// [`plan`]; `prints` and `moving` are per view, in layer order), making
/// the map's [`KeptLayers`] the first time a view has moving casters. They
/// last as long as the map.
pub(super) fn plan_layers<S>(
    device: &wgpu::Device,
    map: Option<&mut super::ShadowMap<S>>,
    prints: &[Option<u64>],
    moving: &[bool],
) -> Vec<LampDraw> {
    let Some(map) = map else {
        return Vec::new();
    };
    let over = prints
        .iter()
        .zip(moving)
        .any(|(print, moving)| print.is_some() && *moving);
    if over && map.kept.is_none() {
        let size = map.texture.size();
        let (texture, _, layers) = super::gpu::create_shadow_layers(
            device,
            "kept lamp shadows",
            (size.width, size.depth_or_array_layers),
            true,
        );
        map.kept = Some(KeptLayers {
            texture,
            drawn_from: vec![None; layers.len()],
            layers,
            bytes: map.bytes,
        });
    }
    let mut unkept = None;
    let views = prints.iter().zip(moving).enumerate();
    views
        .map(|(layer, (print, moving))| {
            let kept = match &mut map.kept {
                Some(kept) => &mut kept.drawn_from[layer],
                None => &mut unkept,
            };
            plan(&mut map.drawn_from[layer], kept, *print, *moving)
        })
        .collect()
}

/// What a lamp's shadow view's still casters are, as one number (the
/// groups before `view.still_groups`; the moving ones after are drawn
/// every frame).
///
/// It sums up the view's `matrix`, and group by group its mesh (`mesh`
/// gives an uploaded mesh's [`MeshSource::version`], `None` while it's
/// still to come) and the material it's drawn through (`material` gives a
/// cut-out's [`GpuMaterial::serial`], which a material's binding made
/// again changes), then each caster's values the shadow shaders read: its
/// place, opacity, shadow share, cutoff, pose and sway. A caster's colour
/// and the rest of its surface aren't read, so a lamp's flame changing
/// colour doesn't draw its shadows again.
///
/// [`MeshSource::version`]: crate::MeshSource::version
/// [`GpuMaterial::serial`]: super::GpuMaterial::serial
pub(super) fn fingerprint(
    matrix: Mat4,
    view: &ViewCasters,
    mesh: impl Fn(MeshKey) -> Option<u64>,
    material: impl Fn(u32) -> u64,
) -> u64 {
    let mut hasher = FxHasher::default();
    hasher.write(bytemuck::cast_slice(&matrix.to_cols_array()));
    let still = &view.groups[..view.still_groups];
    for ((key, cut_out), range) in still {
        key.hash(&mut hasher);
        mesh(*key).hash(&mut hasher);
        cut_out.map(&material).hash(&mut hasher);
        (range.start, range.end).hash(&mut hasher);
    }
    let casters = still.last().map_or(0, |(_, range)| range.end as usize);
    for raw in view.instances.iter().flatten().take(casters) {
        hasher.write(bytemuck::cast_slice(&raw.model));
        hasher.write(bytemuck::cast_slice(&[
            raw.base_color_opacity[3],
            raw.emissive_fade[3],
            raw.surface[2],
        ]));
        hasher.write(bytemuck::cast_slice(&raw.skin));
        hasher.write(bytemuck::cast_slice(&raw.sway));
    }
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cascade_is_drawn_again_only_where_its_moving_casters_are_and_were() {
        let mut kept = None;
        let mut step = |print, moving| plan_sun(&mut kept, print, moving, 1000);
        // A new layer is drawn whole, then kept while nothing moves.
        assert_eq!(step(Some(1), None), SunDraw::All);
        assert_eq!(step(Some(1), None), SunDraw::Kept);
        // Something moves in: drawn again where it is, then where it is
        // and was.
        assert_eq!(
            step(Some(1), Some([10, 10, 20, 20])),
            SunDraw::InPart([10, 10, 20, 20])
        );
        assert_eq!(
            step(Some(1), Some([15, 12, 25, 22])),
            SunDraw::InPart([10, 10, 25, 22])
        );
        // It stops (or goes): drawn once where it was, then kept.
        assert_eq!(step(Some(1), None), SunDraw::InPart([15, 12, 25, 22]));
        assert_eq!(step(Some(1), None), SunDraw::Kept);
        // Moving over much of the layer: drawn whole.
        assert_eq!(step(Some(1), Some([0, 0, 800, 800])), SunDraw::All);
        // A still caster changed, or keeping is off: drawn whole.
        assert_eq!(step(Some(2), Some([10, 10, 20, 20])), SunDraw::All);
        assert_eq!(step(None, None), SunDraw::All);
        assert_eq!(step(Some(2), None), SunDraw::All);
    }

    #[test]
    fn a_spheres_texels_hold_its_shadow_and_two_more_each_way() {
        // A cascade 100 units across round the origin, 1000 texels.
        let matrix = Mat4::from_scale(glam::Vec3::new(0.02, 0.02, 0.01));
        let at =
            |x: f32, y: f32, r: f32| sphere_texels(matrix, (glam::Vec3::new(x, y, 0.0), r), 1000);
        // 1 unit round at the middle: 10 texels each way, and 2 more.
        assert_eq!(at(0.0, 0.0, 1.0), Some([488, 488, 512, 512]));
        // Up in the world is up the layer: lower rows (a texel either way
        // for rounding).
        let [left, top, right, bottom] = at(0.0, 40.0, 1.0).unwrap();
        assert_eq!((left, right), (488, 512));
        assert!(
            (87..=88).contains(&top) && (112..=113).contains(&bottom),
            "{top} {bottom}"
        );
        // Held to the layer, and none at all off it.
        assert_eq!(at(-50.0, 0.0, 1.0), Some([0, 488, 12, 512]));
        assert_eq!(at(80.0, 0.0, 1.0), None);
    }

    #[test]
    fn a_layer_is_drawn_again_only_where_its_still_casters_changed() {
        let (mut layer, mut kept) = (None, None);
        let mut step = |print, moving| plan(&mut layer, &mut kept, print, moving);
        // A new layer draws its still casters, then keeps them.
        assert_eq!(step(Some(1), false), LampDraw::Still);
        assert_eq!(step(Some(1), false), LampDraw::Kept);
        assert_eq!(step(Some(2), false), LampDraw::Still);
        // Something moving comes in: the still casters are drawn alone
        // once, and the moving ones over a copy of them every frame.
        assert_eq!(step(Some(2), true), LampDraw::Over { still: true });
        assert_eq!(step(Some(2), true), LampDraw::Over { still: false });
        assert_eq!(step(Some(3), true), LampDraw::Over { still: true });
        // It goes: the layer holds the moving casters' depth, so it's
        // drawn again once, then kept.
        assert_eq!(step(Some(3), false), LampDraw::Still);
        assert_eq!(step(Some(3), false), LampDraw::Kept);
        // Drawn every frame when asked, and drawn again after.
        assert_eq!(step(None, false), LampDraw::All);
        assert_eq!(step(Some(3), false), LampDraw::Still);
    }
}
