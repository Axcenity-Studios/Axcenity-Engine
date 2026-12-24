//! Code Checks: the floor plan hints the Clearances overlay adds to its
//! door widths and stair limits (`docs/editor/measure.md`, "Code
//! Checks"). They're design hints drawn from the US residential code
//! (IRC) and the ADA, never a verdict that a building meets a code:
//!
//! - a hinged door whose swing reaches over stairs (or a stairwell from
//!   the level below), or over another door's swing;
//! - a room whose ceiling is under 7 ft over most of its floor (6 ft 8 in
//!   in a bathroom or laundry; IRC R305.1), or with something overhead,
//!   such as a beam, lower than 80 in (6 ft 8 in);
//! - stairs whose risers, or treads, differ by more than ⅜ in within the
//!   flight (IRC R318.7.5);
//! - a room with no door or opening into it (and none of a window), and a
//!   bedroom with no window or outside door to escape by.
//!
//! Like the rest of the overlay it only reads the floor plans. Ceilings
//! are measured from what the plan built, by rays up from the floor, so a
//! beam, a roof or the level above counts.

use axcenity_locale::tr;
use axcenity_procedural::floor_plan::{Swing, inside, swings};

use super::*;

/// The least ceiling height over most of a room: 7 ft (IRC R305.1).
const MIN_CEILING_M: f64 = 2.1336;
/// The same in a bathroom, toilet room or laundry: 6 ft 8 in.
const MIN_SERVICE_CEILING_M: f64 = 2.032;
/// The least clear height under anything overhead: 80 in (IRC R318.7.2
/// over stairs, ADA 307.4 for walking routes).
const MIN_OVERHEAD_M: f64 = 2.032;
/// The most a flight's risers, or its treads, may differ: ⅜ in (IRC
/// R318.7.5.1 and R318.7.5.2).
const MAX_SPREAD_M: f64 = 0.009_525;

/// Room names (any case) that get the lower ceiling limit.
const SERVICE_ROOMS: [&str; 6] = ["bath", "toilet", "wc", "laundry", "powder", "utility"];
/// A room whose name has this is a bedroom, which needs a way to escape.
const BEDROOM: &str = "bed";

/// Units above the floor the rays up start from, clear of floor finishes.
const RAY_START: f32 = 0.2;
/// Units in from a room's walls' middles that its ceiling is sampled.
const SAMPLE_INSET: f32 = 0.3;
/// The closest ceiling samples are to each other, in units, and the most
/// across a room.
const SAMPLE_SPACING: f32 = 0.75;
const SAMPLES_ACROSS: f32 = 8.0;
/// A sample this much lower than those on both sides of it is under
/// something (a beam), not a sloping ceiling.
const DIP: f32 = 0.1;
/// Units two outlines must overlap by to count: touching isn't hitting.
const OVERLAP: f32 = 0.02;
/// Points along a door swing's quarter circle.
const SWING_STEPS: usize = 12;

/// Every hint for `plan` (the FloorPlan `id`): its doors' swings and its
/// rooms.
pub(super) fn plan_hints(
    world: &World,
    id: InstanceId,
    plan: &Plan,
    layout: &Layout,
    out: &mut Clearances,
) {
    door_conflicts(plan, layout, out);
    room_hints(world, id, plan, layout, out);
}

/// Whether part `id` can be seen: not an unseen helper such as the ramp
/// smooth stairs are walked on by (Transparency 1).
pub(super) fn seen(world: &World, id: InstanceId) -> bool {
    world
        .get(id)
        .and_then(|instance| instance.property("Transparency"))
        .and_then(Value::as_number)
        .is_none_or(|transparency| transparency < 0.99)
}

/// The quarter circle `swing` sweeps on the floor, on the plan: its hinge,
/// then round from shut to open (convex).
fn sector(swing: &Swing) -> Vec<Vec2> {
    let mut points = vec![swing.hinge];
    for step in 0..=SWING_STEPS {
        let turn = std::f32::consts::FRAC_PI_2 * step as f32 / SWING_STEPS as f32;
        let reach = swing.shut * turn.cos() + swing.n * turn.sin();
        points.push(swing.hinge + reach * swing.width);
    }
    points
}

/// Whether two convex outlines (either way round) overlap by more than
/// [`OVERLAP`]: no edge of either separates them.
pub(super) fn overlaps(a: &[Vec2], b: &[Vec2]) -> bool {
    if a.len() < 3 || b.len() < 3 {
        return false;
    }
    let separated_by = |outline: &[Vec2]| {
        (0..outline.len()).any(|i| {
            let edge = outline[(i + 1) % outline.len()] - outline[i];
            let axis = edge.perp().normalize_or_zero();
            if axis == Vec2::ZERO {
                return false;
            }
            let span = |points: &[Vec2]| {
                points.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                    let at = p.dot(axis);
                    (lo.min(at), hi.max(at))
                })
            };
            let (a_lo, a_hi) = span(a);
            let (b_lo, b_hi) = span(b);
            a_hi <= b_lo + OVERLAP || b_hi <= a_lo + OVERLAP
        })
    };
    !separated_by(a) && !separated_by(b)
}

