//! A SplineScatter's layout: which model goes where, turned and scaled how.
//!
//! Spots go along the curve every `Spacing` units, or, with `FillInside`
//! on a Closed spline, at random inside it, `Density` per 100 square
//! units. Each spot draws from its own generator, seeded by `Seed` and the
//! spot's number, in a fixed order: (inside, its place,) the model, the
//! turn, the scale, then the sideways offset. Then it's stood on the
//! surface below, upright or along the surface, and left out where that's
//! steeper than `MaxSlope`.
//!
//! What's done to single trees by hand is kept by place, not by spot
//! number, so it stays where it was done when the line gets longer or its
//! spacing changes (the coordinator, 2026-12-29: a tree taken away in front
//! of a door stays away from the door). A tree taken away (`RemovedSpots`)
//! is remembered by where it grew; one moved (`MovedSpots`) by where it
//! grew, where it was put and how it looked. Each is matched to the
//! nearest spot within half a spacing of where it grew: that spot is left
//! empty, and a moved tree stands where it was put whether a spot matched
//! or not.

use axcenity_core::spline::SplineCurve;
use axcenity_core::{Instance, Value};
use glam::{Quat, Vec2, Vec3};

use crate::bend::frame;
use crate::rng::Rng;

/// Models one scatter places, at most.
pub const MAX_MODELS: usize = 5000;
/// The smallest spacing along the curve, in units.
const MIN_SPACING: f32 = 0.5;
/// Tries at a random place inside before a spot is given up.
const TRIES: usize = 32;

/// A SplineScatter's settings, read from its properties.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub models: Vec<String>,
    pub seed: u64,
    pub spacing: f32,
    pub fill_inside: bool,
    pub density: f32,
    pub rotation: Vec2,
    pub scale: Vec2,
    pub offset: f32,
    pub align: bool,
    pub max_slope: f32,
    /// Where the trees taken away by hand grew, across the ground (X, Z).
    pub removed: Vec<Vec2>,
    /// The trees moved by hand.
    pub moved: Vec<Moved>,
}

/// A tree moved by hand: where it grew and where it was put, across the
/// ground (X, Z), and how it looked, so it stays the same tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Moved {
    pub from: Vec2,
    pub to: Vec2,
    pub model: String,
    /// Its turn round its up, in degrees.
    pub yaw: f32,
    pub scale: f32,
}

/// A place across the ground to a thousandth of a unit, as the hand edits
/// are written, to name a moved tree by where it grew.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Mark(i64, i64);

impl Mark {
    pub fn of(point: Vec2) -> Self {
        Mark(
            (point.x * 1000.0).round() as i64,
            (point.y * 1000.0).round() as i64,
        )
    }
}

/// Which placed model this is: the spot it grew at, by number (which
/// shifts when the curve or the spacing changes), or a tree moved by hand,
/// by where it grew.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spot {
    Grown(usize),
    Moved(Mark),
}

/// The SplineScatter property listing where the trees taken away by hand
/// grew.
pub const REMOVED_SPOTS: &str = "RemovedSpots";
/// The SplineScatter property listing the trees moved by hand.
pub const MOVED_SPOTS: &str = "MovedSpots";

/// `x,z` as a place, if both are finite numbers.
fn place(text: &str) -> Option<Vec2> {
    let (x, z) = text.trim().split_once(',')?;
    let (x, z) = (x.trim().parse::<f32>().ok()?, z.trim().parse::<f32>().ok()?);
    (x.is_finite() && z.is_finite()).then(|| Vec2::new(x, z))
}

/// A place written to a thousandth.
fn write_place(point: Vec2) -> String {
    format!("{},{}", round(point.x), round(point.y))
}

/// The places in a `RemovedSpots` value: `x,z` separated by semicolons or
/// spaces; anything else is skipped, and each place is kept once.
pub fn parse_removed(text: &str) -> Vec<Vec2> {
    let mut removed: Vec<Vec2> = Vec::new();
    for word in text.split([' ', ';']) {
        if let Some(point) = place(word)
            && !removed
                .iter()
                .any(|&known| Mark::of(known) == Mark::of(point))
        {
            removed.push(point);
        }
    }
    removed
}

/// `removed` as a `RemovedSpots` value.
pub fn write_removed(removed: &[Vec2]) -> String {
    let mut marks: Vec<Mark> = Vec::new();
    let mut words = Vec::new();
    for &point in removed {
        if !marks.contains(&Mark::of(point)) {
            marks.push(Mark::of(point));
            words.push(write_place(point));
        }
    }
    words.join(" ")
}

