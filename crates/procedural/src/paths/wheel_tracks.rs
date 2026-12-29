//! Wheel tracks (`WheelTracks`): a dirt or gravel road worn into two ruts
//! where the wheels run, as a farm track is, with the ground's own grass
//! left between and beside them. Apply paints the road's layer fully in
//! the ruts, their edges ragged and wandering from place to place, and
//! hardly at all between them, so the strip keeps the field's own turf
//! (its ground's colour, and a GrassLayer growing by it,
//! [`LayerThreshold`](crate::paths)) but for bare patches here and there
//! that don't repeat along the road; and sinks the ruts into the ground.

use axcenity_core::units::METRES_PER_UNIT;
use axcenity_terrain::noise::{Noise, smoothstep};
use glam::Vec2;

/// `metres` in units.
const fn m(metres: f32) -> f32 {
    metres / METRES_PER_UNIT as f32
}

/// Units from the middle to each rut's middle: wheels 1.64 m apart, as a
/// car's or a pickup's are.
pub const TRACK_HALF: f32 = m(0.82);
/// Units from a rut's middle to its edge: 0.5 m wide, a tyre and the
/// wander of the wheels in it.
pub const RUT_HALF: f32 = m(0.25);
/// Units over which a rut's edge fades into the ground beside it.
const RUT_FADE: f32 = m(0.12);
/// How far a rut's edge goes in and out from place to place, a share of
/// [`RUT_HALF`].
const RAGGED: f32 = 0.45;
/// Units the ruts wander in and out together over a few metres, as the
/// wheels that wore them did.
const WANDER: f32 = m(0.06);
/// Units a rut sinks below the ground between and beside the ruts, on
/// top of the road's `Dip`.
pub const RUT_SINK: f32 = m(0.07);
/// The share of the road's layer worn into the strip between the ruts,
/// give or take [`MIDDLE_PATCHES`] from place to place: little, so the
/// strip stays the field's own green turf (the ground under it keeps its
/// colour, and grass growing by its usual 0.3 threshold grows fully)...
const MIDDLE_WORN: f32 = 0.12;
const MIDDLE_PATCHES: f32 = 0.08;
/// ...but for bare patches here and there, where the patch noise rises
/// past [`BARE_FROM`]: worn through to soil in their middles.
const BARE_FROM: f32 = 0.1;
const BARE_FULL: f32 = 0.35;
/// The share worn just outside a rut, and the units past its edge over
/// which that eases to none.
const OUTSIDE_WORN: f32 = 0.5;
const OUTSIDE_WEAR: f32 = m(0.35);
const SEED: u64 = 0x2_7EAC_C500_0001;

/// 0 to 1: how much of a rut's depth the ground `away` units from the
/// road's middle has (the same all along, so Apply keeps the ground under
/// it smooth).
pub fn rut(away: f32) -> f32 {
    1.0 - smoothstep(
        RUT_HALF * 0.5,
        RUT_HALF + RUT_FADE,
        (away - TRACK_HALF).abs(),
    )
}

/// How far the grass between the ruts is mown short (cropped by the
/// vehicles' undersides and by stock along the track): to 40% of its
/// height across the middle, easing to none at the ruts' edges and just
/// past them.
const MIDDLE_MOWN: f32 = 0.6;
const OUTSIDE_MOWN: f32 = 0.35;

/// 0 to 1: how far the grass `away` units from the road's middle is mown
/// (the terrain's mown grass): [`MIDDLE_MOWN`] between the ruts, nothing
/// in them, and [`OUTSIDE_MOWN`] just outside them easing to none over
/// one and a half times [`OUTSIDE_WEAR`].
pub fn mown(away: f32) -> f32 {
    let from = (away - TRACK_HALF).abs();
    let edge = RUT_HALF + RUT_FADE;
    if away < TRACK_HALF {
        MIDDLE_MOWN * smoothstep(RUT_HALF, edge + RUT_FADE, from)
    } else {
        OUTSIDE_MOWN * (1.0 - smoothstep(edge, edge + 1.5 * OUTSIDE_WEAR, from))
    }
}

/// 0 to 1: how much of the road's layer is worn into the ground `away`
/// units from its middle at world `at` (X, Z): all of it in the ruts, out
/// to their ragged edges, little between them but for bare patches here
/// and there, and less and less beside them.
pub fn worn(away: f32, at: Vec2) -> f32 {
    let noise = Noise::new(SEED);
    let ragged = noise
        .fbm(at.x / m(0.4), at.y / m(0.4), 3, 0.55, 2.0)
        .clamp(-1.0, 1.0);
    let wander = noise.offset(1).get(at.x / m(6.0), at.y / m(6.0));
    let patches = noise
        .offset(2)
        .fbm(at.x / m(1.2), at.y / m(1.2), 3, 0.5, 2.0)
        .clamp(-1.0, 1.0);
    let edge = RUT_HALF * (1.0 + RAGGED * ragged);
    let from = (away - TRACK_HALF - wander * WANDER).abs();
    let in_rut = 1.0 - smoothstep(edge, edge + RUT_FADE, from);
    let beside = if away < TRACK_HALF {
        let bare = noise
            .offset(3)
            .fbm(at.x / m(0.9), at.y / m(0.9), 3, 0.5, 2.0)
            .clamp(-1.0, 1.0);
        let bare = smoothstep(BARE_FROM, BARE_FULL, bare);
        (MIDDLE_WORN + MIDDLE_PATCHES * patches).max(bare)
    } else {
        OUTSIDE_WORN * (1.0 - smoothstep(edge, edge + OUTSIDE_WEAR, from)) * (0.8 + 0.2 * patches)
    };
    in_rut.max(beside).clamp(0.0, 1.0)
}
