//! Vents and service details (the building gap list, Paul 2026-12-25): a
//! louvred attic vent in each gable end (`GableVent`), plumbing vent pipes
//! up through a roof's back slope in flashing boots (`VentPipes`), and
//! vents in the boxed soffits under the eaves (the FloorPlan's
//! `SoffitVents`). Everything is built in code, so no model file is
//! needed.

use axcenity_mesh_edit::profile::Sweep;
use glam::{DVec2, DVec3};

use super::roof_faces::{FaceKind, RoofFace, roof_faces};
use super::roofs::{Roof, roof_base, straightened};
use super::*;

/// A gable vent's frame: how wide across its face and how far it stands
/// out of the wall (3 cm), centred on the vent's outline.
const FRAME: (f32, f32) = (0.18, 0.1);
/// Its louvre blades: how far apart up the vent, how thick, how wide
/// (front to back), and how far their front edges tip down.
const SLAT: (f32, f32, f32) = (0.15, 0.022, 0.11);
const SLAT_TILT: f32 = 0.8;
/// A gable vent's sill: how thick, how far out past the frame, how far
/// past its sides, and how far its top tips down (radians).
const SILL: (f32, f32, f32) = (0.07, 0.08, 0.06);
const SILL_TIP: f32 = 0.12;
/// The dark plate behind the blades (the attic's dark), how thick.
const BACKING: f32 = 0.02;
/// What a gable vent keeps clear of: the roof's line over the gable (the
/// rake boards hang about 0.8 under it), the gable's sides, and its foot
/// (where a belly band runs).
const CLEAR_TOP: f32 = 1.2;
const CLEAR_SIDE: f32 = 0.6;
const CLEAR_FOOT: f32 = 0.9;
/// The colour of the dark behind a vent's blades or a soffit vent's slots.
const DARK: Color3 = Color3::new(0.03, 0.03, 0.03);

/// A plumbing vent pipe: its radius (a 3 inch pipe, 9 cm across), how far
/// it stands over the roof on its high side (a foot), its boot's flare
/// (how far out its foot reaches, and how high over the roof it rises)
/// and its flashing plate (along the eaves, up the slope, thick).
const PIPE: f32 = 0.127;
const PIPE_ABOVE: f32 = 0.9;
const COLLAR: (f32, f32) = (0.36, 0.35);
const PLATE: (f32, f32, f32) = (0.9, 1.15, 0.02);
/// How far a pipe's flashing plate lies over the roof's surface, clear of
/// a covering's courses.
const PLATE_OFF: f32 = 0.05;
/// How far under the roof's surface the plate's upper edge tucks: from just
/// above the boot up, the covering lies over it.
const PLATE_TUCK: f32 = 0.045;
/// How far up its slope a pipe comes through (from the eaves), and how
/// far it keeps from the slope's ends and from a chimney or skylight.
const PIPE_UP: f32 = 0.62;
const PIPE_CLEAR: f32 = 1.5;

/// A soffit vent strip: how wide its flange and its slots, and how far
/// under the soffit's underside it lies (so the two faces don't share a
/// plane and flicker).
const STRIP: (f32, f32) = (0.26, 0.15);
/// Its louvres along it: how many, how wide each.
const LOUVRES: (usize, f32) = (5, 0.016);
const UNDER_SOFFIT: f32 = 0.006;
/// A soffit grille: how long along the eaves and how wide across them,
/// how far apart, and how many louvre slots across it.
const GRILLE: (f32, f32) = (1.15, 0.5);
const GRILLE_SPACING: f32 = 8.0;
const GRILLE_SLOTS: usize = 10;
/// How wide its raised frame is.
const GRILLE_RIM: f32 = 0.045;

/// A louvred vent in a gable end (`GableVent`, `PlanGableVent`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GableVent {
    #[default]
    None,
    /// Under the peak, its two top sides at the roof's pitch.
    Triangle,
    Round,
    /// A half circle, its flat side down.
    HalfRound,
    Rectangle,
}

impl GableVent {
    pub const ALL: [GableVent; 5] = [
        GableVent::None,
        GableVent::Triangle,
        GableVent::Round,
        GableVent::HalfRound,
        GableVent::Rectangle,
    ];

    pub fn name(self) -> &'static str {
        match self {
            GableVent::None => "None",
            GableVent::Triangle => "Triangle",
            GableVent::Round => "Round",
            GableVent::HalfRound => "HalfRound",
            GableVent::Rectangle => "Rectangle",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> GableVent {
        match value {
            Some(Value::EnumItem(item)) => GableVent::ALL
                .into_iter()
                .find(|vent| vent.name() == item.item)
                .unwrap_or_default(),
            _ => GableVent::default(),
        }
    }
}

/// Vents in a plan's boxed soffits (`SoffitVents`, `PlanSoffitVents`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SoffitVents {
    #[default]
    None,
    /// A slotted strip down the middle of each soffit.
    Strip,
    /// A louvred grille every `GRILLE_SPACING`.
    Grilles,
}

impl SoffitVents {
    pub const ALL: [SoffitVents; 3] = [SoffitVents::None, SoffitVents::Strip, SoffitVents::Grilles];

