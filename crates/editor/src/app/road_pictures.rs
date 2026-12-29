//! The Roads panel's pictures, in the look of the Floor Plan panel's
//! (`option_pictures.rs`): each kind of road is a small block of ground
//! seen from the front right, grass on top and soil down its sides, with
//! the road running across it, and each roadside choice is a short stretch
//! of a road's edge with the barrier, light or posts standing beside it.
//!
//! They're drawn from each kind's own settings (its width, surface, curbs,
//! sidewalks, lines and median, `PathPreset::properties`) and the roadside
//! kinds the engine lays (`procedural::road_props`), so a road looks in its
//! picture as it's laid. Sizes across are eased toward the middle so a
//! trail and a highway both read on a card, and paint is spaced closer
//! than on a real road so a dash shows.

use axcenity_procedural::PathPreset;
use axcenity_procedural::road_props::{
    Barrier, Delineators, Gantries, Lights, Mileposts, Poles, RoadsideFence,
};
use axcenity_render::glam::Vec3;
use egui::{Color32, Painter, Pos2, Rect, Stroke};

use super::option_pictures::Scene;
use super::*;

// The pictures' own colours: illustrations, the same in either theme.
pub(super) const GRASS: Color32 = Color32::from_rgb(104, 146, 62);
pub(super) const GRASS_DARK: Color32 = Color32::from_rgb(74, 112, 44);
pub(super) const SOIL: Color32 = Color32::from_rgb(124, 90, 60);
const ASPHALT: Color32 = Color32::from_rgb(84, 86, 90);
const CONCRETE: Color32 = Color32::from_rgb(192, 188, 180);
const JOINT: Color32 = Color32::from_rgb(140, 136, 128);
const CURB: Color32 = Color32::from_rgb(214, 212, 206);
const WALK: Color32 = Color32::from_rgb(204, 198, 186);
const SETTS: [Color32; 3] = [
    Color32::from_rgb(132, 128, 120),
    Color32::from_rgb(114, 110, 104),
    Color32::from_rgb(148, 142, 132),
];
const GRAVEL: Color32 = Color32::from_rgb(166, 156, 140);
const GRAVEL_DARK: Color32 = Color32::from_rgb(124, 116, 104);
/// The trodden earth edging a dirt or gravel band, so it stands out from
/// the grass at a glance.
const RIM: Color32 = Color32::from_rgb(92, 70, 46);
const DIRT: Color32 = Color32::from_rgb(196, 154, 102);
const DIRT_WORN: Color32 = Color32::from_rgb(148, 104, 64);
const BOARDS: [Color32; 3] = [
    Color32::from_rgb(176, 136, 94),
    Color32::from_rgb(160, 122, 84),
    Color32::from_rgb(188, 148, 104),
];
const UNDER_BOARDS: Color32 = Color32::from_rgb(70, 56, 42);
const BALLAST: Color32 = Color32::from_rgb(150, 148, 142);
const CONCRETE_TIE: Color32 = Color32::from_rgb(186, 182, 174);
const WOOD_TIE: Color32 = Color32::from_rgb(82, 64, 48);
const YELLOW: Color32 = Color32::from_rgb(242, 194, 42);
const WHITE: Color32 = Color32::from_rgb(240, 240, 234);
const STEEL: Color32 = Color32::from_rgb(172, 178, 186);
const STEEL_DARK: Color32 = Color32::from_rgb(108, 114, 122);
const JERSEY: Color32 = Color32::from_rgb(204, 200, 190);
const LAMP: Color32 = Color32::from_rgb(255, 226, 160);
const IRON: Color32 = Color32::from_rgb(44, 44, 48);
const BAND: Color32 = Color32::from_rgb(176, 186, 198);
const ORANGE: Color32 = Color32::from_rgb(238, 100, 26);
const POST_YELLOW: Color32 = Color32::from_rgb(242, 192, 32);
const POLE_WOOD: Color32 = Color32::from_rgb(112, 86, 62);
const ARM_WOOD: Color32 = Color32::from_rgb(138, 118, 94);
const POLE_CONCRETE: Color32 = Color32::from_rgb(182, 180, 174);
const INSULATOR: Color32 = Color32::from_rgb(222, 226, 228);
const TRANSFORMER: Color32 = Color32::from_rgb(150, 160, 156);
const MILEPOST_GREEN: Color32 = Color32::from_rgb(0, 106, 64);
const WIRE: Color32 = Color32::from_rgb(52, 54, 58);

/// From the front right and above, lit from the back left: as the Floor
/// Plan panel's roofs are, from a little higher, so a road's top shows.
fn scene() -> Scene {
    Scene::new(Vec3::new(0.72, 0.85, 1.0), Vec3::new(-0.35, 1.0, 0.6))
}

/// 0 to 1, the same for the same `seed`.
pub(super) fn noise(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    (x & 0xFFFF) as f32 / 65535.0
}

/// A block of ground from `x0` to `x1` across and `z0` to `z1` along, its
/// grass top at 0 and soil down to `-deep`.
pub(super) fn ground(scene: &mut Scene, (x0, x1): (f32, f32), (z0, z1): (f32, f32), deep: f32) {
    scene.layer = 0.0;
    let lip = (deep * 0.14).max(0.5);
    scene.cuboid(Vec3::new(x0, -deep, z0), Vec3::new(x1, -lip, z1), SOIL);
    scene.cuboid(Vec3::new(x0, -lip, z0), Vec3::new(x1, 0.0, z1), GRASS);
}

/// A flat mark from `x0` to `x1` across and `z0` to `z1` along, lying at
/// `y`.
fn mark(scene: &mut Scene, (x0, x1): (f32, f32), (z0, z1): (f32, f32), y: f32, color: Color32) {
    scene.mark(
        vec![
            Vec3::new(x0, y, z0),
            Vec3::new(x1, y, z0),
            Vec3::new(x1, y, z1),
            Vec3::new(x0, y, z1),
        ],
        Vec3::new((x0 + x1) / 2.0, y - 1.0, (z0 + z1) / 2.0),
        color,
    );
}

