//! The Clearances overlay (View > Overlays > Clearances;
//! `docs/editor/measure.md`): checks every floor plan's doors and straight
//! stairs against common building limits, and keeps the marks it draws
//! (`viewport/clearance.rs`) in step with the shown world.
//!
//! It only reads floor plans (`procedural::floor_plan`), never changes
//! them. Stairs are measured from what they built, not from their
//! settings: rays down onto a stair's own parts find each riser and
//! tread, and rays up from each nosing find what's overhead, so a beam or
//! a floor drawn by hand counts as much as the floor plan's own floors.

use std::time::Duration;

use axcenity_editor_kit::lengths;
use axcenity_locale::tr_args;
use axcenity_procedural::floor_plan::{Layout, OpeningKind, Plan, StairShape, inside_side};
use axcenity_render::glam::{Vec2, Vec3};
use axcenity_scene::Ray;

use super::*;
use crate::viewport::clearance::{ClearanceMark, ClearanceNote, Clearances};

// Door swings, ceilings, even stairs and ways in and out.
pub(super) mod code_checks;

/// The limits, from the US residential code (IRC R311.7) and the ADA's
/// door width, in metres; shown in the unit chosen in Settings.
/// A stair's tallest riser: 7¾ in.
const MAX_RISER_M: f64 = 0.196_85;
/// A stair's shallowest tread: 10 in.
const MIN_TREAD_M: f64 = 0.254;
/// Clear height over a stair's nosings: 6 ft 8 in.
const MIN_HEADROOM_M: f64 = 2.032;
/// A door's opening: 32 in (the ADA's clear width, here the hole's).
const MIN_DOOR_M: f64 = 0.8128;

/// Steps between the rays down a stair's walking line, in units.
const SAMPLE_STEP: f32 = 0.05;
/// A height change smaller than this along a stair is the same tread.
const SMALLEST_RISER: f32 = 0.05;
/// A "tread" longer than this is a landing, and isn't checked.
const LONGEST_TREAD: f32 = 2.5;
/// The least time between two checks while the world keeps changing.
const RECHECK_INTERVAL: Duration = Duration::from_millis(300);

fn units(metres: f64) -> f32 {
    (metres * axcenity_core::units::UNITS_PER_METRE) as f32
}

/// The last marks worked out, and the world revision they're for.
pub(super) struct ClearanceCache {
    pub(super) clearances: Clearances,
    revision: u64,
    built: Instant,
}

impl ClearanceCache {
    /// How many notes say something doesn't meet its limit.
    pub(super) fn to_review(&self) -> usize {
        self.clearances.notes.iter().filter(|note| !note.ok).count()
    }
}

/// What a walk up a stair found: each riser's height, each tread's depth
/// (landings left out), and each nosing (how far along, how high).
#[derive(Clone, Debug, Default, PartialEq)]
struct Steps {
    risers: Vec<f32>,
    treads: Vec<f32>,
    nosings: Vec<(f32, f32)>,
}

/// Reads the steps from heights sampled along a stair's walking line
/// (`(along, height)`, in order; `None` where nothing was under the ray),
/// from the floor at its foot, `foot` high, to `top` at its end (the floor
/// above, or its landing): the first riser rises from the floor, and the
/// last can reach a floor that isn't the stair's own.
fn steps(profile: &[(f32, Option<f32>)], foot: f32, top: f32) -> Steps {
    let mut found = Steps::default();
    let mut last: Option<f32> = None;
    let end = profile.last().map_or(0.0, |&(along, _)| along);
    let first = profile.first().map_or(0.0, |&(along, _)| along);
    let walk = std::iter::once((first, Some(foot)))
        .chain(profile.iter().copied())
        .chain(std::iter::once((end, Some(top))));
    for (along, height) in walk {
        let Some(height) = height else {
            continue;
        };
        if let Some(before) = last
            && height - before > SMALLEST_RISER
        {
            found.risers.push(height - before);
            if let Some(&(previous, _)) = found.nosings.last() {
                let tread = along - previous;
                if tread <= LONGEST_TREAD {
                    found.treads.push(tread);
                }
            }
            found.nosings.push((along, height));
        }
        // A stair only climbs: a lower hit (the side of a tread's end, a
        // stringer) is not a step down, and would make the next riser read
        // too tall.
        last = Some(last.map_or(height, |before| before.max(height)));
    }
    found
}

