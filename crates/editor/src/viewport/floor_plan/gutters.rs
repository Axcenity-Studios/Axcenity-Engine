//! The Gutter and Downspout tools (Paul 2026-12-24: place gutters by
//! hand): a click with the Gutter tool hangs or takes off the gutter on
//! the eave under it; a click with the Downspout tool adds or takes off
//! a downspout, a drag moves one. Which eave is found from the ray at
//! each eave's own height ([`Eaves::under`]), so it works in the 3D view
//! as well as from above. While either tool is picked the plan shows
//! every eave, the gutters and downspouts on it, and what a click there
//! would do.

use std::cell::RefCell;
use std::rc::Rc;

use axcenity_core::{InstanceId, World};
use axcenity_procedural::floor_plan::{
    LaidOut, Layout, MARK_REACH, Plan, Roof, gutters_laid_out, nearest_stretch,
};
use axcenity_render::glam::{Vec2, Vec3};
use axcenity_scene::Ray;
use eframe::egui;

use super::{CLICK_POINTS, PlanAction, PlanInput, PlanTool};
use crate::screen::Screen;

/// How near a downspout (on the plan) the Downspout tool takes it.
pub(crate) const GRAB: f32 = 2.0;

const EAVE_COLOR: egui::Color32 = egui::Color32::from_rgb(150, 160, 170);
const GUTTER_COLOR: egui::Color32 = egui::Color32::from_rgb(120, 210, 255);
const ADD_COLOR: egui::Color32 = egui::Color32::from_rgb(140, 230, 140);
const REMOVE_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 120, 110);
const MOVE_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 210, 90);

/// The eave under a ray: the roof, its run of eaves (corners, closed),
/// which stretch of it, and the point on the plan under the ray at the
/// eave's height.
pub(crate) struct EaveHit {
    pub roof: usize,
    pub run: usize,
    pub stretch: usize,
    pub at: Vec2,
}

/// A plan's roofs and where each lays its eaves, gutters and downspouts.
pub(crate) struct Eaves {
    pub read: Plan,
    pub roofs: Vec<(Roof, LaidOut)>,
}

impl Eaves {
    pub(crate) fn of(world: &World, plan: InstanceId) -> Option<Eaves> {
        let read = Plan::of(world, plan)?;
        let layout = Layout::of(&read);
        let roofs = read
            .roofs
            .iter()
            .map(|roof| (roof.clone(), gutters_laid_out(&read, &layout, roof)))
            .collect();
        Some(Eaves { read, roofs })
    }

    /// The eave nearest where `ray` crosses its height, within
    /// [`MARK_REACH`] on the plan.
    pub(crate) fn under(&self, ray: Ray) -> Option<EaveHit> {
        let mut best: Option<(f32, EaveHit)> = None;
        for (r, (_, laid)) in self.roofs.iter().enumerate() {
            for (run, (points, closed, top)) in laid.eaves.iter().enumerate() {
                let height = self.read.to_world(Vec2::ZERO, *top).y;
                if ray.direction.y.abs() < 1e-4 {
                    continue;
                }
                let distance = (height - ray.origin.y) / ray.direction.y;
                if !(0.0..5000.0).contains(&distance) {
                    continue;
                }
                let at = self.read.to_plan(ray.at(distance));
                let Some((stretch, off)) = nearest_stretch(points, *closed, at) else {
                    continue;
                };
                if off <= MARK_REACH && best.as_ref().is_none_or(|(d, _)| off < *d) {
                    let hit = EaveHit {
                        roof: r,
                        run,
                        stretch,
                        at,
                    };
                    best = Some((off, hit));
                }
            }
        }
        best.map(|(_, hit)| hit)
    }

    /// The run of eaves `hit` is on.
    pub(crate) fn run(&self, hit: &EaveHit) -> (&[Vec2], bool) {
        let (points, closed, _) = &self.roofs[hit.roof].1.eaves[hit.run];
        (points, *closed)
    }

    /// Whether `at` is on stretch `hit.stretch` of `hit`'s run.
    pub(crate) fn on_stretch(&self, hit: &EaveHit, at: Vec2) -> bool {
        let (points, closed) = self.run(hit);
        nearest_stretch(points, closed, at)
            .is_some_and(|(k, off)| k == hit.stretch && off <= MARK_REACH)
    }
}

impl Eaves {
    /// How high the run of eaves nearest `at` is.
    fn top_near(&self, at: Vec2) -> Option<f32> {
        self.roofs
            .iter()
            .flat_map(|(_, laid)| &laid.eaves)
            .filter_map(|(points, closed, top)| {
                nearest_stretch(points, *closed, at).map(|(_, off)| (off, *top))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, top)| top)
    }