/// Tufts of grass over the block's top from `x0` to `x1`, kept off the
/// road (`clear` either side of the middle).
pub(super) fn tufts(
    scene: &mut Scene,
    (x0, x1): (f32, f32),
    (z0, z1): (f32, f32),
    clear: f32,
    count: u32,
) {
    scene.layer = 3.0;
    let stroke = Stroke::new(0.8, GRASS_DARK);
    for k in 0..count {
        let x = x0 + (x1 - x0) * noise(k * 3 + 1);
        let z = z0 + 1.0 + (z1 - z0 - 2.0) * noise(k * 3 + 2);
        if x.abs() < clear + 0.6 || x < x0 + 0.6 || x > x1 - 0.6 {
            continue;
        }
        let tall = 0.8 + 0.6 * noise(k * 3 + 3);
        for lean in [-0.35, 0.0, 0.35] {
            scene.line(
                vec![
                    Vec3::new(x, 0.0, z),
                    Vec3::new(x + lean, tall, z + lean * 0.5),
                ],
                stroke,
            );
        }
    }
}

/// How wide `width` units of road are drawn: narrow paths a little wider
/// and wide roads a little narrower than to scale, so both read.
fn shown(width: f32) -> f32 {
    (0.8 * width + 4.0).min(2.0 * width).min(36.0)
}

/// The block's half size across and along, in picture units.
const HALF: f32 = 20.0;
/// How far a kind's surface stands over the ground, and its curbs and
/// sidewalks: more than to scale, so they show.
const RISE: f32 = 0.5;
const CURB_TOP: f32 = 1.1;
const WALK_TOP: f32 = 0.95;

/// `kind` as a block of ground with the road across it.
pub(crate) fn draw_kind(painter: &Painter, rect: Rect, kind: PathPreset) {
    let properties = kind.properties();
    draw_road(painter, rect, |name| {
        properties
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, value)| value.clone())
    });
}

/// The same card for a road with the TerrainPath settings `get` gives
/// (by name): one of the user's own kinds.
pub(crate) fn draw_road(painter: &Painter, rect: Rect, get: impl Fn(&str) -> Option<Value>) {
    let number = |name: &str| get(name).and_then(|v| v.as_number()).unwrap_or(0.0) as f32;
    let on = |name: &str| get(name) == Some(Value::Bool(true));
    let item = |name: &str| match get(name) {
        Some(Value::EnumItem(item)) => item.item,
        _ => String::new(),
    };
    let text = |name: &str| match get(name) {
        Some(Value::String(text)) => text,
        _ => String::new(),
    };
    let mut scene = scene();
    let along = (-HALF, HALF);
    ground(&mut scene, (-HALF, HALF), along, 7.0);
    let half = shown(number("Width")) / 2.0;
    let surface = item("Surface");
    if surface == "None" {
        // Painted into the ground: a ragged band of dirt or gravel, worn
        // darker down the middle where it dips.
        let dirt = text("Layer") == "Dirt";
        let (color, worn) = if dirt {
            (DIRT, DIRT_WORN)
        } else {
            (GRAVEL, GRAVEL_DARK)
        };
        scene.layer = 0.9;
        ragged_band(&mut scene, half + 0.6, 0.7, 0.02, RIM, 11);
        scene.layer = 1.0;
        ragged_band(&mut scene, half, 0.7, 0.03, color, 11);
        if number("Dip") > 0.0 {
            scene.layer = 1.5;
            ragged_band(&mut scene, half * 0.45, 0.4, 0.05, worn, 23);
        }
        if !dirt {
            speckle(&mut scene, half * 0.9, 0.06, 60);
        }
        tufts(&mut scene, (-HALF, HALF), along, half, 34);
        scene.paint(painter, rect);
        return;
    }
    if surface == "Track" {
        track(&mut scene, 2.0 * half / number("Width").max(1.0), &get);
        scene.paint(painter, rect);
        return;
    }
    // A gravel shoulder each side.
    if text("ShoulderLayer") == "Gravel" {
        scene.layer = 1.0;
        for side in [-1.0, 1.0] {
            let (a, b) = (side * half, side * (half + 2.2).min(HALF));
            mark(&mut scene, (a.min(b), a.max(b)), along, 0.03, GRAVEL);
        }
    }
    // The surface itself.
    scene.layer = 1.0;
    let deck = match surface.as_str() {
        "Concrete" => CONCRETE,
        "Cobblestone" => SETTS[0],
        "Planks" => UNDER_BOARDS,
        _ => ASPHALT,
    };
    scene.cuboid(
        Vec3::new(-half, 0.0, -HALF),
        Vec3::new(half, RISE, HALF),
        deck,
    );
    // Curbs and sidewalks, each side out from the road.
    let mut out = half;
    if on("Curbs") {
        for side in [-1.0f32, 1.0] {
            let (a, b) = (side * out, side * (out + 1.0));
            scene.cuboid(
                Vec3::new(a.min(b), 0.0, -HALF),
                Vec3::new(a.max(b), CURB_TOP, HALF),
                CURB,
            );
        }
        out += 1.0;
    }
    let walk = number("SidewalkWidth");
    if walk > 0.0 {
        let reach = (out + walk).min(HALF - 1.0);
        for side in [-1.0f32, 1.0] {
            let (a, b) = (side * out, side * reach);
            scene.cuboid(
                Vec3::new(a.min(b), 0.0, -HALF),
                Vec3::new(a.max(b), WALK_TOP, HALF),
                WALK,
            );
            // Joints between its slabs.
            scene.layer = 2.0;
            let mut z = -HALF + 4.0;
            while z < HALF {
                scene.line(
                    vec![
                        Vec3::new(a, WALK_TOP + 0.01, z),
                        Vec3::new(b, WALK_TOP + 0.01, z),
                    ],
                    Stroke::new(0.6, JOINT),
                );
                z += 4.0;
            }
            scene.layer = 1.0;
        }
        out = reach;
    }
    let top = RISE + 0.02;
    scene.layer = 2.0;
    match surface.as_str() {
        "Cobblestone" => setts(&mut scene, half, top),
        "Planks" => boards(&mut scene, half),
        "Concrete" => {
            let every = if half > 4.5 { 7.0 } else { 4.5 };
            let mut z = -HALF + every;
            while z < HALF {
                scene.line(
                    vec![Vec3::new(-half, top, z), Vec3::new(half, top, z)],
                    Stroke::new(0.7, JOINT),
                );
                z += every;
            }
        }
        _ => {}
    }
    // Paint: the centre line (or the median and a line each side of it),
    // lines between lanes and along the edges.
    let line = |scene: &mut Scene, at: f32, color: Color32, dashed: bool| {
        let width = 0.75;
        if dashed {
            let mut z = -HALF + 1.0;
            while z < HALF {
                mark(
                    scene,
                    (at - width / 2.0, at + width / 2.0),
                    (z, (z + 4.0).min(HALF)),
                    top,
                    color,
                );
                z += 8.0;
            }
        } else {
            mark(
                scene,
                (at - width / 2.0, at + width / 2.0),
                along,
                top,
                color,
            );
        }
    };
    let median = on("MedianBarrier");
    let inner = if median { 2.6 } else { 0.0 };
    if median {
        line(&mut scene, -inner, YELLOW, false);
        line(&mut scene, inner, YELLOW, false);
    } else {
        match item("CenterLine").as_str() {
            "Dashed" => line(&mut scene, 0.0, YELLOW, true),
            "Solid" => line(&mut scene, 0.0, YELLOW, false),
            "DoubleSolid" => {
                line(&mut scene, -0.6, YELLOW, false);
                line(&mut scene, 0.6, YELLOW, false);
            }
            _ => {}
        }
    }
    let edge = half - 1.0;
    let lanes = number("LanesEachWay").max(1.0) as u32;
    for k in 1..lanes {
        let at = inner + (edge - inner) * k as f32 / lanes as f32;
        line(&mut scene, -at, WHITE, true);
        line(&mut scene, at, WHITE, true);
    }
    if on("EdgeLines") {
        line(&mut scene, -edge, WHITE, false);
        line(&mut scene, edge, WHITE, false);
    }
    if median {
        scene.layer = 3.0;
        jersey(&mut scene, JERSEY_SHAPE, 0.0, along, 0.8, RISE);
    }
    tufts(&mut scene, (-HALF, HALF), along, out, 26);
    scene.paint(painter, rect);
}

