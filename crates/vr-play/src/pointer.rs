//! A teleport being pointed, drawn (VR play, VR5): the arc from the
//! wearer's hand as a thin beam of light, and a marker on the ground
//! where their feet would land, a ring with an arrow the way they would
//! face. Blue where they can go, red where they can't. Built from the
//! engine's own shapes, glowing so the game's lighting doesn't hide them,
//! and casting no shadows.

use axcenity_render::glam::{Mat4, Quat, Vec3};
use axcenity_render::{DrawItem, Material, Shape};

use super::UNITS_PER_METRE;
use super::moving::Pointed;

/// The beam's and the marker's light where the wearer can go, and where
/// they can't.
const OPEN: [f32; 3] = [0.25, 0.7, 1.0];
const SHUT: [f32; 3] = [1.0, 0.16, 0.1];
/// How brightly they glow.
const GLOW: f32 = 2.2;

/// How thick the beam is, in metres from its middle.
const BEAM: f32 = 0.006;
/// The marker's ring: its radius and how thick its rim is, in metres.
const RING: f32 = 0.3;
const RIM: f32 = 0.02;
/// How many straight pieces the ring is drawn in.
const RING_PIECES: usize = 20;
/// How far over the ground the marker lies, in metres, so it doesn't
/// flicker with it.
const OVER: f32 = 0.015;

/// Draw ids for the pieces, so the renderer knows each from frame to
/// frame. Nothing `scene` hashes lands on them by more than chance.
const FIRST_ID: u64 = 0x5652_506F_696E_0000;

/// A rounded bar of light from `from` to `to` (units), `radius` metres
/// thick.
fn bar(from: Vec3, to: Vec3, radius: f32, color: [f32; 3], id: u64) -> DrawItem {
    let along = to - from;
    let length = along.length();
    // The engine's cylinder lies along X, one unit long and wide.
    let turn = if length > 1e-5 {
        Quat::from_rotation_arc(Vec3::X, along / length)
    } else {
        Quat::IDENTITY
    };
    let wide = 2.0 * radius * UNITS_PER_METRE;
    DrawItem {
        shape: Shape::Cylinder,
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(length.max(1e-5), wide, wide),
            turn,
            (from + to) * 0.5,
        ),
        material: Material {
            base_color: [0.0; 3],
            emissive: color.map(|channel| channel * GLOW),
            roughness: 1.0,
            ..Material::default()
        },
        uv_tile: 0.0,
        casts_shadow: false,
        id,
        cull_distance: 0.0,
        lod_bias: 1.0,
        skin: None,
        sway: None,
        decal_role: Default::default(),
        weather: Default::default(),
    }
}

/// The light of a hand's pointer at the game's screen UI.
const POINTER: [f32; 3] = [0.8, 0.92, 1.0];

/// A pointer's beam from `from` to `to` (units): what a hand aims at the
/// game's screen UI with (`panel.rs`).
pub(crate) fn beam(from: Vec3, to: Vec3) -> DrawItem {
    bar(from, to, BEAM * 0.7, POINTER, FIRST_ID + 0x1000)
}