    pub fn name(self) -> &'static str {
        match self {
            SoffitVents::None => "None",
            SoffitVents::Strip => "Strip",
            SoffitVents::Grilles => "Grilles",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> SoffitVents {
        match value {
            Some(Value::EnumItem(item)) => SoffitVents::ALL
                .into_iter()
                .find(|vents| vents.name() == item.item)
                .unwrap_or_default(),
            _ => SoffitVents::default(),
        }
    }
}

/// A PlanRoof's vents.
#[derive(Clone, Debug, PartialEq)]
pub struct RoofVents {
    /// The PlanRoof's.
    pub id: InstanceId,
    pub gable: GableVent,
    /// How many plumbing vent pipes come up through it.
    pub pipes: u32,
}

impl RoofVents {
    pub(super) fn of(id: InstanceId, item: &axcenity_core::Instance) -> RoofVents {
        RoofVents {
            id,
            gable: GableVent::of(item.property("GableVent")),
            pipes: number(item, "VentPipes", 0.0).clamp(0.0, 4.0).round() as u32,
        }
    }
}

/// The vents `roof` has in `plan`: its gable vents and vent pipes.
pub fn vent_blocks(plan: &Plan, layout: &Layout, roof: &Roof) -> Vec<Block> {
    let Some(vents) = plan.roof_vents.iter().find(|vents| vents.id == roof.id) else {
        return Vec::new();
    };
    let outlines = layout.roof_outlines(plan, roof);
    let faces = roof_faces(plan, &outlines, roof);
    let mut out = Vec::new();
    if vents.gable != GableVent::None {
        // The walls' top, and the outlines' edges (along the walls'
        // middles, anticlockwise) a gable can stand on.
        let base = roof_base(plan, &outlines, roof);
        let edges: Vec<Vec<(Vec2, Vec2)>> = outlines
            .iter()
            .map(|outline| {
                let outline = straightened(outline);
                let n = outline.len();
                (0..n).map(|i| (outline[i], outline[(i + 1) % n])).collect()
            })
            .collect();
        for gable in gables(&faces) {
            let Some(edge) = wall_edge(&edges, &gable) else {
                continue;
            };
            // Only a gable that rises from its wall (out at the rake's
            // overhang): a Dutch gable's small one stands back on the hips,
            // with no wall face under it.
            let wall = Vec2::new(gable.out.x, gable.out.z).dot((edge.0 + edge.1) / 2.0);
            if gable.out.dot(gable.points[0]) < wall - 0.01 {
                continue;
            }
            gable_vent(&mut out, plan, roof, (&gable, edge, base), vents.gable);
        }
    }
    if vents.pipes > 0 {
        pipes(&mut out, plan, layout, &faces, vents.pipes);
    }
    out
}

/// One gable end: its corners and which way it faces out (level), out
/// past its wall by the rakes' overhang, and the outline edge under it.
struct Gable {
    points: Vec<Vec3>,
    out: Vec3,
    edge: usize,
}

/// The outline edge (along the walls' middles) `gable` stands over: the
/// one of its number facing its way, nearest it.
fn wall_edge(edges: &[Vec<(Vec2, Vec2)>], gable: &Gable) -> Option<(Vec2, Vec2)> {
    let middle = gable.points.iter().copied().sum::<Vec3>() / gable.points.len() as f32;
    let middle = Vec2::new(middle.x, middle.z);
    let out = Vec2::new(gable.out.x, gable.out.z);
    edges
        .iter()
        .filter_map(|edges| edges.get(gable.edge).copied())
        .filter(|(a, b)| {
            let along = (*b - *a).normalize_or_zero();
            Vec2::new(along.y, -along.x).dot(out) > 0.99
        })
        .min_by(|x, y| {
            let d = |(a, b): &(Vec2, Vec2)| ((*a + *b) / 2.0).distance(middle);
            d(x).total_cmp(&d(y))
        })
}

/// `hull` (anticlockwise) cut to `s0..s1` across and over `y0`.
fn clipped(hull: &[Vec2], (s0, s1): (f32, f32), y0: f32) -> Vec<Vec2> {
    // Each cut keeps the side where `keep` is at least 0.
    let cut = |points: Vec<Vec2>, keep: &dyn Fn(Vec2) -> f32| -> Vec<Vec2> {
        let n = points.len();
        let mut out = Vec::new();
        for i in 0..n {
            let (a, b) = (points[i], points[(i + 1) % n]);
            let (ka, kb) = (keep(a), keep(b));
            if ka >= 0.0 {
                out.push(a);
            }
            if (ka >= 0.0) != (kb >= 0.0) {
                out.push(a + (b - a) * (ka / (ka - kb)));
            }
        }
        out
    };
    let points = cut(hull.to_vec(), &|p| p.x - s0);
    let points = cut(points, &|p| s1 - p.x);
    cut(points, &|p| p.y - y0)
}

/// The gable ends among `faces`: their upright triangles gathered by the
/// edge and the plane they're on.
fn gables(faces: &[RoofFace]) -> Vec<Gable> {
    let mut out: Vec<(usize, Gable)> = Vec::new();
    for face in faces.iter().filter(|face| face.kind == FaceKind::GableEnd) {
        let normal = Vec3::new(face.normal.x, 0.0, face.normal.z).normalize_or_zero();
        let plane = normal.dot(face.corners[0]);
        let same = |(edge, gable): &&mut (usize, Gable)| {
            *edge == face.edge
                && gable.out.dot(normal) > 0.999
                && (gable.out.dot(gable.points[0]) - plane).abs() < 0.01
        };
        match out.iter_mut().find(same) {
            Some((_, gable)) => gable.points.extend(face.corners),
            None => out.push((
                face.edge,
                Gable {
                    points: face.corners.to_vec(),
                    out: normal,
                    edge: face.edge,
                },
            )),
        }
    }
    out.into_iter().map(|(_, gable)| gable).collect()
}

/// A gable's shape seen from outside: its points as `(s, y)`, `s` along
/// `e` (to the right, seen from outside) and `y` up, round its outline
/// anticlockwise.
fn hull_of(gable: &Gable, e: Vec3) -> Vec<Vec2> {
    let points: Vec<DVec2> = gable
        .points
        .iter()
        .map(|p| DVec2::new(f64::from(e.dot(*p)), f64::from(p.y)))
        .collect();
    sweeps::hull(&points)
        .into_iter()
        .map(|p| Vec2::new(p.x as f32, p.y as f32))
        .collect()
}

/// Whether every point of `outline` (on a gable, `(s, y)`) keeps clear of
/// the gable's `hull`'s sides by `margin` past what it must.
fn fits(hull: &[Vec2], outline: &[Vec2], foot: f32, margin: f32) -> bool {
    let n = hull.len();
    outline.iter().all(|&p| {
        p.y >= foot + CLEAR_FOOT + margin
            && (0..n).all(|i| {
                let (a, b) = (hull[i], hull[(i + 1) % n]);
                let along = (b - a).normalize_or_zero();
                // Anticlockwise: out of the hull is each side's right.
                let out = Vec2::new(along.y, -along.x);
                let inside = -out.dot(p - a);
                if out.y > 0.3 {
                    inside >= CLEAR_TOP + margin
                } else if out.y < -0.3 {
                    true
                } else {
                    inside >= CLEAR_SIDE + margin
                }
            })
    })
}

/// How wide `hull` is at height `y`: its left and right `s` there.
fn across(hull: &[Vec2], y: f32) -> Option<(f32, f32)> {
    let n = hull.len();
    let mut hits = Vec::new();
    for i in 0..n {
        let (a, b) = (hull[i], hull[(i + 1) % n]);
        if (a.y - y) * (b.y - y) <= 0.0 && (a.y - b.y).abs() > 1e-6 {
            hits.push(a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y));
        }
    }
    let left = hits.iter().copied().fold(f32::MAX, f32::min);
    let right = hits.iter().copied().fold(f32::MIN, f32::max);
    (right > left).then_some((left, right))
}