/// A band `half` wide each side of the middle, its edges wandering by
/// `ragged`, lying `y` over the ground.
fn ragged_band(scene: &mut Scene, half: f32, ragged: f32, y: f32, color: Color32, seed: u32) {
    let step = 2.5;
    let edge = |k: u32, side: u32| half + ragged * (noise(seed + k * 7 + side) * 2.0 - 1.0);
    let mut z = -HALF;
    let mut k = 0;
    while z < HALF - 0.01 {
        let next = (z + step).min(HALF);
        let (l0, r0, l1, r1) = (edge(k, 0), edge(k, 1), edge(k + 1, 0), edge(k + 1, 1));
        scene.mark(
            vec![
                Vec3::new(-l0, y, z),
                Vec3::new(r0, y, z),
                Vec3::new(r1, y, next),
                Vec3::new(-l1, y, next),
            ],
            Vec3::new(0.0, y - 1.0, z),
            color,
        );
        z = next;
        k += 1;
    }
}

/// Stones over a gravel band, `half` either side of the middle.
fn speckle(scene: &mut Scene, half: f32, y: f32, count: u32) {
    scene.layer = 2.0;
    for k in 0..count {
        let x = (noise(k * 5 + 101) * 2.0 - 1.0) * half;
        let z = -HALF + 0.5 + (2.0 * HALF - 1.0) * noise(k * 5 + 102);
        let size = 0.25 + 0.25 * noise(k * 5 + 103);
        let color = if k % 2 == 0 { GRAVEL_DARK } else { CONCRETE };
        mark(scene, (x - size, x + size), (z - size, z + size), y, color);
    }
}

/// Rows of stone setts, each a little lighter or darker.
fn setts(scene: &mut Scene, half: f32, top: f32) {
    let (wide, long) = (2.3, 1.8);
    let mut row = 0;
    let mut z = -HALF;
    while z < HALF - 0.01 {
        let next = (z + long).min(HALF);
        // Every other row half a sett over, as they're laid.
        let mut x = -half - if row % 2 == 1 { wide / 2.0 } else { 0.0 };
        let mut k = 0;
        while x < half - 0.01 {
            let a = x.max(-half) + 0.12;
            let b = (x + wide).min(half) - 0.12;
            if b > a {
                let tone = (noise(row * 131 + k * 17) * 3.0) as usize;
                mark(
                    scene,
                    (a, b),
                    (z + 0.12, next - 0.12),
                    top,
                    SETTS[tone.min(2)],
                );
            }
            x += wide;
            k += 1;
        }
        z = next;
        row += 1;
    }
}