    /// Stretch `hit` on the plan, in the world at its eave's height.
    fn stretch_line(&self, hit: &EaveHit) -> [Vec3; 2] {
        let (points, closed, top) = &self.roofs[hit.roof].1.eaves[hit.run];
        let _ = closed;
        let (a, b) = (
            points[hit.stretch],
            points[(hit.stretch + 1) % points.len()],
        );
        [self.read.to_world(a, *top), self.read.to_world(b, *top)]
    }

    /// Whether stretch `hit` has a gutter (as the roof hangs them now).
    fn guttered(&self, hit: &EaveHit) -> bool {
        self.roofs[hit.roof]
            .1
            .gutters
            .iter()
            .any(|&mid| self.on_stretch(hit, mid))
    }

    /// The downspout nearest `hit`'s point, within [`GRAB`].
    fn spout_near(&self, hit: &EaveHit) -> Option<Vec2> {
        self.roofs[hit.roof]
            .1
            .downspouts
            .iter()
            .copied()
            .filter(|spot| spot.distance(hit.at) <= GRAB)
            .min_by(|a, b| a.distance(hit.at).total_cmp(&b.distance(hit.at)))
    }
}

/// A plan's eaves, worked out again only when the plan or anything in
/// it changes: a key from their revisions.
#[derive(Default)]
pub(super) struct Cache(RefCell<Option<(u64, Rc<Eaves>)>>);

fn key(world: &World, plan: InstanceId) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    if let Some(instance) = world.get(plan) {
        (plan, instance.revision()).hash(&mut hasher);
        for &child in instance.children() {
            let revision = world.get(child).map_or(0, |c| c.revision());
            (child, revision).hash(&mut hasher);
        }
    }
    hasher.finish()
}

// The tools' state is cloned and compared (PlanInput): a cache is
// nothing to compare, and a copy starts empty.
impl Clone for Cache {
    fn clone(&self) -> Self {
        Cache::default()
    }
}

impl PartialEq for Cache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for Cache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cache")
    }
}

impl Cache {
    fn eaves(&self, world: &World, plan: InstanceId) -> Option<Rc<Eaves>> {
        let key = key(world, plan);
        let mut cached = self.0.borrow_mut();
        if let Some((k, eaves)) = cached.as_ref()
            && *k == key
        {
            return Some(eaves.clone());
        }
        let eaves = Rc::new(Eaves::of(world, plan)?);
        *cached = Some((key, eaves.clone()));
        Some(eaves)
    }
}

/// What the pointer is over with the Gutter or Downspout tool, for the
/// plan to show before a click.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Hover {
    #[default]
    Nothing,
    /// An eave's stretch, in the world, and whether it has a gutter (a
    /// click takes it off) or not (a click hangs one).
    Stretch { line: [Vec3; 2], guttered: bool },
    /// A downspout a click takes off, or the point on a gutter a click
    /// adds one at.
    Spout { at: Vec3, there: bool },
    /// A downspout being dragged from `from` to `to`.
    Drag { from: Vec3, to: Vec3 },
}