/// The pieces of a pointed teleport: the arc, then the marker's ring and
/// its arrow. One whose points aren't numbers draws nothing.
pub(crate) fn pointer_items(pointed: &Pointed) -> Vec<DrawItem> {
    let numbers = pointed.path.iter().all(|point| point.is_finite())
        && pointed.point.is_finite()
        && pointed.facing.is_finite();
    if !numbers {
        return Vec::new();
    }
    let color = if pointed.open { OPEN } else { SHUT };
    let mut items = Vec::new();
    let mut id = FIRST_ID;
    let mut add = |from: Vec3, to: Vec3, radius: f32| {
        id += 1;
        items.push(bar(from, to, radius, color, id));
    };
    for pair in pointed.path.windows(2) {
        add(pair[0], pair[1], BEAM);
    }
    // The marker, flat on the ground where the arc ends.
    let middle = pointed.point + Vec3::Y * (OVER * UNITS_PER_METRE);
    let radius = RING * UNITS_PER_METRE;
    let rim = |piece: usize| {
        let angle = piece as f32 / RING_PIECES as f32 * std::f32::consts::TAU;
        middle + Vec3::new(angle.sin(), 0.0, angle.cos()) * radius
    };
    for piece in 0..RING_PIECES {
        add(rim(piece), rim(piece + 1), RIM * 0.5);
    }
    // The arrow: a shaft from the middle to the rim the way the wearer
    // would face, and two barbs back from its tip.
    let ahead = Vec3::new(-pointed.facing.sin(), 0.0, -pointed.facing.cos());
    let aside = Vec3::new(ahead.z, 0.0, -ahead.x);
    let tip = middle + ahead * (radius * 1.25);
    add(middle - ahead * (radius * 0.35), tip, RIM * 0.5);
    for side in [-1.0, 1.0] {
        let barb = tip - ahead * (radius * 0.45) + aside * (side * radius * 0.35);
        add(tip, barb, RIM * 0.5);
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pointed(open: bool, facing: f32) -> Pointed {
        Pointed {
            path: vec![
                Vec3::new(0.0, 4.0, 0.0),
                Vec3::new(0.0, 4.5, -3.0),
                Vec3::new(0.0, 3.0, -6.0),
                Vec3::new(0.0, 0.0, -9.0),
            ],
            point: Vec3::new(0.0, 0.0, -9.0),
            facing,
            open,
        }
    }

    /// The two ends of a bar.
    fn ends(item: &DrawItem) -> (Vec3, Vec3) {
        (
            item.transform.transform_point3(Vec3::new(-0.5, 0.0, 0.0)),
            item.transform.transform_point3(Vec3::new(0.5, 0.0, 0.0)),
        )
    }

    #[test]
    fn the_arc_runs_from_the_hand_to_a_ring_with_an_arrow_the_way_to_face() {
        let items = pointer_items(&pointed(true, 0.0));
        // Three pieces of arc, the ring, and the arrow's shaft and barbs.
        assert_eq!(items.len(), 3 + RING_PIECES + 3);
        let (from, to) = ends(&items[0]);
        assert!(from.distance(Vec3::new(0.0, 4.0, 0.0)) < 1e-4);
        assert!(to.distance(Vec3::new(0.0, 4.5, -3.0)) < 1e-4);
        // The ring is round the landing, a little over the ground.
        let over = OVER * UNITS_PER_METRE;
        for item in &items[3..3 + RING_PIECES] {
            let (from, _) = ends(item);
            let across = Vec3::new(from.x, 0.0, from.z + 9.0).length();
            assert!((across - RING * UNITS_PER_METRE).abs() < 1e-3, "{across}");
            assert!((from.y - over).abs() < 1e-4);
        }
        // Facing 0 is toward -Z: the shaft's tip is past the rim there.
        let (_, tip) = ends(&items[3 + RING_PIECES]);
        assert!(tip.x.abs() < 1e-4 && tip.z < -9.0 - RING * UNITS_PER_METRE);
        // Turned a quarter to the left it points along -X.
        let left = pointer_items(&pointed(true, std::f32::consts::FRAC_PI_2));
        let (_, tip) = ends(&left[3 + RING_PIECES]);
        assert!(tip.x < -RING * UNITS_PER_METRE && (tip.z + 9.0).abs() < 1e-3);
        // Every piece glows, casts no shadow and has an id of its own.
        let mut ids: Vec<u64> = items.iter().map(|item| item.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), items.len());
        assert!(items.iter().all(|item| !item.casts_shadow));
        assert!(items.iter().all(|item| item.material.emissive[2] > 1.0));
    }

    #[test]
    fn where_nobody_can_stand_it_is_red_and_bad_numbers_draw_nothing() {
        let shut = pointer_items(&pointed(false, 0.0));
        assert!(
            shut.iter()
                .all(|item| item.material.emissive[0] > item.material.emissive[2] * 4.0)
        );
        let mut bad = pointed(true, 0.0);
        bad.path[1].y = f32::NAN;
        assert!(pointer_items(&bad).is_empty());
    }
}