/// Boards across the deck, each a little longer or shorter.
/// A railway's ballast bed `scale` picture units a unit, its ties across
/// it (concrete or wood, as `get` says) and the rails on them, for each
/// of its tracks.
fn track(scene: &mut Scene, scale: f32, get: &impl Fn(&str) -> Option<Value>) {
    let number = |name: &str| get(name).and_then(|v| v.as_number()).unwrap_or(0.0) as f32;
    let wood = matches!(get("Ties"), Some(Value::EnumItem(item)) if item.item == "Wood");
    let tracks = number("Tracks").clamp(1.0, 4.0) as u32;
    let spacing = number("TrackSpacing") * scale;
    let middles: Vec<f32> = (0..tracks)
        .map(|k| (k as f32 - (tracks - 1) as f32 / 2.0) * spacing)
        .collect();
    let outmost = middles.last().copied().unwrap_or(0.0);
    // Real sizes in units, then drawn to the picture's scale, a little
    // over so the rails read.
    let tie_half = 1.3 / 0.35 * scale;
    let gauge_half = (1.435 / 0.35 / 2.0 * scale).max(1.4);
    let bed = (outmost + tie_half + 1.6).min(HALF - 1.0);
    scene.layer = 1.0;
    scene.cuboid(
        Vec3::new(-bed, 0.0, -HALF),
        Vec3::new(bed, RISE, HALF),
        BALLAST,
    );
    speckle(scene, bed * 0.95, RISE + 0.01, 90);
    scene.layer = 2.0;
    let (tie, step) = if wood {
        (WOOD_TIE, 1.75)
    } else {
        (CONCRETE_TIE, 2.1)
    };
    for &middle in &middles {
        let mut z = -HALF + 0.6;
        let mut k = 0u32;
        while z + 0.8 <= HALF {
            let shake = if wood {
                (noise(k * 7 + 3) * 2.0 - 1.0) * 0.3
            } else {
                0.0
            };
            scene.cuboid(
                Vec3::new(middle - tie_half + shake, RISE, z),
                Vec3::new(middle + tie_half + shake, RISE + 0.35, z + 0.8),
                tie,
            );
            z += step;
            k += 1;
        }
        scene.layer = 3.0;
        for side in [-1.0f32, 1.0] {
            let x = middle + side * gauge_half;
            scene.cuboid(
                Vec3::new(x - 0.35, RISE + 0.35, -HALF),
                Vec3::new(x + 0.35, RISE + 0.9, HALF),
                STEEL_DARK,
            );
            mark(scene, (x - 0.2, x + 0.2), (-HALF, HALF), RISE + 0.92, STEEL);
        }
        scene.layer = 2.0;
    }
}

fn boards(scene: &mut Scene, half: f32) {
    let (deep, gap) = (1.9, 0.55);
    let mut z = -HALF + gap / 2.0;
    let mut k = 0u32;
    while z + deep <= HALF {
        let shake = |salt: u32| (noise(k * 11 + salt) * 2.0 - 1.0) * 0.35;
        let color = BOARDS[(noise(k * 11 + 7) * 3.0).min(2.0) as usize];
        scene.cuboid(
            Vec3::new(-half - 0.4 + shake(1), RISE, z),
            Vec3::new(half + 0.4 + shake(2), RISE + 0.45, z + deep),
            color,
        );
        z += deep + gap;
        k += 1;
    }
}

/// Half a concrete barrier's profile, (out from its middle, up), about as
/// the engine's shapes are (`procedural::road_props`): the Jersey's high
/// slope break, the F-shape's lower one and taller face, one straight
/// slope.
const JERSEY_SHAPE: &[(f32, f32)] = &[(1.6, 0.0), (1.6, 0.37), (0.87, 1.12), (0.5, 3.0)];
const F_SHAPE: &[(f32, f32)] = &[(1.75, 0.0), (1.75, 0.37), (1.12, 0.87), (0.62, 3.9)];
const SINGLE_SLOPE: &[(f32, f32)] = &[(1.5, 0.0), (0.5, 3.9)];

/// A concrete barrier of `half`'s shape along `along` at `x`, `scale`
/// times full size, standing on `base`: its sloped faces, its flat top
/// and its ends.
fn jersey(
    scene: &mut Scene,
    half: &[(f32, f32)],
    x: f32,
    along: (f32, f32),
    scale: f32,
    base: f32,
) {
    let profile: Vec<(f32, f32)> = half
        .iter()
        .map(|&(out, up)| (-out, up))
        .chain(half.iter().rev().copied())
        .collect();
    let at = |(u, v): (f32, f32), z: f32| Vec3::new(x + u * scale, base + v * scale, z);
    let inside = Vec3::new(x, base + scale, (along.0 + along.1) / 2.0);
    for pair in profile.windows(2) {
        scene.face(
            vec![
                at(pair[0], along.0),
                at(pair[1], along.0),
                at(pair[1], along.1),
                at(pair[0], along.1),
            ],
            inside,
            JERSEY,
        );
    }
    for z in [along.0, along.1] {
        scene.face(profile.iter().map(|&p| at(p, z)).collect(), inside, JERSEY);
    }
    // Joints between its segments.
    let top = half.last().map_or(3.0, |&(_, up)| up) * scale;
    let near = half.first().map_or(1.0, |&(out, _)| out) * scale;
    let mut z = along.0 + 6.0;
    while z < along.1 - 1.0 {
        scene.line(
            vec![
                Vec3::new(x - near - 0.01, base, z),
                Vec3::new(x - 0.5 * scale - 0.01, base + top, z),
            ],
            Stroke::new(0.6, JOINT),
        );
        z += 6.0;
    }
}

// --------------------------------------------------------------- roadside

/// The roadside block's half size across and along.
const SIDE_HALF: (f32, f32) = (4.2, 4.6);
/// Where the road's edge is on the roadside block, and where props stand.
const ROAD_EDGE: f32 = -0.9;
const PROP_X: f32 = 1.3;