/// What the mouse does with the Gutter or Downspout tool this frame, and
/// whether the left button is the plan's.
#[allow(clippy::too_many_arguments)]
pub(super) fn input(
    input: &mut PlanInput,
    screen: &Screen,
    world: &World,
    plan: InstanceId,
    over: Option<egui::Pos2>,
    pressed: bool,
    down: bool,
    clicked: bool,
) -> (Option<PlanAction>, bool) {
    let eaves = input.gutter_eaves.eaves(world, plan);
    let hit_of = |at: egui::Pos2| eaves.as_ref().and_then(|e| e.under(screen.ray(at)));
    input.gutter_hover = Hover::Nothing;
    if input.tool == PlanTool::Gutter {
        if let (Some(eaves), Some(hit)) = (&eaves, over.and_then(hit_of)) {
            input.gutter_hover = Hover::Stretch {
                line: eaves.stretch_line(&hit),
                guttered: eaves.guttered(&hit),
            };
        }
        return match over.filter(|_| clicked) {
            Some(at) => (
                Some(PlanAction::Gutter {
                    plan,
                    ray: screen.ray(at),
                }),
                true,
            ),
            None => (None, over.is_some()),
        };
    }
    if pressed && let Some(at) = over {
        input.spout_press = Some(at);
    }
    let world_at =
        |eaves: &Eaves, at: Vec2| eaves.top_near(at).map(|top| eaves.read.to_world(at, top));
    if let Some(eaves) = &eaves {
        let from = input.spout_press.and_then(hit_of);
        let grabbed = from.as_ref().and_then(|hit| eaves.spout_near(hit));
        let here = over.and_then(hit_of);
        let dragging = input
            .spout_press
            .zip(over)
            .is_some_and(|(a, b)| a.distance(b) > CLICK_POINTS);
        input.gutter_hover = match (grabbed, here) {
            (Some(spout), Some(here)) if dragging && down => {
                match (world_at(eaves, spout), world_at(eaves, here.at)) {
                    (Some(from), Some(to)) => Hover::Drag { from, to },
                    _ => Hover::Nothing,
                }
            }
            (_, Some(here)) => match eaves.spout_near(&here) {
                Some(spout) => world_at(eaves, spout)
                    .map_or(Hover::Nothing, |at| Hover::Spout { at, there: true }),
                None if eaves.guttered(&here) => world_at(eaves, here.at)
                    .map_or(Hover::Nothing, |at| Hover::Spout { at, there: false }),
                None => Hover::Nothing,
            },
            _ => Hover::Nothing,
        };
    }
    if down {
        return (None, input.spout_press.is_some() || over.is_some());
    }
    let (Some(from), Some(to)) = (input.spout_press.take(), over) else {
        return (None, over.is_some());
    };
    let to = if from.distance(to) > CLICK_POINTS {
        to
    } else {
        from
    };
    (
        Some(PlanAction::Downspout {
            plan,
            from: screen.ray(from),
            to: screen.ray(to),
        }),
        true,
    )
}

/// With the Gutter or Downspout tool: every eave (thin), its gutters
/// (thick) and downspouts (a dot and a line down), and what's under the
/// pointer.
pub(super) fn paint(
    painter: &egui::Painter,
    screen: &Screen,
    world: &World,
    plan: InstanceId,
    input: &PlanInput,
) {
    if !matches!(input.tool, PlanTool::Gutter | PlanTool::Downspout) {
        return;
    }
    let Some(eaves) = input.gutter_eaves.eaves(world, plan) else {
        return;
    };
    for (_, laid) in &eaves.roofs {
        for (points, closed, top) in &laid.eaves {
            let n = points.len();
            let stretches = if *closed { n } else { n.saturating_sub(1) };
            for k in 0..stretches {
                let (a, b) = (points[k], points[(k + 1) % n]);
                let guttered = laid.gutters.iter().any(|&mid| {
                    nearest_stretch(points, *closed, mid)
                        .is_some_and(|(j, off)| j == k && off < 0.5)
                });
                let (color, width) = if guttered {
                    (GUTTER_COLOR, 4.0)
                } else {
                    (EAVE_COLOR, 1.5)
                };
                let line = screen.line(eaves.read.to_world(a, *top), eaves.read.to_world(b, *top));
                if let Some(segment) = line {
                    painter.line_segment(segment, egui::Stroke::new(width, color));
                }
            }
        }
        for &spot in &laid.downspouts {
            if let Some(top) = eaves.top_near(spot) {
                spout(
                    painter,
                    screen,
                    eaves.read.to_world(spot, top),
                    GUTTER_COLOR,
                    4.0,
                );
            }
        }
    }
    match input.gutter_hover {
        Hover::Nothing => {}
        Hover::Stretch { line, guttered } => {
            let color = if guttered { REMOVE_COLOR } else { ADD_COLOR };
            if let Some(segment) = screen.line(line[0], line[1]) {
                painter.line_segment(segment, egui::Stroke::new(6.0, color));
            }
        }
        Hover::Spout { at, there } => {
            let color = if there { REMOVE_COLOR } else { ADD_COLOR };
            spout(painter, screen, at, color, 6.0);
        }
        Hover::Drag { from, to } => {
            spout(painter, screen, from, EAVE_COLOR, 5.0);
            spout(painter, screen, to, MOVE_COLOR, 6.0);
            if let Some(segment) = screen.line(from, to) {
                painter.line_segment(segment, egui::Stroke::new(1.5, MOVE_COLOR));
            }
        }
    }
}

/// A downspout's mark: a dot at the gutter and a line down from it.
fn spout(painter: &egui::Painter, screen: &Screen, at: Vec3, color: egui::Color32, size: f32) {
    if let Some(segment) = screen.line(at, at - Vec3::Y * 6.0) {
        painter.line_segment(segment, egui::Stroke::new(size / 2.0, color));
    }
    if let Some(point) = screen.point(at) {
        painter.circle_filled(point, size, color);
    }
}