/// Each hinged leaf of `plan`'s doors whose swing reaches over stairs or
/// another door's swing: drawn amber, with a note on what it hits.
fn door_conflicts(plan: &Plan, layout: &Layout, out: &mut Clearances) {
    let leaves: Vec<(usize, Vec<Vec2>)> = plan
        .openings
        .iter()
        .enumerate()
        .flat_map(|(index, opening)| {
            swings(plan, layout, opening)
                .into_iter()
                .map(move |swing| (index, sector(&swing)))
        })
        .collect();
    let stairs: Vec<Vec<Vec2>> = plan
        .stairs
        .iter()
        .flat_map(|stair| stair.outlines())
        .chain(plan.wells_below.iter().cloned())
        .collect();
    let floor = 0.05;
    for (index, swept) in &leaves {
        let on_stairs = stairs.iter().any(|outline| overlaps(swept, outline));
        // A pair's two leaves meet in the middle; that's not a clash.
        let on_door = leaves
            .iter()
            .any(|(other, theirs)| other != index && overlaps(swept, theirs));
        if !on_stairs && !on_door {
            continue;
        }
        out.marks.push(ClearanceMark {
            points: swept.iter().map(|&p| plan.to_world(p, floor)).collect(),
            closed: true,
            ok: false,
        });
        let mut lines = Vec::new();
        if on_stairs {
            lines.push(tr("Door swings over the stairs").to_owned());
        }
        if on_door {
            lines.push(tr("Door swings into another door's swing").to_owned());
        }
        let middle = swept.iter().copied().sum::<Vec2>() / swept.len() as f32;
        out.notes.push(ClearanceNote {
            at: plan.to_world(middle, floor + 0.5),
            text: lines.join("\n"),
            ok: false,
        });
    }
}

/// How far `point` is from the nearest edge of `outline`.
fn edge_distance(outline: &[Vec2], point: Vec2) -> f32 {
    (0..outline.len())
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
            let ab = b - a;
            let t = ((point - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
            point.distance(a + ab * t)
        })
        .fold(f32::MAX, f32::min)
}

/// What a room's ceiling samples found: each sample's clear height (`None`
/// where nothing is overhead), on a grid.
struct Ceiling {
    grid: Vec<Vec<Option<Option<f32>>>>,
}

impl Ceiling {
    /// Every sample taken (`None` inside: open to the sky).
    fn heights(&self) -> impl Iterator<Item = Option<f32>> + '_ {
        self.grid.iter().flatten().filter_map(|cell| *cell)
    }

    /// The lowest sample that's lower than the samples on both sides of it,
    /// across or along (a beam or a duct, not a sloping ceiling).
    fn lowest_dip(&self) -> Option<f32> {
        let at = |i: isize, j: isize| -> Option<Option<f32>> {
            let row = self.grid.get(usize::try_from(i).ok()?)?;
            *row.get(usize::try_from(j).ok()?)?
        };
        let higher = |cell: Option<Option<f32>>, than: f32| match cell {
            Some(Some(height)) => height > than + DIP,
            Some(None) => true,
            None => false,
        };
        let mut lowest: Option<f32> = None;
        for (i, row) in self.grid.iter().enumerate() {
            for (j, cell) in row.iter().enumerate() {
                let Some(Some(height)) = *cell else {
                    continue;
                };
                let (i, j) = (i as isize, j as isize);
                let across = higher(at(i - 1, j), height) && higher(at(i + 1, j), height);
                let along = higher(at(i, j - 1), height) && higher(at(i, j + 1), height);
                if (across || along) && lowest.is_none_or(|low| height < low) {
                    lowest = Some(height);
                }
            }
        }
        lowest
    }
}