/// A short stretch of a road's edge: asphalt on the left with its edge
/// line, grass on the right.
fn roadside(scene: &mut Scene) {
    let (across, along) = SIDE_HALF;
    let span = (-along, along);
    ground(scene, (-across, across), span, 2.2);
    scene.layer = 1.0;
    scene.cuboid(
        Vec3::new(-across, 0.0, -along),
        Vec3::new(ROAD_EDGE, 0.35, along),
        ASPHALT,
    );
    scene.layer = 2.0;
    mark(
        scene,
        (ROAD_EDGE - 1.3, ROAD_EDGE - 0.75),
        span,
        0.37,
        WHITE,
    );
    tufts(scene, (ROAD_EDGE + 0.5, across), span, 0.0, 7);
    scene.layer = 3.0;
}

/// A crossed-out circle over a roadside picture: nothing stands there.
fn none_sign(painter: &Painter, rect: Rect) {
    let centre = rect.center() + egui::vec2(0.0, -2.0);
    let radius = rect.height().min(rect.width()) * 0.22;
    let stroke = Stroke::new(1.6, Color32::from_white_alpha(220));
    painter.circle_stroke(centre, radius, stroke);
    let d = radius * std::f32::consts::FRAC_1_SQRT_2;
    painter.line_segment(
        [
            Pos2::new(centre.x - d, centre.y + d),
            Pos2::new(centre.x + d, centre.y - d),
        ],
        stroke,
    );
}

/// `barrier` along a road's edge.
pub(crate) fn draw_barrier(painter: &Painter, rect: Rect, barrier: Barrier) {
    let mut scene = scene();
    roadside(&mut scene);
    let along = SIDE_HALF.1 - 1.0;
    let rail = |scene: &mut Scene, low: f32, high: f32, grooves: &[f32]| {
        for z in [-along + 1.0, 0.0, along - 1.0] {
            scene.cuboid(
                Vec3::new(PROP_X + 0.2, 0.0, z - 0.25),
                Vec3::new(PROP_X + 0.7, high + 0.2, z + 0.25),
                STEEL_DARK,
            );
        }
        scene.cuboid(
            Vec3::new(PROP_X - 0.15, low, -along),
            Vec3::new(PROP_X + 0.2, high, along),
            STEEL,
        );
        for &y in grooves {
            scene.line(
                vec![
                    Vec3::new(PROP_X - 0.16, y, -along),
                    Vec3::new(PROP_X - 0.16, y, along),
                ],
                Stroke::new(0.8, STEEL_DARK),
            );
        }
    };
    match barrier {
        Barrier::None => {
            scene.paint(painter, rect);
            none_sign(painter, rect);
            return;
        }
        Barrier::Guardrail => rail(&mut scene, 1.7, 2.7, &[2.2]),
        Barrier::ThrieBeam => rail(&mut scene, 1.5, 3.5, &[2.15, 2.85]),
        Barrier::ConcreteBarrier => {
            jersey(&mut scene, JERSEY_SHAPE, PROP_X, (-along, along), 0.8, 0.0)
        }
        Barrier::FShape => jersey(&mut scene, F_SHAPE, PROP_X, (-along, along), 0.8, 0.0),
        Barrier::ConstantSlope => {
            jersey(&mut scene, SINGLE_SLOPE, PROP_X, (-along, along), 0.8, 0.0)
        }
        Barrier::Cable => {
            // Thin posts with white tops, four ropes along them, coming
            // down to a concrete anchor at the near end.
            for k in 0..4 {
                let z = -along + 1.6 + (2.0 * along - 1.6) * k as f32 / 3.0;
                scene.cuboid(
                    Vec3::new(PROP_X - 0.15, 0.0, z - 0.15),
                    Vec3::new(PROP_X + 0.15, 2.7, z + 0.15),
                    STEEL_DARK,
                );
                scene.cuboid(
                    Vec3::new(PROP_X - 0.16, 2.7, z - 0.16),
                    Vec3::new(PROP_X + 0.16, 3.1, z + 0.16),
                    WHITE,
                );
            }
            scene.cuboid(
                Vec3::new(PROP_X - 0.8, 0.0, along - 0.4),
                Vec3::new(PROP_X + 0.8, 0.5, along + 0.6),
                JERSEY,
            );
            for k in 0..4 {
                let y = 1.2 + 0.45 * k as f32;
                scene.line(
                    vec![
                        Vec3::new(PROP_X - 0.17, y, -along),
                        Vec3::new(PROP_X - 0.17, y, along - 1.6),
                        Vec3::new(PROP_X, 0.5, along),
                    ],
                    Stroke::new(0.7, STEEL),
                );
            }
        }
        Barrier::WaterFilled => {
            // Orange and white plastic segments, end to end.
            let each = 2.0 * along / 3.0;
            for k in 0..3 {
                let z = -along + each * k as f32;
                let color = if k % 2 == 0 { ORANGE } else { WHITE };
                scene.cuboid(
                    Vec3::new(PROP_X - 0.8, 0.0, z + 0.1),
                    Vec3::new(PROP_X + 0.8, 2.4, z + each - 0.1),
                    color,
                );
                scene.cuboid(
                    Vec3::new(PROP_X - 0.5, 2.4, z + 0.5),
                    Vec3::new(PROP_X + 0.5, 3.0, z + each - 0.5),
                    color,
                );
            }
        }
    }
    scene.paint(painter, rect);
}

