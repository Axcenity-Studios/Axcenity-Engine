//! The ghost of what a Floor Plan tool would add (shared tool rule 9):
//! before the click, the whole piece the click makes is drawn see-through
//! where it would go, blue, or red with the reason it can't go there
//! ("Overlaps Window2", "Crosses Wall3"), and a red one isn't
//! added. Doors and windows show their wall with the hole cut and a door's
//! swing; stairs their steps; porches, railings, columns, beams, skylights
//! and walls their pieces. Made with the same properties the click uses
//! (`EditorApp::new_plan_pieces`), in a throwaway copy of the plan
//! (`viewport::ghost::Scratch`).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use super::*;
use crate::viewport::floor_plan::length_text;
use crate::viewport::ghost::{Ghost, Scratch, Verdict};
use axcenity_procedural::floor_plan::{
    Layout, OpeningKind, Plan, Stair, StairShape, Wall, place_porch, skylight_hole, swings,
};
use axcenity_render::glam::{Vec2, Vec3};

/// Overlaps and clearances shorter than this are let pass, in units.
const SLACK: f32 = 0.02;

/// A plan item a Floor Plan tool adds: its class, the name it's numbered
/// from ("Door", "Stairs") and its properties.
#[derive(Clone, Debug)]
pub(super) struct NewPiece {
    pub class: ClassName,
    pub base: String,
    pub properties: Vec<(&'static str, Value)>,
}

impl EditorApp {
    /// Works out the ghost of what the Floor Plan tool in use would add
    /// where the mouse was last frame, for the viewport to draw: made again
    /// only when that, or the world, changed.
    pub(in crate::app) fn update_plan_ghost(&mut self) {
        let proposal = self
            .floor_plan_editing()
            .and_then(|plan| self.viewport.plan.proposal(plan));
        let Some((plan, pieces)) = proposal.and_then(|action| self.new_plan_pieces(&action)) else {
            self.viewport.ghost.clear();
            self.viewport.plan.ghost_blocked = false;
            return;
        };
        let mut hasher = DefaultHasher::new();
        format!("{plan:?}{pieces:?}").hash(&mut hasher);
        self.world.revision_version().hash(&mut hasher);
        let key = hasher.finish();
        let camera = self.viewport.render_camera();
        let (world, assets) = (&self.world, &self.assets);
        let folder = self
            .project
            .as_ref()
            .map(|project| project.folder.as_path());
        self.viewport.ghost.update(key, || {
            let (ghost, scratch) = plan_ghost(world, assets, camera, plan, &pieces, folder)?;
            Some((ghost, Some(scratch)))
        });
        self.viewport.plan.ghost_blocked = self
            .viewport
            .ghost
            .ghost()
            .is_some_and(|ghost| !ghost.verdict.fits());
    }