/// Samples the clear height over a room `outline` (on its plan) by rays
/// up from just above its floor to the first of `parts` overhead. Points
/// over stairs and stairwells (`skip`) aren't sampled.
fn ceiling(
    world: &World,
    plan: &Plan,
    outline: &[Vec2],
    skip: &[Vec<Vec2>],
    parts: &[InstanceId],
) -> Ceiling {
    let (lo, hi) = outline.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), &p| {
        (lo.min(p), hi.max(p))
    });
    let inset = plan.settings.wall_thickness / 2.0 + SAMPLE_INSET;
    let size = hi - lo;
    let step = (size.max_element() / SAMPLES_ACROSS).max(SAMPLE_SPACING);
    let count = |extent: f32| ((extent / step).floor() as usize).max(1);
    let (across, along) = (count(size.x), count(size.y));
    let gap = Vec2::new(size.x / across as f32, size.y / along as f32);
    let grid = (0..across)
        .map(|i| {
            (0..along)
                .map(|j| {
                    let point = lo + gap * Vec2::new(i as f32 + 0.5, j as f32 + 0.5);
                    let sampled = inside(outline, point)
                        && edge_distance(outline, point) >= inset
                        && !skip.iter().any(|well| inside(well, point));
                    sampled.then(|| {
                        let ray = Ray {
                            origin: plan.to_world(point, RAY_START),
                            direction: Vec3::Y,
                        };
                        parts
                            .iter()
                            .filter_map(|&part| axcenity_scene::part_hit(world, part, ray))
                            .map(|hit| hit.distance)
                            .min_by(f32::total_cmp)
                            .map(|distance| distance + RAY_START)
                    })
                })
                .collect()
        })
        .collect();
    Ceiling { grid }
}

/// Which side of each of `plan`'s openings is which: points just past each
/// face of its wall at its middle, with its kind.
fn opening_sides(plan: &Plan) -> Vec<(OpeningKind, Vec2, Vec2)> {
    plan.openings
        .iter()
        .filter_map(|opening| {
            let hole = plan.hole(opening)?;
            let wall = &plan.walls[opening.wall.and_then(|id| plan.wall_index(id))?];
            let d = wall.direction();
            let middle = wall.start + d * (hole.from + hole.to) / 2.0;
            let reach = d.perp() * (wall.thickness / 2.0 + 0.2);
            Some((opening.kind, middle + reach, middle - reach))
        })
        .collect()
}

/// Each room's hints: its ceiling, and its ways in and out.
fn room_hints(world: &World, id: InstanceId, plan: &Plan, layout: &Layout, out: &mut Clearances) {
    if plan.rooms.is_empty() {
        return;
    }
    let spaces = layout.spaces(plan);
    let sides = opening_sides(plan);
    let parts: Vec<InstanceId> = world
        .descendants(id)
        .into_iter()
        .filter(|&part| seen(world, part))
        .collect();
    let stairs: Vec<Vec<Vec2>> = plan
        .stairs
        .iter()
        .flat_map(|stair| stair.outlines())
        .chain(plan.wells_below.iter().cloned())
        .collect();
    let outside = |point: Vec2| !spaces.iter().any(|space| inside(space, point));
    for room in &plan.rooms {
        let Some(outline) = layout.room(plan, room.point) else {
            continue;
        };
        let name = world
            .get(room.id)
            .map(|instance| instance.name().to_lowercase())
            .unwrap_or_default();
        let mut lines = Vec::new();
        let mut ok = true;

        // Its ceiling.
        let service = SERVICE_ROOMS.iter().any(|word| name.contains(word));
        let limit = units(if service {
            MIN_SERVICE_CEILING_M
        } else {
            MIN_CEILING_M
        });
        let found = ceiling(world, plan, &outline, &stairs, &parts);
        let heights: Vec<Option<f32>> = found.heights().collect();
        let covered: Vec<f32> = heights.iter().flatten().copied().collect();
        if !covered.is_empty() {
            let low = covered.iter().copied().fold(f32::MAX, f32::min);
            let high = covered.iter().copied().fold(f32::MIN, f32::max);
            lines.push(if high - low < DIP {
                tr_args(
                    "Ceiling {height}",
                    &[("height", &lengths::text(f64::from(low)))],
                )
            } else {
                tr_args(
                    "Ceiling {low} to {high}",
                    &[
                        ("low", &lengths::text(f64::from(low))),
                        ("high", &lengths::text(f64::from(high))),
                    ],
                )
            });
            let tall = heights
                .iter()
                .filter(|height| height.is_none_or(|h| h >= limit - 1e-3))
                .count();
            if tall * 2 < heights.len() {
                ok = false;
                lines.push(tr_args(
                    "Under {limit} over most of the floor",
                    &[("limit", &lengths::text(f64::from(limit)))],
                ));
            }
            if let Some(dip) = found.lowest_dip()
                && dip < units(MIN_OVERHEAD_M) - 1e-3
            {
                ok = false;
                lines.push(tr_args(
                    "Something overhead at {height}, under {limit}",
                    &[
                        ("height", &lengths::text(f64::from(dip))),
                        ("limit", &lengths::text(f64::from(units(MIN_OVERHEAD_M)))),
                    ],
                ));
            }
        }

        // Its ways in and out: doors and openings on its walls, stairs in
        // it (or up into it from the level below), and windows.
        let mut ways_in = stairs.iter().any(|well| {
            let middle = well.iter().copied().sum::<Vec2>() / well.len().max(1) as f32;
            inside(&outline, middle)
        });
        let mut windows = false;
        let mut outside_door = false;
        for &(kind, a, b) in &sides {
            let (here, there) = match (inside(&outline, a), inside(&outline, b)) {
                (true, _) => (a, b),
                (_, true) => (b, a),
                _ => continue,
            };
            let _ = here;
            match kind {
                OpeningKind::Window => windows = true,
                OpeningKind::Door | OpeningKind::Opening => {
                    ways_in = true;
                    outside_door |= outside(there);
                }
            }
        }
        if !ways_in {
            ok = false;
            lines.push(if windows {
                tr("No door or opening into this room").to_owned()
            } else {
                tr("No door, opening or window: no way in or out").to_owned()
            });
        }
        if name.contains(BEDROOM) && !windows && !outside_door {
            ok = false;
            lines.push(tr("A bedroom needs a window or outside door to escape by").to_owned());
        }

        if lines.is_empty() {
            continue;
        }
        out.notes.push(ClearanceNote {
            at: plan.to_world(room.point, 1.5),
            text: lines.join("\n"),
            ok,
        });
    }
}