/// The moves in a `MovedSpots` value: `x,z>x,z yaw scale model` separated
/// by semicolons (the model last, as it may hold spaces); anything else is
/// skipped, and a later move of the tree grown at the same place wins.
pub fn parse_moved(text: &str) -> Vec<Moved> {
    let mut moved: Vec<Moved> = Vec::new();
    for entry in text.split(';') {
        let mut fields = entry.trim().splitn(4, ' ');
        let (Some(places), Some(yaw), Some(scale), Some(model)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let Some((from, to)) = places.split_once('>') else {
            continue;
        };
        let (Some(from), Some(to), Ok(yaw), Ok(scale)) = (
            place(from),
            place(to),
            yaw.parse::<f32>(),
            scale.parse::<f32>(),
        ) else {
            continue;
        };
        let model = model.trim();
        if !(yaw.is_finite() && scale.is_finite() && scale > 0.0) || model.is_empty() {
            continue;
        }
        moved.retain(|known| Mark::of(known.from) != Mark::of(from));
        moved.push(Moved {
            from,
            to,
            model: model.to_owned(),
            yaw,
            scale,
        });
    }
    moved
}

/// `moved` as a `MovedSpots` value.
pub fn write_moved(moved: &[Moved]) -> String {
    moved
        .iter()
        .map(|tree| {
            format!(
                "{}>{} {} {} {}",
                write_place(tree.from),
                write_place(tree.to),
                round(tree.yaw),
                round(tree.scale),
                tree.model
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// To a thousandth, so the saved text stays short.
fn round(value: f32) -> f32 {
    (value * 1000.0).round() / 1000.0
}

/// A SplineScatter's trees taken away and moved by hand, from its
/// properties.
pub fn hand_edits(instance: &Instance) -> (Vec<Vec2>, Vec<Moved>) {
    let text = |key| match instance.property(key) {
        Some(Value::String(text)) => text.as_str(),
        _ => "",
    };
    (
        parse_removed(text(REMOVED_SPOTS)),
        parse_moved(text(MOVED_SPOTS)),
    )
}

/// One placed model: which it is, where it grew (across the ground), its
/// file, turn round its up (degrees) and scale as drawn, the middle of its
/// box, its turn, and its size (the model's own, scaled).
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub spot: Spot,
    pub grown: Vec2,
    pub model: String,
    pub yaw: f32,
    pub scale: f32,
    pub position: Vec3,
    pub rotation: Quat,
    pub size: Vec3,
}

/// One spot's draw: its number, where it grows, which model, its turn and
/// its scale.
struct Drawn {
    spot: usize,
    point: Vec3,
    model: usize,
    yaw: f32,
    scale: f32,
}

/// The layout along (or inside) `curve`. `size_of` gives a model's own
/// size, or `None` when it can't be loaded (its spots stay empty);
/// `below` the surface under a point and which way it faces.
pub fn layout(
    curve: &SplineCurve,
    settings: &Settings,
    size_of: impl Fn(&str) -> Option<Vec3>,
    below: impl Fn(Vec3) -> Option<(Vec3, Vec3)>,
) -> Vec<Placed> {
    if settings.models.is_empty() {
        return Vec::new();
    }
    let filled = settings.fill_inside && curve.closed() && curve.length() > 0.0;
    let spots = if filled {
        inside(curve, settings)
    } else {
        along(curve, settings)
    };
    let drawn: Vec<Drawn> = spots
        .into_iter()
        .map(|(spot, mut rng, point, right)| {
            let model = rng.below(settings.models.len());
            let yaw = rng.range(settings.rotation.x, settings.rotation.y);
            let scale = rng.range(settings.scale.x, settings.scale.y).max(0.01);
            let sideways = rng.range(-settings.offset, settings.offset);
            Drawn {
                spot,
                point: point + right * sideways,
                model,
                yaw,
                scale,
            }
        })
        .collect();
    let taken = matched(&drawn, settings, reach(settings, filled));
    let stand = |point: Vec3, model: &str, yaw: f32, scale: f32, steep_too: bool| {
        let (ground, up) = match below(point) {
            Some((ground, normal)) => {
                let slope = normal.angle_between(Vec3::Y).to_degrees();
                if slope > settings.max_slope && !steep_too {
                    return None;
                }
                (ground, if settings.align { normal } else { Vec3::Y })
            }
            None => (point, Vec3::Y),
        };
        let size = size_of(model)? * scale;
        let rotation =
            Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(yaw.to_radians());
        Some((ground + up * (size.y / 2.0), rotation, size))
    };
    let mut placed: Vec<Placed> = drawn
        .iter()
        .enumerate()
        .filter(|(at, _)| !taken[*at])
        .filter_map(|(_, spot)| {
            let model = &settings.models[spot.model];
            let (position, rotation, size) = stand(spot.point, model, spot.yaw, spot.scale, false)?;
            Some(Placed {
                spot: Spot::Grown(spot.spot),
                grown: Vec2::new(spot.point.x, spot.point.z),
                model: model.clone(),
                yaw: spot.yaw,
                scale: spot.scale,
                position,
                rotation,
                size,
            })
        })
        .collect();
    // A moved tree stands where it was put, on whatever is there, steep
    // or not: it was put there by hand.
    // Its height to look down from: the nearest spot's, as the curve's.
    let start = curve.position_at_distance(0.0).y;
    for tree in &settings.moved {
        let height = drawn
            .iter()
            .min_by(|a, b| {
                let to = |spot: &Drawn| Vec2::new(spot.point.x, spot.point.z).distance(tree.to);
                to(a).total_cmp(&to(b))
            })
            .map_or(start, |spot| spot.point.y);
        let point = Vec3::new(tree.to.x, height, tree.to.y);
        if let Some((position, rotation, size)) =
            stand(point, &tree.model, tree.yaw, tree.scale, true)
        {
            placed.push(Placed {
                spot: Spot::Moved(Mark::of(tree.from)),
                grown: tree.from,
                model: tree.model.clone(),
                yaw: tree.yaw,
                scale: tree.scale,
                position,
                rotation,
                size,
            });
        }
    }
    placed
}

/// How far from where a hand-edited tree grew a spot may be to be the
/// same tree: half the spacing along the curve, or inside, half the
/// average distance between spots at the density.
fn reach(settings: &Settings, filled: bool) -> f32 {
    if filled {
        0.5 * (100.0 / settings.density.max(1e-3)).sqrt()
    } else {
        0.5 * settings.spacing.max(MIN_SPACING)
    }
}

/// Which of the `drawn` spots a hand edit takes (taken away, or moved
/// elsewhere): each edit the nearest spot within `reach` of where its tree
/// grew, nearest pairs first, so two edits never take the same spot.
fn matched(drawn: &[Drawn], settings: &Settings, reach: f32) -> Vec<bool> {
    let edits: Vec<Vec2> = settings
        .removed
        .iter()
        .copied()
        .chain(settings.moved.iter().map(|tree| tree.from))
        .collect();
    let mut taken = vec![false; drawn.len()];
    if edits.is_empty() {
        return taken;
    }
    let mut pairs: Vec<(f32, usize, usize)> = Vec::new();
    for (edit, &grew) in edits.iter().enumerate() {
        for (at, spot) in drawn.iter().enumerate() {
            let distance = Vec2::new(spot.point.x, spot.point.z).distance(grew);
            if distance <= reach {
                pairs.push((distance, edit, at));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut used = vec![false; edits.len()];
    for (_, edit, at) in pairs {
        if !used[edit] && !taken[at] {
            used[edit] = true;
            taken[at] = true;
        }
    }
    taken
}

/// Spots every `spacing` units along the curve (a closed curve's end is
/// its start, so it isn't used twice), with the curve's flat right.
fn along(curve: &SplineCurve, settings: &Settings) -> Vec<(usize, Rng, Vec3, Vec3)> {
    let spacing = settings.spacing.max(MIN_SPACING);
    let length = curve.length();
    let steps = (length / spacing).floor() as usize;
    let count = if curve.closed() {
        steps.max(1)
    } else {
        steps + 1
    };
    (0..count.min(MAX_MODELS))
        .map(|i| {
            let (point, right, _, _) = frame(curve, i as f32 * spacing);
            let flat = Vec3::new(right.x, 0.0, right.z).normalize_or(Vec3::X);
            (i, Rng::new(settings.seed, i as u64), point, flat)
        })
        .collect()
}

/// Random spots inside a closed curve, seen from above, at `density` per
/// 100 square units, at the curve's average height.
fn inside(curve: &SplineCurve, settings: &Settings) -> Vec<(usize, Rng, Vec3, Vec3)> {
    let outline: Vec<Vec3> = curve
        .polyline(1.0)
        .into_iter()
        .map(|p| Vec3::new(p.x, p.y, p.z))
        .collect();
    let flat: Vec<Vec2> = outline.iter().map(|p| Vec2::new(p.x, p.z)).collect();
    let height = outline.iter().map(|p| p.y).sum::<f32>() / outline.len().max(1) as f32;
    let (min, max) = flat
        .iter()
        .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(min, max), &p| {
            (min.min(p), max.max(p))
        });
    let count =
        ((area(&flat) * settings.density.max(0.0) / 100.0).round() as usize).min(MAX_MODELS);
    (0..count)
        .filter_map(|k| {
            let mut rng = Rng::new(settings.seed, k as u64);
            for _ in 0..TRIES {
                let at = Vec2::new(rng.range(min.x, max.x), rng.range(min.y, max.y));
                if contains(&flat, at) {
                    return Some((k, rng, Vec3::new(at.x, height, at.y), Vec3::X));
                }
            }
            None
        })
        .collect()
}

/// The area inside a closed outline (the shoelace formula).
fn area(outline: &[Vec2]) -> f32 {
    let n = outline.len();
    (0..n)
        .map(|i| outline[i].perp_dot(outline[(i + 1) % n]))
        .sum::<f32>()
        .abs()
        / 2.0
}

/// Whether `point` is inside the closed outline (even-odd rule).
fn contains(outline: &[Vec2], point: Vec2) -> bool {
    let n = outline.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        if (a.y > point.y) != (b.y > point.y)
            && point.x < a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x)
        {
            inside = !inside;
        }
    }
    inside
}