    /// Whether `pieces` can go into `plan` where they are.
    pub(super) fn plan_verdict(&self, plan: InstanceId, pieces: &[NewPiece]) -> Verdict {
        match scratch_with(&self.world, plan, pieces) {
            Some((scratch, copy, ids)) => match Plan::of(&scratch.world, copy) {
                Some(data) => verdict(&scratch.world, &data, &ids),
                None => Verdict::Fits,
            },
            None => Verdict::Fits,
        }
    }
}

/// A copy of the plan `plan` is in (the whole house, for a level above)
/// with `pieces` added to `plan`'s copy: the copy, `plan`'s copy, and the
/// new pieces there.
fn scratch_with(
    world: &World,
    plan: InstanceId,
    pieces: &[NewPiece],
) -> Option<(Scratch, InstanceId, Vec<InstanceId>)> {
    let mut top = plan;
    while let Some(parent) = world.get(top)?.parent()
        && world.get(parent)?.class() == ClassName::FloorPlan
    {
        top = parent;
    }
    let mut scratch = Scratch::of(world, &[top]);
    let ids: Vec<InstanceId> = pieces
        .iter()
        .filter_map(|piece| scratch.add(plan, piece.class, &piece.base, piece.properties.clone()))
        .collect();
    let copy = scratch.copy_of(plan)?;
    Some((scratch, copy, ids))
}

/// The ghost of `pieces` added to `plan`, and the world it was made in.
fn plan_ghost(
    world: &World,
    assets: &Assets,
    camera: axcenity_render::Camera,
    plan: InstanceId,
    pieces: &[NewPiece],
    folder: Option<&std::path::Path>,
) -> Option<(Ghost, Scratch)> {
    let (mut scratch, copy, ids) = scratch_with(world, plan, pieces)?;
    let data = Plan::of(&scratch.world, copy)?;
    let layout = Layout::of(&data);
    let verdict = verdict(&scratch.world, &data, &ids);
    // An opening changes its wall: shown with the hole cut, over the real
    // one.
    let mut around = Vec::new();
    let mut hides = Vec::new();
    let mut label = None;
    let mut lines = Vec::new();
    let mut warning = None;
    for opening in data.openings.iter().filter(|o| ids.contains(&o.id)) {
        let Some(wall) = opening.wall else {
            continue;
        };
        if let Some(real) = pieces.iter().find_map(|piece| {
            piece
                .properties
                .iter()
                .find_map(|(name, value)| match value {
                    Value::Instance(Some(real)) if *name == "Wall" => Some(*real),
                    _ => None,
                })
        }) {
            hides.push(real);
            around.push(wall);
        }
        if let (Some(hole), Some(on)) =
            (data.hole(opening), data.walls.iter().find(|w| w.id == wall))
        {
            let middle = on.start + on.direction() * ((hole.from + hole.to) / 2.0);
            label = Some((
                data.to_world(middle, hole.top + 0.6),
                format!(
                    "{} × {}",
                    length_text(hole.to - hole.from),
                    length_text(hole.top - hole.sill)
                ),
            ));
        }
        for swing in swings(&data, &layout, opening) {
            let arc: Vec<Vec3> = (0..=12)
                .map(|step| {
                    let angle = std::f32::consts::FRAC_PI_2 * step as f32 / 12.0;
                    let (sin, cos) = angle.sin_cos();
                    let at = swing.hinge + (swing.shut * cos + swing.n * sin) * swing.width;
                    data.to_world(at, 0.06)
                })
                .collect();
            lines.push(arc);
            lines.push(vec![
                data.to_world(swing.hinge, 0.06),
                data.to_world(swing.hinge + swing.n * swing.width, 0.06),
            ]);
        }
    }
    // A bay opens its wall: shown with the hole cut, over the real one,
    // and its size by it.
    for bay in data.bays.iter().filter(|b| ids.contains(&b.id)) {
        let Some(wall) = bay.wall else {
            continue;
        };
        if let Some(real) = pieces.iter().find_map(|piece| {
            piece
                .properties
                .iter()
                .find_map(|(name, value)| match value {
                    Value::Instance(Some(real)) if *name == "Wall" => Some(*real),
                    _ => None,
                })
        }) {
            hides.push(real);
            around.push(wall);
        }
        if let Some(on) = data.walls.iter().find(|w| w.id == wall) {
            let middle = on.start + on.direction() * bay.offset.clamp(0.0, on.length());
            label = Some((
                data.to_world(middle, bay.sill + bay.window_height + 1.2),
                format!(
                    "{} wide × {} deep",
                    length_text(bay.width.min(on.length())),
                    length_text(bay.depth)
                ),
            ));
        }
    }
    for stair in data.stairs.iter().filter(|s| ids.contains(&s.id)) {
        let f = &stair.flight;
        let middle = (stair.start + stair.end) / 2.0;
        let climb = f.top() - f.base;
        let run = (stair.start.distance(stair.end) - f.trim.0 - f.trim.1).max(1e-3);
        let text = if f.risers == 0 {
            "level: no steps".to_owned()
        } else if let Some(tread) = straight_tread(stair) {
            // Stair handles and railings at creation: how deep each step
            // is, which says more than the angle when it's too steep.
            format!(
                "up {} · {} steps · treads {}",
                length_text(climb),
                f.risers,
                length_text(tread)
            )
        } else {
            format!(
                "up {} · {} steps · {:.0}°",
                length_text(climb),
                f.risers,
                climb.atan2(run).to_degrees()
            )
        };
        label = Some((data.to_world(middle, f.top() + 0.6), text));
        // Stair handles and railings at creation: treads too shallow to
        // walk are flagged, not refused.
        if let Some(tread) = straight_tread(stair)
            && tread < SHALLOWEST_TREAD - 1e-3
        {
            warning = Some(format!(
                "Too steep: treads {}, at least {}",
                length_text(tread),
                length_text(SHALLOWEST_TREAD)
            ));
        }
    }
    scratch.make(assets, &ids);
    scratch.make(assets, &around);
    // The built-in materials its pieces name go into the project first, as
    // a placed piece's do, or drawing them asks for files that aren't
    // there yet (the beginner house walk, 2026-12-31: a first window's
    // ghost, with its curtains, put "Could not load the material
    // `…Curtain cloth.material.json`" in the Console).
    if let Some(folder) = folder {
        for &id in ids.iter().chain(&around) {
            super::project_materials::write_named(folder, &scratch.world, id, assets);
        }
    }
    let ghost = Ghost {
        pieces: scratch.draw_items(assets, camera, &ids),
        blocked_pieces: Vec::new(),
        around: scratch.draw_items(assets, camera, &around),
        hides,
        tints: Vec::new(),
        verdict,
        label,
        lines,
        anchor: None,
        warning,
        nearer: false,
    };
    Some((ghost, scratch))
}

/// An item's name as words in a sentence: "FrontDoor" as "the front
/// door", "Window2" as "window 2"; a name with spaces (typed by hand) as
/// it is.
fn in_words(name: &str) -> String {
    if name.is_empty() || name.contains(char::is_whitespace) {
        return name.to_owned();
    }
    let mut words: Vec<String> = Vec::new();
    let mut last: Option<char> = None;
    for c in name.chars() {
        let starts = match last {
            None => true,
            Some(l) => {
                (c.is_uppercase() && !l.is_uppercase())
                    || (c.is_ascii_digit() != l.is_ascii_digit())
            }
        };
        if starts {
            words.push(String::new());
        }
        words.last_mut().unwrap().extend(c.to_lowercase());
        last = Some(c);
    }
    let numbered = words
        .last()
        .is_some_and(|w| w.chars().all(|c| c.is_ascii_digit()));
    let text = words.join(" ");
    if numbered {
        text
    } else {
        format!("the {text}")
    }
}

/// Whether the new items `ids` in `plan` (read from `world`, the scratch
/// copy they're in) can go where they are, and if not, why.
fn verdict(world: &World, plan: &Plan, ids: &[InstanceId]) -> Verdict {
    let name = |id: InstanceId| world.get(id).map_or("", |i| i.name()).to_owned();
    let blocked = |text: String| Verdict::Blocked(text);
    let old_walls = || plan.walls.iter().filter(|w| !ids.contains(&w.id));
    for opening in plan.openings.iter().filter(|o| ids.contains(&o.id)) {
        let what = match opening.kind {
            OpeningKind::Door => "door",
            OpeningKind::Window => "window",
            _ => "opening",
        };
        let Some(hole) = plan.hole(opening) else {
            return blocked("No room on this wall".to_owned());
        };
        if hole.to - hole.from < opening.width - SLACK {
            return blocked(format!(
                "Wall too short: the {what} is {}, there's room for {}",
                length_text(opening.width),
                length_text(hole.to - hole.from)
            ));
        }
        if hole.top - hole.sill < opening.height - SLACK {
            return blocked(format!(
                "Too tall: the {what} is {}, there's room for {}",
                length_text(opening.height),
                length_text(hole.top - hole.sill)
            ));
        }
        let overlaps = plan
            .openings
            .iter()
            .filter(|other| other.id != opening.id && other.wall == opening.wall)
            .find(|other| {
                plan.hole(other).is_some_and(|other| {
                    hole.from < other.to - SLACK && hole.to > other.from + SLACK
                })
            });
        if let Some(other) = overlaps {
            return blocked(format!("Overlaps {}", name(other.id)));
        }
    }
    for stair in plan.stairs.iter().filter(|s| ids.contains(&s.id)) {
        for outline in stair.outlines() {
            if let Some(wall) = old_walls().find(|w| crosses_outline(w, &outline)) {
                return blocked(format!("Crosses {}", name(wall.id)));
            }
        }
    }
    let layout = || Layout::of(plan);
    for bay in plan.bays.iter().filter(|b| ids.contains(&b.id)) {
        use axcenity_procedural::floor_plan::{BayMisfit, bay_misfit};
        match bay_misfit(plan, &layout(), bay) {
            None => {}
            Some(BayMisfit::NoWall | BayMisfit::NotOutside) => {
                return blocked("Put a bay on an outside wall".to_owned());
            }
            Some(BayMisfit::TooWide { width, room }) => {
                return blocked(format!(
                    "Wall too short: the bay is {}, there's room for {}",
                    length_text(width),
                    length_text(room)
                ));
            }
            Some(BayMisfit::Overlaps(other)) => {
                return blocked(format!("Overlaps {}", in_words(&name(other))));
            }
            Some(BayMisfit::TooLow) => {
                return blocked("No room for its windows under the eaves".to_owned());
            }
        }
    }
    for balcony in plan.balconies.iter().filter(|b| ids.contains(&b.id)) {
        use axcenity_procedural::floor_plan::{BalconyMisfit, OpeningKind, balcony_misfit};
        // A plan inside another is a level above the ground.
        let upstairs = world
            .get(balcony.id)
            .and_then(|b| b.parent())
            .and_then(|plan| world.get(plan)?.parent())
            .and_then(|parent| world.get(parent))
            .is_some_and(|parent| parent.class() == ClassName::FloorPlan);
        if !upstairs {
            return blocked(
                "Balconies go on upper floors: click a door on a level above the ground".to_owned(),
            );
        }
        match balcony_misfit(plan, &layout(), balcony) {
            None => {}
            Some(BalconyMisfit::NoWall | BalconyMisfit::NotOutside) => {
                return blocked("Put a balcony on an outside wall".to_owned());
            }
            Some(BalconyMisfit::TooWide { width, room }) => {
                return blocked(format!(
                    "Wall too short: the balcony is {}, there's room for {}",
                    length_text(width),
                    length_text(room)
                ));
            }
        }
        let at = |o: &&axcenity_procedural::floor_plan::Opening| {
            o.wall == balcony.wall
                && plan
                    .hole(o)
                    .is_some_and(|h| h.from - 0.3 <= balcony.offset && balcony.offset <= h.to + 0.3)
        };
        let walks_out = |o: &axcenity_procedural::floor_plan::Opening| {
            matches!(o.kind, OpeningKind::Door | OpeningKind::Opening) && o.sill < 0.5
        };
        if !plan.openings.iter().filter(at).any(walks_out) {
            // A window, or a door up off the floor, there: say how to make
            // it one to walk out of.
            if plan
                .openings
                .iter()
                .filter(at)
                .any(|o| o.kind != OpeningKind::Opening)
            {
                return blocked(
                    "Balconies need a door down to the floor: select this one and set its Kind to Door and Above floor to 0"
                        .to_owned(),
                );
            }
            return blocked("Click a door: a balcony goes in front of one".to_owned());
        }
    }
    for porch in plan.porches.iter().filter(|p| ids.contains(&p.id)) {
        if place_porch(plan, &layout(), porch).is_none() {
            return blocked("Draw a porch along an outside wall".to_owned());
        }
    }
    for light in plan.skylights.iter().filter(|s| ids.contains(&s.id)) {
        if skylight_hole(plan, &layout(), light).is_none() {
            return blocked("Put a skylight on a sloping roof".to_owned());
        }
    }
    for column in plan.columns.iter().filter(|c| ids.contains(&c.id)) {
        let inside = old_walls()
            .find(|w| distance_to_segment(column.at, w.start, w.end) < w.thickness / 2.0 - SLACK);
        if let Some(wall) = inside {
            return blocked(format!("Inside {}", name(wall.id)));
        }
    }
    for railing in plan.railings.iter().filter(|r| ids.contains(&r.id)) {
        if let Some(wall) =
            old_walls().find(|w| crosses(railing.start, railing.end, w.start, w.end))
        {
            return blocked(format!("Crosses {}", name(wall.id)));
        }
    }
    for wall in plan.walls.iter().filter(|w| ids.contains(&w.id)) {
        if let Some(other) = old_walls().find(|other| lies_on(wall, other)) {
            return blocked(format!("On top of {}", name(other.id)));
        }
    }
    Verdict::Fits
}

/// The shallowest tread the Code Checks pass, in units: 10 in.
const SHALLOWEST_TREAD: f32 = 0.254 / 0.35;

/// How deep each tread of a straight flight is (its going), if it has
/// treads: its run shared among its risers but the top one.
fn straight_tread(stair: &Stair) -> Option<f32> {
    let f = &stair.flight;
    if stair.shape != StairShape::Straight || f.risers < 2 {
        return None;
    }
    let run = (stair.start.distance(stair.end) - f.trim.0 - f.trim.1).max(0.0);
    Some(run / (f.risers - 1) as f32)
}

/// How far `p` is from the segment `a`–`b`.
fn distance_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// Whether the segments `a`–`b` and `c`–`d` cross, not only touch at an
/// end.
fn crosses(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let (r, s) = (b - a, d - c);
    let across = r.perp_dot(s);
    if across.abs() < 1e-6 {
        return false;
    }
    let t = (c - a).perp_dot(s) / across;
    let u = (c - a).perp_dot(r) / across;
    let inside = |v: f32| v > 0.01 && v < 0.99;
    inside(t) && inside(u)
}

/// Whether `wall`'s middle line passes through `outline` (a flight of
/// stairs' outline), not only along its side.
fn crosses_outline(wall: &Wall, outline: &[Vec2]) -> bool {
    let n = outline.len();
    let edges = (0..n).map(|i| (outline[i], outline[(i + 1) % n]));
    edges
        .clone()
        .any(|(a, b)| crosses(wall.start, wall.end, a, b))
        || [wall.start, wall.end].iter().any(|&end| {
            axcenity_procedural::floor_plan::inside(outline, end)
                && edges
                    .clone()
                    .all(|(a, b)| distance_to_segment(end, a, b) > 0.1)
        })
}

/// Whether `wall` lies along `other` for more than a little way.
fn lies_on(wall: &Wall, other: &Wall) -> bool {
    let d = other.direction();
    let near = |p: Vec2| (p - other.start).perp_dot(d).abs() < 0.05;
    if !near(wall.start) || !near(wall.end) {
        return false;
    }
    let along = |p: Vec2| (p - other.start).dot(d);
    let (a, b) = (along(wall.start), along(wall.end));
    let overlap = a.max(b).min(other.length()) - a.min(b).max(0.0);
    overlap > 0.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_that_meet_at_an_end_dont_cross() {
        let (a, b) = (Vec2::ZERO, Vec2::new(10.0, 0.0));
        assert!(crosses(a, b, Vec2::new(5.0, -1.0), Vec2::new(5.0, 1.0)));
        assert!(!crosses(a, b, Vec2::new(10.0, 0.0), Vec2::new(10.0, 5.0)));
        assert!(!crosses(a, b, Vec2::new(0.0, 1.0), Vec2::new(10.0, 1.0)));
    }
}

#[cfg(test)]
#[path = "plan_ghost_tests.rs"]
mod app_tests;