/// A vent's outline, `(s, y)` round the point `(0, 0)` (its middle, or a
/// triangle's or half circle's foot), anticlockwise seen from outside;
/// `size` its width, `rise` a triangle's rise for each unit across.
fn vent_outline(vent: GableVent, size: f32, rise: f32) -> Vec<Vec2> {
    let circle = |from: f32, to: f32, steps: usize, r: f32| -> Vec<Vec2> {
        (0..=steps)
            .map(|i| {
                let a = from + (to - from) * i as f32 / steps as f32;
                Vec2::new(r * a.cos(), r * a.sin())
            })
            .collect()
    };
    let half = size / 2.0;
    match vent {
        GableVent::None => Vec::new(),
        GableVent::Triangle => vec![
            Vec2::new(-half, 0.0),
            Vec2::new(half, 0.0),
            Vec2::new(0.0, half * rise),
        ],
        GableVent::Round => {
            let mut ring = circle(0.0, std::f32::consts::TAU, 64, half);
            ring.pop();
            ring
        }
        GableVent::HalfRound => circle(0.0, std::f32::consts::PI, 32, half),
        GableVent::Rectangle => vec![
            Vec2::new(-half, -half * 1.35),
            Vec2::new(half, -half * 1.35),
            Vec2::new(half, half * 1.35),
            Vec2::new(-half, half * 1.35),
        ],
    }
}