/// The door marks of `plan`: each leaf's swing, and the opening's width.
fn door_marks(plan: &Plan, layout: &Layout, out: &mut Clearances) {
    for opening in &plan.openings {
        if opening.kind != OpeningKind::Door {
            continue;
        }
        let (Some(hole), Some(index)) = (
            plan.hole(opening),
            opening.wall.and_then(|id| plan.wall_index(id)),
        ) else {
            continue;
        };
        let wall = &plan.walls[index];
        let d = wall.direction();
        let side = inside_side(plan, layout, opening);
        let n = d.perp() * side;
        let width = hole.to - hole.from;
        let ok = f64::from(width) >= f64::from(units(MIN_DOOR_M)) - 1e-3;
        let floor = hole.sill + 0.05;
        // Where the leaves hang, as `opening_blocks` hangs them (from the
        // hole, not the frame's inner span; the building tools thread is
        // making this a shared `floor_plan::swings`).
        let leaves = opening.leaves.min(2);
        if leaves > 0 {
            let leaf = width / f32::from(leaves);
            let left = d * side;
            let left_end = if side > 0.0 { hole.to } else { hole.from };
            let right_end = if side > 0.0 { hole.from } else { hole.to };
            let mut hangs = Vec::new();
            if leaves == 2 || !opening.hinge_right {
                hangs.push((left_end, -left));
            }
            if leaves == 2 || opening.hinge_right {
                hangs.push((right_end, left));
            }
            for (along, towards) in hangs {
                let hinge = wall.start + d * along + n * (wall.thickness / 2.0);
                let mut points = vec![plan.to_world(hinge, floor)];
                for step in 0..=12 {
                    let turn = std::f32::consts::FRAC_PI_2 * step as f32 / 12.0;
                    let reach = towards * turn.cos() + n * turn.sin();
                    points.push(plan.to_world(hinge + reach * leaf, floor));
                }
                out.marks.push(ClearanceMark {
                    points,
                    closed: true,
                    ok,
                });
            }
        }
        let middle =
            wall.start + d * (hole.from + hole.to) / 2.0 + n * (wall.thickness / 2.0 + 0.6);
        let mut text = tr_args(
            "Door opening {width}",
            &[("width", &lengths::text(f64::from(width)))],
        );
        if !ok {
            text.push('\n');
            text.push_str(&tr_args(
                "Under {limit}",
                &[("limit", &lengths::text(f64::from(units(MIN_DOOR_M))))],
            ));
        }
        out.notes.push(ClearanceNote {
            at: plan.to_world(middle, floor + 0.5),
            text,
            ok,
        });
    }
}