/// `lights` beside a road.
pub(crate) fn draw_light(painter: &Painter, rect: Rect, lights: Lights) {
    let mut scene = scene();
    roadside(&mut scene);
    match lights {
        Lights::None => {
            scene.paint(painter, rect);
            none_sign(painter, rect);
            return;
        }
        Lights::Arm => {
            let (x, top) = (PROP_X + 0.6, 7.5);
            scene.cuboid(
                Vec3::new(x - 0.25, 0.0, -0.25),
                Vec3::new(x + 0.25, top, 0.25),
                STEEL,
            );
            let reach = x - 4.2;
            scene.cuboid(
                Vec3::new(reach, top - 0.3, -0.15),
                Vec3::new(x, top, 0.15),
                STEEL,
            );
            scene.cuboid(
                Vec3::new(reach - 1.2, top - 0.55, -0.45),
                Vec3::new(reach + 0.4, top, 0.45),
                STEEL_DARK,
            );
            scene.layer = 4.0;
            mark(
                &mut scene,
                (reach - 1.0, reach + 0.2),
                (-0.3, 0.3),
                top - 0.56,
                LAMP,
            );
        }
        Lights::HighMast => {
            // A tall mast crowned with a ring of floodlights.
            let (x, top) = (PROP_X + 0.8, 11.0);
            scene.cuboid(
                Vec3::new(x - 0.5, 0.0, -0.5),
                Vec3::new(x + 0.5, top * 0.45, 0.5),
                STEEL,
            );
            scene.cuboid(
                Vec3::new(x - 0.3, top * 0.45, -0.3),
                Vec3::new(x + 0.3, top, 0.3),
                STEEL,
            );
            for (dx, dz) in [(-1.4, 0.0), (1.4, 0.0), (0.0, -1.4), (0.0, 1.4)] {
                scene.cuboid(
                    Vec3::new(x + dx - 0.5, top - 0.2, dz - 0.5),
                    Vec3::new(x + dx + 0.5, top + 0.6, dz + 0.5),
                    STEEL_DARK,
                );
            }
            scene.layer = 4.0;
            for (dx, dz) in [(-1.4, 0.0), (1.4, 0.0), (0.0, -1.4), (0.0, 1.4)] {
                mark(
                    &mut scene,
                    (x + dx - 0.4, x + dx + 0.4),
                    (dz - 0.4, dz + 0.4),
                    top - 0.21,
                    LAMP,
                );
            }
        }
        Lights::Lantern => {
            let (x, top) = (PROP_X, 4.6);
            scene.cuboid(
                Vec3::new(x - 0.45, 0.0, -0.45),
                Vec3::new(x + 0.45, 0.6, 0.45),
                IRON,
            );
            scene.cuboid(
                Vec3::new(x - 0.18, 0.6, -0.18),
                Vec3::new(x + 0.18, top, 0.18),
                IRON,
            );
            scene.cuboid(
                Vec3::new(x - 0.55, top, -0.55),
                Vec3::new(x + 0.55, top + 1.3, 0.55),
                LAMP,
            );
            // Its cap, a low pyramid.
            let peak = Vec3::new(x, top + 2.1, 0.0);
            let inside = Vec3::new(x, top + 1.5, 0.0);
            let c = |u: f32, w: f32| Vec3::new(x + u * 0.75, top + 1.3, w * 0.75);
            let corners = [c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)];
            for k in 0..4 {
                scene.face(vec![corners[k], corners[(k + 1) % 4], peak], inside, IRON);
            }
        }
    }
    scene.paint(painter, rect);
}

/// `kind` of edge post: three along the verge, banded near their tops.
pub(crate) fn draw_posts(painter: &Painter, rect: Rect, kind: Delineators) {
    let mut scene = scene();
    roadside(&mut scene);
    let (post, band, tall, wide) = match kind {
        Delineators::None => {
            scene.paint(painter, rect);
            none_sign(painter, rect);
            return;
        }
        Delineators::WhitePosts => (WHITE, BAND, 3.4, 0.45),
        Delineators::YellowPosts => (POST_YELLOW, WHITE, 3.4, 0.45),
        Delineators::SnowPoles => (ORANGE, WHITE, 6.5, 0.28),
    };
    let along = SIDE_HALF.1 - 1.4;
    for z in [-along, 0.0, along] {
        let x = PROP_X;
        if kind != Delineators::SnowPoles {
            scene.cuboid(
                Vec3::new(x - wide * 1.6, 0.0, z - wide * 1.6),
                Vec3::new(x + wide * 1.6, 0.25, z + wide * 1.6),
                IRON,
            );
        }
        // The post in pieces, its bands between them.
        let cuts = [0.0, 0.62, 0.7, 0.8, 0.88, 1.0];
        for (k, pair) in cuts.windows(2).enumerate() {
            let color = if k % 2 == 1 { band } else { post };
            scene.cuboid(
                Vec3::new(x - wide, 0.25 + pair[0] * tall, z - wide),
                Vec3::new(x + wide, 0.25 + pair[1] * tall, z + wide),
                color,
            );
        }
    }
    scene.paint(painter, rect);
}