/// `vent` in `gable`'s end over the outline edge `(a, b)` (along the
/// walls' middles) on walls whose top is `base`, sized to it and set as
/// high under its peak as it fits; none in a gable too small for it.
fn gable_vent(
    out: &mut Vec<Block>,
    plan: &Plan,
    roof: &Roof,
    (gable, (a, b), base): (&Gable, (Vec2, Vec2), f32),
    vent: GableVent,
) {
    let n = gable.out;
    let e = Vec3::Y.cross(n);
    // The gable's wall: its outer face, from corner to corner outside.
    let half = plan.settings.wall_thickness / 2.0;
    let along = (b - a).normalize_or_zero();
    let out_2d = Vec2::new(n.x, n.z);
    let (a_out, b_out) = (
        a - along * half + out_2d * half,
        b + along * half + out_2d * half,
    );
    let s_of = |p: Vec2| e.dot(Vec3::new(p.x, 0.0, p.y));
    let (s0, s1) = (s_of(a_out).min(s_of(b_out)), s_of(a_out).max(s_of(b_out)));
    let hull = clipped(&hull_of(gable, e), (s0, s1), base);
    if hull.len() < 3 {
        return;
    }
    let foot = hull.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let peak = hull
        .iter()
        .copied()
        .fold(Vec2::new(0.0, f32::MIN), |best, p| {
            if p.y > best.y + 1e-4 { p } else { best }
        });
    // The peak's middle: of a flat top (a clipped gable), its middle.
    let tops: Vec<f32> = hull
        .iter()
        .filter(|p| p.y > peak.y - 0.02)
        .map(|p| p.x)
        .collect();
    let middle = (tops.iter().copied().fold(f32::MAX, f32::min)
        + tops.iter().copied().fold(f32::MIN, f32::max))
        / 2.0;
    let Some((left, right)) = across(&hull, foot + 0.05) else {
        return;
    };
    // A lopsided gable (a shed's side wall) has none.
    if (middle - (left + right) / 2.0).abs() > (right - left) * 0.2 {
        return;
    }
    let width = right - left;
    let rise = roof.pitch.tan().max(0.05);
    let wanted = match vent {
        GableVent::Triangle => (width * 0.5).clamp(3.0, 10.0),
        GableVent::Round => (width * 0.16).clamp(1.6, 3.2),
        GableVent::HalfRound => (width * 0.28).clamp(2.4, 6.0),
        GableVent::Rectangle => (width * 0.1).clamp(1.3, 2.4),
        GableVent::None => return,
    };
    // As high as it fits under the peak, smaller when it doesn't.
    let margin = FRAME.0 / 2.0;
    let mut placed = None;
    'sizes: for k in 0..6 {
        let size = wanted * 0.85_f32.powi(k);
        let outline = vent_outline(vent, size, rise);
        let mut y = peak.y;
        while y > foot {
            let at: Vec<Vec2> = outline
                .iter()
                .map(|p| Vec2::new(middle + p.x, y + p.y))
                .collect();
            if fits(&hull, &at, foot, margin) {
                placed = Some((at, y));
                break 'sizes;
            }
            y -= 0.05;
        }
    }
    let Some((outline, base)) = placed else {
        return;
    };
    // On the finish's face: the gable's lies on the wall's outer face, the
    // finish out past it by its relief.
    let face = super::gables::reach_under(plan, (a + b) / 2.0) + 0.005;
    let on_face = a_out - along * along.dot(a_out);
    let origin = Vec3::new(on_face.x, 0.0, on_face.y);
    let origin = origin - e * e.dot(origin);
    let at = |s: f32, y: f32, z: f32| origin + e * s + Vec3::Y * y + n * z;
    let trim = super::trim_look(&plan.settings, Material::Plastic);
    let dark = part(Material::Plastic, DARK, 0.0);
    // Behind: a dark plate the shape of the vent, swept out of the wall
    // (the sweep's X is to the path's right, -e here).
    let profile: Vec<DVec2> = outline
        .iter()
        .map(|p| DVec2::new(f64::from(middle - p.x), f64::from(p.y - base)))
        .collect();
    let path = [at(middle, base, face), at(middle, base, face + BACKING)];
    out.extend(sweeps::swept(
        "GableVentBack",
        &profile,
        &path,
        &sweeps::open(),
        &dark,
    ));
    // The blades, level, their front edges tipped down, as long as the
    // vent is wide all the way up each (so no corner pokes past the
    // frame), set back inside the frame's depth.
    let bottom = outline.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let top = outline.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let turn =
        Quat::from_mat3(&glam::Mat3::from_cols(e, Vec3::Y, n)) * Quat::from_rotation_x(SLAT_TILT);
    let mut y = bottom + SLAT.0 / 2.0;
    while y < top - SLAT.0 / 3.0 {
        let reach = SLAT.2 / 2.0 * SLAT_TILT.sin() + SLAT.1;
        let span = [y - reach, y + reach].map(|y| across(&outline, y));
        if let [Some((l0, r0)), Some((l1, r1))] = span
            && r0.min(r1) - l0.max(l1) > 0.1
        {
            let (l, r) = (l0.max(l1), r0.min(r1));
            out.push(Block {
                name: "GableVentBlade",
                center: at((l + r) / 2.0, y, face + BACKING + 0.03),
                rotation: turn,
                size: Vec3::new(r - l, SLAT.1, SLAT.2),
                look: trim.clone(),
            });
        }
        y += SLAT.0;
    }
    // The frame round it, centred on its outline.
    frame(out, &outline, &at, face, &trim, vent == GableVent::Triangle);
    // Under a flat foot, a sill a little wider and further out than the
    // frame, its top tipped down to shed the rain.
    if vent != GableVent::Round {
        let outer = offset(&outline, FRAME.0 / 2.0);
        let low = outer.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let (l, r) = outer
            .iter()
            .filter(|p| p.y < low + 0.01)
            .fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p.x), r.max(p.x)));
        if r > l {
            let depth = FRAME.1 + SILL.1;
            out.push(Block {
                name: "GableVentSill",
                center: at((l + r) / 2.0, low - SILL.0 / 2.0, face + depth / 2.0),
                rotation: Quat::from_mat3(&glam::Mat3::from_cols(e, Vec3::Y, n))
                    * Quat::from_rotation_x(SILL_TIP),
                size: Vec3::new(r - l + 2.0 * SILL.2, SILL.0, depth),
                look: trim.clone(),
            });
        }
    }
}