/// The stair marks of `plan`'s straight stairs: risers, treads and the
/// least headroom over their nosings.
fn stair_marks(world: &World, plan: &Plan, out: &mut Clearances) {
    let down = Vec3::NEG_Y;
    for stair in &plan.stairs {
        if stair.shape != StairShape::Straight {
            continue;
        }
        let own: std::collections::HashSet<InstanceId> =
            world.descendants(stair.id).into_iter().collect();
        if own.is_empty() {
            continue;
        }
        let run = stair.end - stair.start;
        let length = run.length();
        if length < 0.1 {
            continue;
        }
        let d = run / length;
        let at = |along: f32| -> Vec2 { stair.start + d * along };
        let above = stair.flight.goal.max(stair.flight.top()) + 20.0;
        // The highest of the stair's own parts under each point.
        // Not the unseen ramp smooth stairs are walked on by.
        let seen: Vec<InstanceId> = own
            .iter()
            .copied()
            .filter(|&id| code_checks::seen(world, id))
            .collect();
        let surface = |along: f32| -> Option<f32> {
            let origin = plan.to_world(at(along), above);
            let ray = Ray {
                origin,
                direction: down,
            };
            seen.iter()
                .filter_map(|&part| axcenity_scene::part_hit(world, part, ray))
                .map(|hit| hit.distance)
                .min_by(f32::total_cmp)
                .map(|distance| origin.y - distance)
        };
        let samples = (length / SAMPLE_STEP).ceil() as usize;
        let profile: Vec<(f32, Option<f32>)> = (0..=samples)
            .map(|i| {
                let along = (i as f32 * SAMPLE_STEP).min(length);
                (along, surface(along))
            })
            .collect();
        let height = |up: f32| plan.to_world(stair.start, up).y;
        let found = steps(
            &profile,
            height(stair.flight.base),
            height(stair.flight.top()),
        );
        if found.risers.is_empty() {
            continue;
        }
        // Headroom: straight up from just past each nosing, past the
        // stair's own parts, to whatever is overhead.
        let mut lowest: Option<(Vec3, f32)> = None;
        for &(along, height) in &found.nosings {
            let foot = plan.to_world(at(along + SAMPLE_STEP), 0.0);
            let origin = Vec3::new(foot.x, height + 0.02, foot.z);
            let ray = Ray {
                origin,
                direction: Vec3::Y,
            };
            if let Some(hit) = axcenity_scene::pick_hit_where(world, ray, |id| own.contains(&id)) {
                let clear = hit.distance + 0.02;
                if lowest.is_none_or(|(_, least)| clear < least) {
                    lowest = Some((Vec3::new(foot.x, height, foot.z), clear));
                }
            }
        }
        let nosings = code_checks::refined_nosings(surface, &found.nosings, SAMPLE_STEP);
        // Only between edges found on the steps: not from the line's
        // start (a nosing reaches past it) or to its end (the floor above).
        let treads: Vec<f32> = nosings
            .windows(2)
            .filter(|pair| pair[0] > 1e-3 && pair[1] < length - 1e-3)
            .map(|pair| pair[1] - pair[0])
            .filter(|&tread| tread <= LONGEST_TREAD)
            .collect();
        let (even_lines, even_ok) = code_checks::evenness(&found.risers, &treads);
        let tallest = found.risers.iter().copied().fold(0.0, f32::max);
        let shallowest = found.treads.iter().copied().reduce(f32::min);
        let riser_ok = tallest <= units(MAX_RISER_M) + 1e-3;
        let tread_ok = shallowest.is_none_or(|tread| tread >= units(MIN_TREAD_M) - 1e-3);
        let head_ok = lowest.is_none_or(|(_, clear)| clear >= units(MIN_HEADROOM_M) - 1e-3);
        let mut lines = vec![match shallowest {
            Some(tread) => tr_args(
                "{count} risers up to {riser}, treads from {tread}",
                &[
                    ("count", &found.risers.len().to_string()),
                    ("riser", &lengths::text(f64::from(tallest))),
                    ("tread", &lengths::text(f64::from(tread))),
                ],
            ),
            None => tr_args(
                "{count} risers up to {riser}",
                &[
                    ("count", &found.risers.len().to_string()),
                    ("riser", &lengths::text(f64::from(tallest))),
                ],
            ),
        }];
        if let Some((_, clear)) = lowest {
            lines.push(tr_args(
                "Headroom {height}",
                &[("height", &lengths::text(f64::from(clear)))],
            ));
        }
        let limit = |metres: f64| lengths::text(f64::from(units(metres)));
        if !riser_ok {
            lines.push(tr_args(
                "Risers over {limit}",
                &[("limit", &limit(MAX_RISER_M))],
            ));
        }
        if !tread_ok {
            lines.push(tr_args(
                "Treads under {limit}",
                &[("limit", &limit(MIN_TREAD_M))],
            ));
        }
        if !head_ok {
            lines.push(tr_args(
                "Headroom under {limit}",
                &[("limit", &limit(MIN_HEADROOM_M))],
            ));
        }
        lines.extend(even_lines);
        if let Some((foot, clear)) = lowest {
            out.marks.push(ClearanceMark {
                points: vec![foot, foot + Vec3::Y * clear],
                closed: false,
                ok: head_ok,
            });
        }
        let (middle_along, middle_height) = found.nosings[found.nosings.len() / 2];
        let middle = plan.to_world(at(middle_along), 0.0);
        out.notes.push(ClearanceNote {
            at: Vec3::new(middle.x, middle_height + 2.0, middle.z),
            text: lines.join("\n"),
            ok: riser_ok && tread_ok && head_ok && even_ok,
        });
    }
}

/// Every floor plan's marks in `world`.
pub(super) fn clearances(world: &World) -> Clearances {
    let mut out = Clearances::default();
    for id in world.all_below(world.workspace(), |class| class == ClassName::FloorPlan) {
        let Some(plan) = Plan::of(world, id) else {
            continue;
        };
        let layout = Layout::of(&plan);
        door_marks(&plan, &layout, &mut out);
        stair_marks(world, &plan, &mut out);
        code_checks::plan_hints(world, id, &plan, &layout, &mut out);
    }
    out
}