/// A utility pole card: a pole beside the road with its crossarm,
/// insulators and lines sagging away along the road both ways.
pub(crate) fn draw_poles(painter: &Painter, rect: Rect, poles: Poles) {
    let mut scene = scene();
    roadside(&mut scene);
    let (pole, arm, half) = match poles {
        Poles::None => {
            scene.paint(painter, rect);
            none_sign(painter, rect);
            return;
        }
        Poles::Wood => (POLE_WOOD, ARM_WOOD, 0.36),
        Poles::Concrete => (POLE_CONCRETE, STEEL, 0.4),
    };
    let (x, top) = (PROP_X + 0.8, 7.4);
    scene.cuboid(
        Vec3::new(x - half, 0.0, -half),
        Vec3::new(x + half, top, half),
        pole,
    );
    // The crossarm runs across the road, the lines along it.
    let arm_y = top - 0.7;
    scene.cuboid(
        Vec3::new(x - 1.9, arm_y - 0.35, -0.2),
        Vec3::new(x + 1.9, arm_y, 0.2),
        arm,
    );
    let wires = [x - 1.55, x + 1.55, x + 0.6];
    for wx in wires {
        scene.cuboid(
            Vec3::new(wx - 0.14, arm_y, -0.14),
            Vec3::new(wx + 0.14, arm_y + 0.45, 0.14),
            INSULATOR,
        );
    }
    if poles == Poles::Wood {
        // The transformer can, hung on the pole's road side.
        scene.cuboid(
            Vec3::new(x - half - 1.0, arm_y - 2.6, -0.5),
            Vec3::new(x - half, arm_y - 1.0, 0.5),
            TRANSFORMER,
        );
    }
    // Each line dips away from the pole to the card's edges.
    let along = SIDE_HALF.1 - 0.4;
    let wire = Stroke::new(1.2, WIRE);
    let line_y = arm_y + 0.45;
    for wx in wires {
        for side in [-1.0f32, 1.0] {
            let points = (0..=6)
                .map(|k| {
                    let t = k as f32 / 6.0;
                    Vec3::new(wx, line_y - 0.7 * t * (2.0 - t), side * (0.15 + t * along))
                })
                .collect();
            scene.line(points, wire);
        }
    }
    scene.paint(painter, rect);
}

/// A sign gantry card: a short stretch of two-lane road with the steel
/// truss across it, on a leg each side (a sign bridge) or one at the
/// right reaching over its lanes (a cantilever).
pub(crate) fn draw_gantry(painter: &Painter, rect: Rect, gantries: Gantries) {
    let mut scene = scene();
    let (across, along) = (5.0, 3.2);
    let span = (-along, along);
    ground(&mut scene, (-across, across), span, 2.4);
    scene.layer = 1.0;
    let edge = 3.6;
    scene.cuboid(
        Vec3::new(-edge, 0.0, -along),
        Vec3::new(edge, 0.35, along),
        ASPHALT,
    );
    scene.layer = 2.0;
    for x in [-edge + 0.5, edge - 0.5] {
        mark(&mut scene, (x - 0.15, x + 0.15), span, 0.37, WHITE);
    }
    for z in [-along + 0.4, 1.0] {
        mark(&mut scene, (-0.15, 0.15), (z, z + 1.6), 0.37, WHITE);
    }
    tufts(&mut scene, (edge, across), span, 0.0, 4);
    scene.layer = 3.0;
    let legs: &[f32] = match gantries {
        Gantries::None => {
            scene.paint(painter, rect);
            none_sign(painter, rect);
            return;
        }
        Gantries::SignBridge => &[-4.3, 4.3],
        Gantries::Cantilever => &[4.3],
    };
    let (low, high) = (5.2, 6.4);
    let reach = if legs.len() == 2 { -4.3 } else { -0.6 };
    for &x in legs {
        // Two posts braced together, across the road's way.
        for dz in [-0.45, 0.45] {
            scene.cuboid(
                Vec3::new(x - 0.16, 0.0, dz - 0.16),
                Vec3::new(x + 0.16, high + 0.2, dz + 0.16),
                STEEL,
            );
        }
        scene.cuboid(
            Vec3::new(x - 0.45, 0.0, -0.75),
            Vec3::new(x + 0.45, 0.3, 0.75),
            CONCRETE,
        );
    }
    // The box truss: four chords, with diagonals down its faces.
    for (y, dz) in [(low, -0.45), (low, 0.45), (high, -0.45), (high, 0.45)] {
        scene.cuboid(
            Vec3::new(reach, y - 0.12, dz - 0.12),
            Vec3::new(4.3, y + 0.12, dz + 0.12),
            STEEL,
        );
    }
    let panels = ((4.3 - reach) / 1.2).round().max(2.0) as usize;
    let lace = Stroke::new(0.9, STEEL_DARK);
    for k in 0..panels {
        let a = reach + (4.3 - reach) * k as f32 / panels as f32;
        let b = reach + (4.3 - reach) * (k + 1) as f32 / panels as f32;
        let (y0, y1) = if k % 2 == 0 { (low, high) } else { (high, low) };
        scene.line(vec![Vec3::new(a, y0, 0.46), Vec3::new(b, y1, 0.46)], lace);
    }
    scene.paint(painter, rect);
}

/// A milepost card: a green plate on a post at the road's edge, facing
/// the traffic coming along it, its stacked digits in white.
pub(crate) fn draw_milepost(painter: &Painter, rect: Rect, mileposts: Mileposts) {
    let mut scene = scene();
    roadside(&mut scene);
    let lines = match mileposts {
        Mileposts::None => {
            scene.paint(painter, rect);
            none_sign(painter, rect);
            return;
        }
        Mileposts::Miles => 3,
        Mileposts::Tenths => 4,
    };
    let x = PROP_X;
    let (half, row) = (0.75, 0.85);
    let low = 2.4;
    let high = low + row * lines as f32 + 0.3;
    scene.cuboid(
        Vec3::new(x - 0.12, 0.0, -0.12),
        Vec3::new(x + 0.12, low + 0.2, 0.12),
        STEEL,
    );
    let front = 0.2;
    scene.cuboid(
        Vec3::new(x - half, low, front - 0.12),
        Vec3::new(x + half, high, front),
        MILEPOST_GREEN,
    );
    // A white border, then a digit a row, drawn as short bars.
    scene.layer = 4.0;
    let inside = Vec3::new(x, (low + high) / 2.0, front - 1.0);
    let at = |u: f32, v: f32| Vec3::new(x + u, v, front + 0.01);
    let bar = |scene: &mut Scene, u0: f32, u1: f32, v0: f32, v1: f32, color: Color32| {
        scene.mark(
            vec![at(u0, v0), at(u1, v0), at(u1, v1), at(u0, v1)],
            inside,
            color,
        );
    };
    let (u, v) = (half - 0.1, 0.08);
    bar(&mut scene, -u, u, low + 0.08, low + 0.14, WHITE);
    bar(&mut scene, -u, u, high - 0.14, high - 0.08, WHITE);
    bar(&mut scene, -u, -u + 0.06, low + 0.08, high - 0.08, WHITE);
    bar(&mut scene, u - 0.06, u, low + 0.08, high - 0.08, WHITE);
    for k in 0..lines {
        let y = high - 0.3 - row * (k as f32 + 0.5);
        bar(&mut scene, -0.2, 0.2, y - v * 2.0, y + v * 2.0, WHITE);
    }
    scene.paint(painter, rect);
}