/// A vent's frame round `outline`: one ring swept round it, or (for a
/// triangle, whose sharp corners a mitre would spike) a bar along each
/// side, their corners cut on the outline's offsets.
fn frame(
    out: &mut Vec<Block>,
    outline: &[Vec2],
    at: &impl Fn(f32, f32, f32) -> Vec3,
    face: f32,
    look: &Look,
    bars: bool,
) {
    let w = FRAME.0 / 2.0;
    let n = outline.len();
    if bars {
        let (outer, inner) = (offset(outline, w), offset(outline, -w));
        for i in 0..n {
            let j = (i + 1) % n;
            let quad = [outer[i], outer[j], inner[j], inner[i]];
            let base = (outline[i] + outline[j]) / 2.0;
            let profile: Vec<DVec2> = quad
                .iter()
                .map(|p| DVec2::new(f64::from(base.x - p.x), f64::from(p.y - base.y)))
                .collect();
            let path = [at(base.x, base.y, face), at(base.x, base.y, face + FRAME.1)];
            out.extend(sweeps::swept(
                "GableVentFrame",
                &profile,
                &path,
                &sweeps::open(),
                look,
            ));
        }
        return;
    }
    let path: Vec<Vec3> = outline.iter().map(|p| at(p.x, p.y, face)).collect();
    let normal = (at(0.0, 0.0, 1.0) - at(0.0, 0.0, 0.0)).as_dvec3();
    let how = Sweep {
        closed: true,
        up: normal,
        ..sweeps::open()
    };
    // Its face's edges eased, so they catch the light round the ring.
    let ease = 0.035;
    let ring = [
        (-w, 0.0),
        (w, 0.0),
        (w, FRAME.1 - ease),
        (w - ease, FRAME.1),
        (-w + ease, FRAME.1),
        (-w, FRAME.1 - ease),
    ]
    .map(|(x, y)| DVec2::new(f64::from(x), f64::from(y)));
    out.extend(sweeps::swept("GableVentFrame", &ring, &path, &how, look));
}

/// A convex outline (anticlockwise) moved `by` out (in, negative), each
/// side parallel to its own.
fn offset(outline: &[Vec2], by: f32) -> Vec<Vec2> {
    let n = outline.len();
    let out_of = |i: usize| {
        let along = (outline[(i + 1) % n] - outline[i]).normalize_or_zero();
        Vec2::new(along.y, -along.x)
    };
    (0..n)
        .map(|k| {
            let (a, b) = (out_of((k + n - 1) % n), out_of(k));
            let bisector = (a + b).normalize_or_zero();
            let cos = bisector.dot(b).max(0.2);
            outline[k] + bisector * (by / cos)
        })
        .collect()
}

/// The roof's top over `p` on the plan among `faces`: the highest there,
/// and that face.
fn roof_over<'a>(faces: &'a [&'a RoofFace], p: Vec2) -> Option<(f32, &'a RoofFace)> {
    let mut best: Option<(f32, &RoofFace)> = None;
    for face in faces {
        let [a, b, c] = face.corners.map(|v| (Vec2::new(v.x, v.z), v.y));
        let d = (b.0 - a.0).perp_dot(c.0 - a.0);
        if d.abs() < 1e-6 {
            continue;
        }
        let u = (p - a.0).perp_dot(c.0 - a.0) / d;
        let v = (b.0 - a.0).perp_dot(p - a.0) / d;
        if u < -1e-4 || v < -1e-4 || u + v > 1.0 + 1e-4 {
            continue;
        }
        let y = a.1 + (b.1 - a.1) * u + (c.1 - a.1) * v;
        if best.is_none_or(|(high, _)| y > high) {
            best = Some((y, face));
        }
    }
    best
}