impl EditorApp {
    /// Keeps the overlay's marks in step with the shown world while it's
    /// on, checking again after a change once nothing is being dragged.
    pub(super) fn refresh_clearances(&mut self, ctx: &egui::Context) {
        if !self.overlays.clearances {
            self.clearances = None;
            return;
        }
        let world = shown(&self.world, &self.play);
        let revision = world.revision_version();
        let now = Instant::now();
        let dragging = ctx.input(|input| input.pointer.any_down());
        let check = match &self.clearances {
            None => true,
            Some(cache) if cache.revision == revision => false,
            Some(cache) => {
                let due = !dragging && now.duration_since(cache.built) >= RECHECK_INTERVAL;
                if !due {
                    ctx.request_repaint_after(RECHECK_INTERVAL);
                }
                due
            }
        };
        if check {
            self.clearances = Some(ClearanceCache {
                clearances: clearances(world),
                revision,
                built: now,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_up_finds_each_riser_tread_and_nosing_and_leaves_out_landings() {
        // Three risers of 0.5 a unit apart, then a long landing, then one
        // more: the landing isn't a tread.
        let mut profile = Vec::new();
        for i in 0..=80 {
            let along = i as f32 * 0.05;
            let height = match along {
                a if a < 1.0 => 0.0,
                a if a < 2.0 => 0.5,
                a if a < 3.0 => 1.0,
                _ => 1.5,
            };
            profile.push((along, Some(height)));
        }
        profile.push((7.0, Some(2.0)));
        profile.push((7.05, None));
        // From a floor at 0 to a floor above at 2.5 that isn't the stair's.
        let found = steps(&profile, 0.0, 2.5);
        assert_eq!(found.risers.len(), 5);
        assert!(found.risers.iter().all(|riser| (riser - 0.5).abs() < 1e-4));
        // 1 to 2 and 2 to 3; 3 to 7 is a landing; 7 to the end.
        assert_eq!(found.treads.len(), 3, "{found:?}");
        assert!(
            found.treads[..2]
                .iter()
                .all(|tread| (tread - 1.0).abs() < 1e-3)
        );
        let (along, height) = found.nosings[0];
        assert!((along - 1.0).abs() < 1e-3 && height == 0.5);
        // A lower hit at the top (the end of the last tread seen from its
        // side) doesn't make the last riser read taller.
        profile.push((7.05, Some(1.7)));
        let found = steps(&profile, 0.0, 2.5);
        assert!(found.risers.iter().all(|riser| (riser - 0.5).abs() < 1e-4));
        // A flat walk has no steps.
        assert!(
            steps(&[(0.0, Some(1.0)), (1.0, Some(1.0))], 1.0, 1.0)
                .risers
                .is_empty()
        );
    }

    #[test]
    fn a_floor_plans_door_swings_and_its_stairs_are_measured_from_what_they_built() {
        use crate::viewport::floor_plan::PlanAction;
        lengths::set(axcenity_core::units::LengthUnit::Units);
        let mut app = EditorApp::new(None);
        let plan = super::super::tests::inserted(&mut app, Insertable::FloorPlan, None);
        app.plan_action(PlanAction::AddWalls {
            plan,
            corners: vec![
                Vec2::new(0.0, 0.0),
                Vec2::new(20.0, 0.0),
                Vec2::new(20.0, 20.0),
                Vec2::new(0.0, 20.0),
            ],
            closed: true,
        });
        let wall = app
            .world
            .get(plan)
            .unwrap()
            .children()
            .iter()
            .copied()
            .find(|&id| app.world.get(id).unwrap().class() == ClassName::PlanWall)
            .unwrap();
        app.plan_action(PlanAction::AddOpening {
            plan,
            wall,
            kind: OpeningKind::Door,
            offset: 5.0,
        });
        app.viewport.plan.stair_shape = StairShape::Straight;
        app.plan_action(PlanAction::AddStair {
            plan,
            start: Vec2::new(4.0, 4.0),
            end: Vec2::new(4.0, 16.0),
        });
        let found = clearances(&app.world);
        // One door: its leaf's swing, and a note on its opening.
        // (The stairs also stand where it swings: that's the amber one.)
        let swings = found
            .marks
            .iter()
            .filter(|mark| mark.closed && mark.ok)
            .count();
        assert_eq!(swings, 1, "{found:?}");
        assert!(
            found
                .notes
                .iter()
                .any(|note| note.text.starts_with("Door opening "))
        );
        // The stair's risers and treads, read off its own steps.
        let stair = found
            .notes
            .iter()
            .find(|note| note.text.contains("risers up to"))
            .expect("a note on the stairs");
        let built = Plan::of(&app.world, plan).unwrap();
        let risers = built.stairs[0].flight.risers;
        assert!(
            stair.text.starts_with(&format!("{risers} risers")),
            "{} (the stair has {risers})",
            stair.text
        );
        // Its steps are all alike, and the unseen ramp it's walked on by
        // isn't read as steps.
        assert!(!stair.text.contains("differ"), "{}", stair.text);
        let riser = built.stairs[0].flight.riser;
        assert!(
            stair.text.contains(&lengths::text(f64::from(riser))),
            "{}",
            stair.text
        );
    }

    #[test]
    fn the_limits_are_the_residential_codes_in_units() {
        // 7¾ in, 10 in, 6 ft 8 in and 32 in, in units of 0.35 m.
        assert!((units(MAX_RISER_M) - 0.5624).abs() < 1e-3);
        assert!((units(MIN_TREAD_M) - 0.7257).abs() < 1e-3);
        assert!((units(MIN_HEADROOM_M) - 5.8057).abs() < 1e-3);
        assert!((units(MIN_DOOR_M) - 2.3223).abs() < 1e-3);
    }
}