/// Where each nosing's edge really is along a stair's line: the sampled
/// `nosings` (each `(along, height)`, found every `step` units) moved back
/// to where `surface` first reaches their height, to well under a
/// millimetre.
pub(super) fn refined_nosings(
    surface: impl Fn(f32) -> Option<f32>,
    nosings: &[(f32, f32)],
    step: f32,
) -> Vec<f32> {
    nosings
        .iter()
        .map(|&(along, height)| {
            let up = |at: f32| surface(at).is_some_and(|s| s > height - 0.025);
            if !up(along) {
                return along;
            }
            let (mut low, mut high) = ((along - step).max(0.0), along);
            if up(low) {
                return along;
            }
            for _ in 0..7 {
                let middle = (low + high) / 2.0;
                if up(middle) {
                    high = middle;
                } else {
                    low = middle;
                }
            }
            high
        })
        .collect()
}

/// The note lines and verdict for how even a flight is: its risers' and
/// its treads' tallest and shortest within ⅜ in of each other.
pub(super) fn evenness(risers: &[f32], treads: &[f32]) -> (Vec<String>, bool) {
    let spread = |values: &[f32]| {
        let high = values.iter().copied().fold(f32::MIN, f32::max);
        let low = values.iter().copied().fold(f32::MAX, f32::min);
        (values.len() > 1).then_some(high - low)
    };
    let limit = units(MAX_SPREAD_M);
    let limit_text = lengths::text(f64::from(limit));
    let mut lines = Vec::new();
    let mut ok = true;
    if let Some(spread) = spread(risers)
        && spread > limit + 1e-4
    {
        ok = false;
        lines.push(tr_args(
            "Risers differ by {amount}, over {limit}",
            &[
                ("amount", &lengths::text(f64::from(spread))),
                ("limit", &limit_text),
            ],
        ));
    }
    if let Some(spread) = spread(treads)
        && spread > limit + 1e-4
    {
        ok = false;
        lines.push(tr_args(
            "Treads differ by {amount}, over {limit}",
            &[
                ("amount", &lengths::text(f64::from(spread))),
                ("limit", &limit_text),
            ],
        ));
    }
    (lines, ok)
}

/// The Floor Plan panel's Code Checks switch (the Clearances overlay, `on`),
/// saying while it's on how many notes there are to look at.
pub(in crate::app) fn toggle(ui: &mut egui::Ui, on: &mut bool, to_review: Option<usize>) {
    use crate::widgets::Tip;
    let colors = theme::palette(ui.ctx());
    let label = theme::with_icon(icons::RULER, "Code Checks");
    let (text, tip) = match to_review.filter(|_| *on) {
        Some(0) => (
            egui::RichText::new(label),
            "All clear: nothing the checks look for was found.".to_owned(),
        ),
        Some(count) => (
            egui::RichText::new(format!("{label} · {count}")).color(colors.warning),
            format!("{count} to review: the amber notes in the Scene view say what to look at."),
        ),
        None => (egui::RichText::new(label), String::new()),
    };
    let about = "Mark common building-code problems in the Scene view: doors swinging over stairs or each other, low ceilings and beams, uneven or steep stairs, narrow doors, and rooms with no way in or out. Green meets the limit, amber doesn't. These are design hints from the US residential code (IRC) and the ADA, not a code review: your local code and building official decide. Also View > Overlays > Code Checks.";
    let tip = if tip.is_empty() {
        about.to_owned()
    } else {
        format!("{tip}\n\n{about}")
    };
    if ui.selectable_label(*on, text).tip(tip).clicked() {
        *on = !*on;
    }
}

#[cfg(test)]
#[path = "code_checks_tests.rs"]
mod tests;