/// `count` vent pipes up through the slope facing away from the plan's
/// first door (+Y on the plan without one), spread along it.
fn pipes(out: &mut Vec<Block>, plan: &Plan, layout: &Layout, faces: &[RoofFace], count: u32) {
    let slopes: Vec<&RoofFace> = faces.iter().filter(|f| f.kind == FaceKind::Slope).collect();
    if slopes.is_empty() {
        return;
    }
    let back = back_of(plan, faces);
    let level = |f: &RoofFace| Vec2::new(f.normal.x, f.normal.z).normalize_or_zero();
    // The edge whose slopes face most that way.
    let Some(best) = slopes
        .iter()
        .max_by(|a, b| level(a).dot(back).total_cmp(&level(b).dot(back)))
    else {
        return;
    };
    let side: Vec<&RoofFace> = slopes
        .iter()
        .copied()
        .filter(|f| f.edge == best.edge)
        .collect();
    let along = {
        let [a, b] = best.eave;
        Vec2::new(b.x - a.x, b.z - a.z).normalize_or_zero()
    };
    let up = Vec2::new(best.up_slope.x, best.up_slope.z).normalize_or_zero();
    let corners: Vec<Vec2> = side
        .iter()
        .flat_map(|f| f.corners.map(|c| Vec2::new(c.x, c.z)))
        .collect();
    let span = |d: Vec2| {
        corners.iter().fold((f32::MAX, f32::MIN), |(lo, hi), c| {
            (lo.min(c.dot(d)), hi.max(c.dot(d)))
        })
    };
    let ((a0, a1), (u0, u1)) = (span(along), span(up));
    if a1 - a0 < 2.0 * PIPE_CLEAR + 1.0 {
        return;
    }
    // What a pipe keeps clear of: chimneys' stacks and skylights.
    let mut keep_out: Vec<(Vec2, f32)> = plan
        .chimneys
        .iter()
        .filter_map(|chimney| super::chimney_footprint(plan, layout, chimney))
        .map(|(corners, _)| {
            let middle = corners.iter().copied().sum::<Vec2>() / 4.0;
            let reach = corners
                .iter()
                .map(|c| c.distance(middle))
                .fold(0.0, f32::max);
            (middle, reach)
        })
        .collect();
    keep_out.extend(
        plan.skylights
            .iter()
            .map(|s| (s.at, s.width.max(s.length) / 2.0 * std::f32::consts::SQRT_2)),
    );
    let clear = |p: Vec2| {
        keep_out
            .iter()
            .all(|(c, r)| p.distance(*c) > r + PIPE_CLEAR)
    };
    let pipe = part(Material::Plastic, Color3::new(0.82, 0.82, 0.8), 0.0);
    let boot = part(Material::Rubber, Color3::new(0.09, 0.09, 0.09), 0.0);
    let plate = part(Material::Metal, Color3::new(0.55, 0.56, 0.57), 0.0);
    let dark = part(Material::Plastic, DARK, 0.0);
    let from = a0 + PIPE_CLEAR;
    let length = a1 - PIPE_CLEAR - from;
    // Its flashing plate, with room round it, all on this slope and in one
    // plane (clear of a hip or the ridge's cap, which a narrowing hip slope
    // brings close, and of a mansard's knee).
    let on_slope = |p: Vec2| {
        let Some((_, face)) = roof_over(&side, p) else {
            return false;
        };
        let (across, below, above) = (PLATE.0 / 2.0 + 0.2, 0.6, PLATE.1 / 2.0 + 0.7);
        [
            (-across, -below),
            (across, -below),
            (-across, above),
            (across, above),
        ]
        .into_iter()
        .all(|(a, u)| {
            roof_over(&side, p + along * a + up * u)
                .is_some_and(|(_, at)| at.normal.normalize().dot(face.normal.normalize()) > 0.999)
        })
    };
    let mut placed: Vec<Vec2> = Vec::new();
    for k in 0..count {
        let share = (k as f32 + 0.5) / count as f32;
        let wanted = from + length * share;
        // Shifted along the slope a little either way to clear a chimney,
        // or down it where the slope narrows.
        let Some(p) = [PIPE_UP, 0.45, 0.3]
            .into_iter()
            .flat_map(|rise| {
                [0.0, 1.5, -1.5, 3.0, -3.0]
                    .map(|shift| along * (wanted + shift) + up * (u0 + (u1 - u0) * rise))
            })
            .find(|p| {
                clear(*p) && on_slope(*p) && placed.iter().all(|q| q.distance(*p) > PLATE.1 + 0.4)
            })
        else {
            continue;
        };
        placed.push(p);
        let Some((y, face)) = roof_over(&slopes, p) else {
            continue;
        };
        let lean = Vec2::new(face.normal.x, face.normal.z).length() / face.normal.y.max(0.05);
        let high = y + PIPE * lean;
        let top = high + PIPE_ABOVE;
        let at = |height: f32| Vec3::new(p.x, height, p.y);
        let upright = Sweep {
            up: DVec3::X,
            ..sweeps::open()
        };
        let round = |r: f32| -> Vec<DVec2> {
            (0..24)
                .map(|i| {
                    let a = std::f64::consts::TAU * f64::from(i) / 24.0;
                    DVec2::new(f64::from(r) * a.cos(), f64::from(r) * a.sin())
                })
                .collect()
        };
        out.extend(sweeps::swept(
            "VentPipe",
            &round(PIPE),
            &[at(y - 0.4), at(top)],
            &upright,
            &pipe,
        ));
        // Its open top: dark inside a thin rim.
        out.extend(sweeps::swept(
            "VentPipeTop",
            &round(PIPE - 0.025),
            &[at(top - 0.01), at(top + 0.004)],
            &upright,
            &dark,
        ));
        // The boot: a rubber cone flaring out onto the flashing plate
        // (turned round the pipe: a profile swept round a ring just
        // outside it, where the sweep's X points in), its foot under the
        // roof on its high side, and a collar hugging the pipe at its top.
        let foot = y - COLLAR.0 * lean - 0.02;
        let height = high + COLLAR.1 - foot;
        let hug = PIPE + 0.012;
        let ring: Vec<Vec3> = (0..24)
            .map(|i| {
                let a = std::f32::consts::TAU * i as f32 / 24.0;
                Vec3::new(p.x + hug * a.cos(), foot, p.y + hug * a.sin())
            })
            .collect();
        let cone: Vec<DVec2> = [
            (0.0, height),
            (-0.03, height),
            (hug - COLLAR.0 * 0.62, height * 0.18),
            (hug - COLLAR.0, 0.0),
            (0.0, 0.0),
        ]
        .map(|(x, y)| DVec2::new(f64::from(x), f64::from(y)))
        .to_vec();
        let turned = Sweep {
            closed: true,
            ..sweeps::open()
        };
        out.extend(sweeps::swept("VentPipeBoot", &cone, &ring, &turned, &boot));
        out.extend(sweeps::swept(
            "VentPipeCollar",
            &round(PIPE + 0.022),
            &[at(foot + height - 0.03), at(foot + height + 0.07)],
            &upright,
            &boot,
        ));
        let normal = face.normal.normalize_or_zero();
        let up_slope = face.up_slope.normalize_or_zero();
        // The plate's lower edge lies on the roof and its upper edge dips
        // just under it, tucked under the course above.
        let dip = (PLATE_OFF + PLATE_TUCK) / PLATE.1;
        out.push(Block {
            name: "VentPipeFlashing",
            center: at(y) + normal * (PLATE_OFF - PLATE_TUCK) / 2.0 + up_slope * 0.1,
            rotation: Quat::from_mat3(&glam::Mat3::from_cols(
                normal.cross(up_slope),
                normal,
                up_slope,
            )) * Quat::from_rotation_x(dip.atan()),
            size: Vec3::new(PLATE.0, PLATE.2, PLATE.1),
            look: plate.clone(),
        });
    }
}