/// Green enamel T-posts, weathered pine, galvanized wire and precast.
const T_POST: Color32 = Color32::from_rgb(52, 92, 62);
const PINE: Color32 = Color32::from_rgb(140, 126, 104);
const PAINTED_BOARD: Color32 = Color32::from_rgb(236, 234, 226);
const SPLIT_WOOD: Color32 = Color32::from_rgb(122, 110, 96);
const NOISE_PANEL: Color32 = Color32::from_rgb(196, 190, 178);
const NOISE_JOINT: Color32 = Color32::from_rgb(150, 144, 134);
const NOISE_POST: Color32 = Color32::from_rgb(112, 110, 106);

/// A roadside fence card: three posts out past the road's edge and what
/// runs between them.
pub(crate) fn draw_fence(painter: &Painter, rect: Rect, fence: RoadsideFence) {
    let mut scene = scene();
    roadside(&mut scene);
    let x = PROP_X + 1.1;
    let along = SIDE_HALF.1 - 0.4;
    let posts = [-along, 0.0, along];
    // A run along the fence from end to end, `half` thick and from `low`
    // to `high`.
    let run = |scene: &mut Scene, half: f32, low: f32, high: f32, color: Color32| {
        scene.cuboid(
            Vec3::new(x - half, low, -along),
            Vec3::new(x + half, high, along),
            color,
        );
    };
    match fence {
        RoadsideFence::None => {
            scene.paint(painter, rect);
            none_sign(painter, rect);
            return;
        }
        RoadsideFence::WovenWire => {
            for z in posts {
                scene.cuboid(
                    Vec3::new(x - 0.06, 0.0, z - 0.1),
                    Vec3::new(x + 0.06, 4.2, z + 0.1),
                    T_POST,
                );
                scene.cuboid(
                    Vec3::new(x - 0.06, 4.2, z - 0.1),
                    Vec3::new(x + 0.06, 4.5, z + 0.1),
                    WHITE,
                );
            }
            scene.layer = 4.0;
            // Line wires closer near the ground, stays between.
            for share in [0.0, 0.1, 0.22, 0.36, 0.53, 0.74, 1.0] {
                let y = 0.2 + share * 3.3;
                run(&mut scene, 0.03, y, y + 0.05, STEEL_DARK);
            }
            let mut z = -along + 0.45;
            while z < along {
                scene.cuboid(
                    Vec3::new(x - 0.03, 0.2, z - 0.025),
                    Vec3::new(x + 0.03, 3.55, z + 0.025),
                    STEEL_DARK,
                );
                z += 0.45;
            }
            for y in [3.85, 4.3] {
                run(&mut scene, 0.03, y, y + 0.06, IRON);
            }
        }
        RoadsideFence::ChainLink => {
            for z in posts {
                scene.cuboid(
                    Vec3::new(x - 0.1, 0.0, z - 0.1),
                    Vec3::new(x + 0.1, 3.7, z + 0.1),
                    STEEL,
                );
            }
            scene.layer = 4.0;
            run(&mut scene, 0.08, 3.4, 3.55, STEEL);
            // The fabric's diamonds, as a mesh of crossing strokes.
            run(
                &mut scene,
                0.01,
                0.15,
                3.45,
                Color32::from_rgba_unmultiplied(150, 156, 162, 120),
            );
            let mut z = -along;
            while z < along {
                scene.cuboid(
                    Vec3::new(x - 0.03, 0.15, z - 0.02),
                    Vec3::new(x + 0.03, 3.45, z + 0.02),
                    STEEL_DARK,
                );
                z += 0.3;
            }
        }
        RoadsideFence::Ranch => {
            for z in posts {
                scene.cuboid(
                    Vec3::new(x - 0.15, 0.0, z - 0.15),
                    Vec3::new(x + 0.15, 3.65, z + 0.15),
                    PAINTED_BOARD,
                );
            }
            scene.layer = 4.0;
            for y in [0.9, 2.0, 3.1] {
                run(&mut scene, 0.08, y, y + 0.42, PAINTED_BOARD);
            }
        }
        RoadsideFence::SplitRail => {
            for z in posts {
                scene.cuboid(
                    Vec3::new(x - 0.25, 0.0, z - 0.2),
                    Vec3::new(x + 0.25, 3.1, z + 0.2),
                    SPLIT_WOOD,
                );
            }
            scene.layer = 4.0;
            for y in [1.1, 2.3] {
                run(&mut scene, 0.18, y, y + 0.38, PINE);
            }
        }
        RoadsideFence::NoiseWall => {
            // Panels in courses between H-posts, cut short to fit.
            let (low, high) = (0.0, 6.6);
            run(&mut scene, 0.25, low, high, NOISE_PANEL);
            scene.layer = 4.0;
            for y in [2.2, 4.4] {
                run(&mut scene, 0.27, y, y + 0.08, NOISE_JOINT);
            }
            for z in posts {
                scene.cuboid(
                    Vec3::new(x - 0.36, 0.0, z - 0.36),
                    Vec3::new(x + 0.36, high + 0.1, z + 0.36),
                    NOISE_POST,
                );
            }
        }
    }
    scene.paint(painter, rect);
}