/// The way the plan's back faces, on the plan: away from its first door
/// (from the middle of the roof's faces), +Y without one.
fn back_of(plan: &Plan, faces: &[RoofFace]) -> Vec2 {
    let points: Vec<Vec2> = faces
        .iter()
        .flat_map(|f| f.corners.map(|c| Vec2::new(c.x, c.z)))
        .collect();
    let middle = points.iter().copied().sum::<Vec2>() / points.len().max(1) as f32;
    let door = plan
        .openings
        .iter()
        .filter(|o| o.kind == OpeningKind::Door)
        .find_map(|o| {
            let wall = plan.walls.iter().find(|w| Some(w.id) == o.wall)?;
            Some(wall.start + (wall.end - wall.start).normalize_or_zero() * o.offset)
        });
    door.map(|d| (middle - d).normalize_or_zero())
        .filter(|d| *d != Vec2::ZERO)
        .unwrap_or(Vec2::Y)
}

/// The vents in one run of boxed soffit (`points`, along the eaves'
/// edge; `closed` round a hip roof), its underside at `underside` and
/// `overhang` deep: what the plan's `SoffitVents` asks for, `look` its
/// metal.
pub(super) fn soffit_vents(
    out: &mut Vec<Block>,
    plan: &Plan,
    (points, closed): (&[Vec2], bool),
    underside: f32,
    overhang: f32,
) {
    let kind = plan.settings.soffit_vents;
    if kind == SoffitVents::None || overhang < 0.6 || points.len() < 2 {
        return;
    }
    let metal = part(Material::Metal, Color3::new(0.9, 0.9, 0.88), 0.0);
    let dark = part(Material::Plastic, DARK, 0.0);
    // As the soffit's board is swept: at the path's right, mirrored
    // outward, so in from the eaves' edge is -X.
    let middle = -overhang / 2.0;
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| -> Vec<DVec2> {
        [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
            .map(|(x, y)| DVec2::new(f64::from(x), f64::from(y)))
            .to_vec()
    };
    let top = -UNDER_SOFFIT;
    let lift = |path: &[Vec2]| -> Vec<Vec3> {
        path.iter()
            .map(|p| Vec3::new(p.x, underside, p.y))
            .collect()
    };
    match kind {
        SoffitVents::None => {}
        SoffitVents::Strip => {
            let how = Sweep {
                closed,
                flip: true,
                ..sweeps::open()
            };
            // Short of the ends, by half the soffit's depth past where a
            // run meeting it at a corner would cross it.
            let path = if closed {
                points.to_vec()
            } else {
                trimmed(points, overhang / 2.0 + 0.3)
            };
            if path.len() < 2 {
                return;
            }
            let path = lift(&path);
            let (w, slot) = (STRIP.0 / 2.0, STRIP.1 / 2.0);
            for x in [(middle - w, middle - slot), (middle + slot, middle + w)] {
                let flange = rect(x.0, top - 0.014, x.1, top);
                out.extend(sweeps::swept("SoffitVent", &flange, &path, &how, &metal));
            }
            // Its vent between them: the dark behind, and louvres along it
            // (each a slanted bar, so one face catches the light).
            let slots = rect(middle - slot, top - 0.006, middle + slot, top - 0.002);
            out.extend(sweeps::swept("SoffitVentSlots", &slots, &path, &how, &dark));
            let (count, bar) = LOUVRES;
            let gap = (2.0 * slot - count as f32 * bar) / (count as f32 + 1.0);
            for k in 0..count {
                let x0 = middle - slot + gap + k as f32 * (bar + gap);
                let louvre: Vec<DVec2> = [
                    (x0, top - 0.014),
                    (x0 + bar, top - 0.014),
                    (x0 + bar + 0.008, top - 0.006),
                    (x0 + 0.008, top - 0.006),
                ]
                .map(|(x, y)| DVec2::new(f64::from(x), f64::from(y)))
                .to_vec();
                out.extend(sweeps::swept(
                    "SoffitVentLouvre",
                    &louvre,
                    &path,
                    &how,
                    &metal,
                ));
            }
        }
        SoffitVents::Grilles => {
            let how = Sweep {
                flip: true,
                ..sweeps::open()
            };
            let (w, l) = (GRILLE.1 / 2.0, GRILLE.0 / 2.0);
            for (at, along) in spots(points, closed) {
                let path = lift(&[at - along * l, at + along * l]);
                let plate = rect(middle - w, top - 0.012, middle + w, top);
                out.extend(sweeps::swept("SoffitGrille", &plate, &path, &how, &metal));
                // A raised frame round it, two bars across dividing it in
                // three, and fine dark slots along its length between.
                let rim = GRILLE_RIM;
                for x in [
                    (middle - w, middle - w + rim),
                    (middle + w - rim, middle + w),
                ] {
                    let rail = rect(x.0, top - 0.03, x.1, top - 0.012);
                    out.extend(sweeps::swept(
                        "SoffitGrilleFrame",
                        &rail,
                        &path,
                        &how,
                        &metal,
                    ));
                }
                // Between the rails, so no two faces share a plane; the
                // dividing bars a little shallower than the frame.
                for (t, half, deep, name) in [
                    (-1.0, rim, 0.03, "SoffitGrilleFrame"),
                    (1.0, rim, 0.03, "SoffitGrilleFrame"),
                    (-1.0 / 3.0, 0.012, 0.024, "SoffitGrilleBar"),
                    (1.0 / 3.0, 0.012, 0.024, "SoffitGrilleBar"),
                ] {
                    let across = rect(middle - w + rim, top - deep, middle + w - rim, top - 0.012);
                    let c = at + along * (t * (l - if half == rim { rim / 2.0 } else { 0.0 }));
                    let path = lift(&[c - along * (half / 2.0), c + along * (half / 2.0)]);
                    out.extend(sweeps::swept(name, &across, &path, &how, &metal));
                }
                let slots_path = lift(&[at - along * (l - rim), at + along * (l - rim)]);
                let inside = w - rim - 0.02;
                for k in 0..GRILLE_SLOTS {
                    let t = (k as f32 + 0.5) / GRILLE_SLOTS as f32 * 2.0 - 1.0;
                    let x = middle + t * inside;
                    let slot = rect(x - 0.007, top - 0.016, x + 0.007, top - 0.004);
                    out.extend(sweeps::swept(
                        "SoffitGrilleSlot",
                        &slot,
                        &slots_path,
                        &how,
                        &dark,
                    ));
                }
            }
        }
    }
}

/// `points` (a path) cut `by` short at each end.
fn trimmed(points: &[Vec2], by: f32) -> Vec<Vec2> {
    let length: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    if length <= 2.0 * by {
        return Vec::new();
    }
    let at = |d: f32| -> (usize, Vec2) {
        let mut gone = 0.0;
        for (i, w) in points.windows(2).enumerate() {
            let step = w[0].distance(w[1]);
            if gone + step >= d {
                return (i, w[0].lerp(w[1], (d - gone) / step.max(1e-6)));
            }
            gone += step;
        }
        (points.len() - 2, points[points.len() - 1])
    };
    let (i, start) = at(by);
    let (j, end) = at(length - by);
    let mut out = vec![start];
    out.extend_from_slice(&points[i + 1..=j]);
    out.push(end);
    out.dedup_by(|a, b| a.distance(*b) < 0.01);
    out
}

/// Where a run's soffit grilles go: every `GRILLE_SPACING` or so along
/// it, each on a straight stretch clear of its corners and ends, and the
/// way along there.
fn spots(points: &[Vec2], closed: bool) -> Vec<(Vec2, Vec2)> {
    let mut path = points.to_vec();
    if closed {
        path.push(points[0]);
    }
    let length: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let ends = if closed { 0.0 } else { 2.0 };
    let room = length - 2.0 * ends;
    if room < GRILLE.0 {
        return Vec::new();
    }
    let count = (room / GRILLE_SPACING).floor() as usize + 1;
    let step = room / count as f32;
    let mut out = Vec::new();
    for k in 0..count {
        let d = ends + step * (k as f32 + 0.5);
        let mut gone = 0.0;
        for w in path.windows(2) {
            let span = w[0].distance(w[1]);
            if d <= gone + span {
                let t = d - gone;
                // Clear of the stretch's corners.
                if t > GRILLE.0 / 2.0 + 0.5 && span - t > GRILLE.0 / 2.0 + 0.5 {
                    let along = (w[1] - w[0]) / span;
                    out.push((w[0] + along * t, along));
                }
                break;
            }
            gone += span;
        }
    }
    out
}
