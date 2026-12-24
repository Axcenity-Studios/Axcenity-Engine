//! Renovation phases (tool comparison stage 6; `docs/editor/measure.md`):
//! parts, Models and floor plan pieces are marked **Existing**,
//! **Demolish** or **New** with the attribute `RenovationPhase`, and the
//! Scene View's phase view shows the building as it is, what comes down,
//! or as it will be. An Instance takes the nearest mark at or above it, so
//! marking a Model or a floor plan's wall marks everything in or made by
//! it; nothing marked is Existing. The view is the editor's own, not an
//! edit: it's never saved, sent or undone.

use std::collections::{HashMap, HashSet};

use axcenity_core::{InstanceId, Value, World};
use axcenity_locale::tr_key;
use axcenity_render::DrawList;
use axcenity_render::glam::Vec3;
use axcenity_scene::item_id;

use crate::gizmo::Pose;

/// The attribute that marks a phase.
pub const ATTRIBUTE: &str = "RenovationPhase";

/// What a renovation does with something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// There now, and stays.
    Existing,
    /// There now, and comes down.
    Demolish,
    /// Not there yet: built by the work.
    New,
}

impl Phase {
    pub const ALL: [Phase; 3] = [Phase::Existing, Phase::Demolish, Phase::New];

    /// Its name, as the attribute holds it.
    pub fn name(self) -> &'static str {
        match self {
            Phase::Existing => tr_key("Existing"),
            Phase::Demolish => tr_key("Demolish"),
            Phase::New => tr_key("New"),
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            Phase::Existing => tr_key("There now, and stays (what isn't marked is Existing)."),
            Phase::Demolish => tr_key("There now, and comes down."),
            Phase::New => tr_key("Built by the work."),
        }
    }

    fn from_name(name: &str) -> Option<Phase> {
        Phase::ALL
            .into_iter()
            .find(|phase| phase.name().eq_ignore_ascii_case(name.trim()))
    }
}

/// The phase `id` is in: its own mark or the nearest one above it,
/// Existing when there's none.
pub fn phase_of(world: &World, id: InstanceId) -> Phase {
    own_or_above(world, id).unwrap_or(Phase::Existing)
}

/// The mark on `id` or the nearest one above it.
fn own_or_above(world: &World, id: InstanceId) -> Option<Phase> {
    let mut at = Some(id);
    while let Some(instance) = at.and_then(|id| world.get(id)) {
        if let Some(Value::String(name)) = instance.attribute(ATTRIBUTE)
            && let Some(phase) = Phase::from_name(name)
        {
            return Some(phase);
        }
        at = instance.parent();
    }
    None
}

/// How the Scene View shows the phases.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PhaseView {
    /// Everything as it's built, phases or not.
    #[default]
    All,
    /// Existing grey, Demolish red, New in its own colours.
    Colors,
    /// As it is now: New left out.
    Before,
    /// The demolition plan: New left out, Existing grey, Demolish red.
    Demolition,
    /// As it will be: Demolish left out, Existing grey.
    After,
}

impl PhaseView {
    pub const ALL: [PhaseView; 5] = [
        PhaseView::All,
        PhaseView::Colors,
        PhaseView::Before,
        PhaseView::Demolition,
        PhaseView::After,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PhaseView::All => tr_key("Everything"),
            PhaseView::Colors => tr_key("Phases in Color"),
            PhaseView::Before => tr_key("Before (As It Is)"),
            PhaseView::Demolition => tr_key("Demolition"),
            PhaseView::After => tr_key("After (As It Will Be)"),
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            PhaseView::All => tr_key("Show everything as it's built, whatever its phase."),
            PhaseView::Colors => tr_key("Existing grey, Demolish red, New in its own colors."),
            PhaseView::Before => tr_key("The building as it is now: what's New is left out."),
            PhaseView::Demolition => {
                tr_key("What comes down: New is left out, Existing is grey and Demolish red.")
            }
            PhaseView::After => tr_key(
                "The building as it will be: what's demolished is left out, Existing is grey.",
            ),
        }
    }

    /// The phase it leaves out, if any.
    pub fn hides(self) -> Option<Phase> {
        match self {
            PhaseView::Before | PhaseView::Demolition => Some(Phase::New),
            PhaseView::After => Some(Phase::Demolish),
            PhaseView::All | PhaseView::Colors => None,
        }
    }

    /// Whether it greys Existing and reddens Demolish.
    fn tints(self) -> bool {
        matches!(
            self,
            PhaseView::Colors | PhaseView::Demolition | PhaseView::After
        )
    }
}

/// What the view needs from the world, worked out again when the world or
/// the view changes.
#[derive(Default)]
pub struct PhaseMarks {
    key: Option<(u64, u64, PhaseView)>,
    /// Left out of the view (and a click goes through them).
    pub hidden: HashSet<InstanceId>,
    /// The draw items of New and Demolish parts, by item ID (MeshParts)
    /// or by where they're drawn (plain parts, which have no ID).
    by_id: HashMap<u64, Phase>,
    by_place: HashMap<[i64; 3], Phase>,
}

impl PhaseMarks {
    /// Catches up with `world` for `view`. True if `hidden` changed.
    pub fn update(&mut self, world: &World, view: PhaseView) -> bool {
        let key = (world.structure_version(), world.revision_version(), view);
        if self.key == Some(key) {
            return false;
        }
        let before = std::mem::take(&mut self.hidden);
        self.by_id.clear();
        self.by_place.clear();
        if view != PhaseView::All {
            for id in world.descendants_iter(world.workspace()) {
                let Some(phase) = own_or_above(world, id).filter(|&p| p != Phase::Existing) else {
                    continue;
                };
                if view.hides() == Some(phase) {
                    self.hidden.insert(id);
                    continue;
                }
                let Some(instance) = world.get(id) else {
                    continue;
                };
                if !instance.class().is_base_part() {
                    continue;
                }
                self.by_id.insert(item_id(id), phase);
                if let Some(pose) = Pose::of(instance) {
                    self.by_place.insert(place_key(pose.position), phase);
                }
            }
        }
        self.key = Some(key);
        before != self.hidden
    }

    /// Greys Existing and reddens Demolish in `list`, for views that do.
    /// Terrain and posed characters are left as they are.
    pub fn tint(&self, list: &mut DrawList, view: PhaseView) {
        if !view.tints() {
            return;
        }
        for item in &mut list.items {
            if item.material.terrain.is_some() || item.skin.is_some() {
                continue;
            }
            let phase = if item.id != 0 {
                self.by_id.get(&item.id)
            } else {
                self.by_place
                    .get(&place_key(item.transform.w_axis.truncate()))
            };
            let color = match phase.copied().unwrap_or(Phase::Existing) {
                Phase::New => continue,
                Phase::Existing => EXISTING,
                Phase::Demolish => DEMOLISH,
            };
            item.material.base_color = color;
            item.material.base_color_texture = None;
            item.material.emissive = [0.0; 3];
            item.material.metalness = 0.0;
        }
    }
}

/// Existing work's grey, and demolished work's red.
const EXISTING: [f32; 3] = [0.6, 0.6, 0.6];
const DEMOLISH: [f32; 3] = [0.85, 0.18, 0.15];

/// Where something is drawn, to the millimetre, as a map key.
fn place_key(at: Vec3) -> [i64; 3] {
    [at.x, at.y, at.z].map(|v| (f64::from(v) * 1000.0).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{ClassName, Vector3};

    fn part(world: &mut World, parent: InstanceId, x: f32) -> InstanceId {
        let id = world.create(ClassName::Part).unwrap();
        world.set_parent(id, Some(parent)).unwrap();
        world
            .set_property(id, "Position", Value::Vector3(Vector3::new(x, 0.0, 0.0)))
            .unwrap();
        id
    }

    fn mark(world: &mut World, id: InstanceId, phase: &str) {
        let value = Some(Value::String(phase.to_owned()));
        world.set_attribute(id, ATTRIBUTE, value).unwrap();
    }

    #[test]
    fn a_mark_covers_what_is_inside_and_each_view_leaves_out_its_phase() {
        let mut world = World::new();
        let workspace = world.workspace();
        let wall = part(&mut world, workspace, 0.0);
        let model = world.create(ClassName::Model).unwrap();
        world.set_parent(model, Some(workspace)).unwrap();
        let shed = part(&mut world, model, 10.0);
        let annex = part(&mut world, workspace, 20.0);
        mark(&mut world, model, "Demolish");
        mark(&mut world, annex, "new");
        assert_eq!(phase_of(&world, wall), Phase::Existing, "unmarked");
        assert_eq!(phase_of(&world, shed), Phase::Demolish, "from its Model");
        assert_eq!(phase_of(&world, annex), Phase::New, "any case");

        let mut marks = PhaseMarks::default();
        assert!(!marks.update(&world, PhaseView::All));
        assert!(marks.hidden.is_empty());
        assert!(marks.update(&world, PhaseView::Before));
        assert_eq!(marks.hidden, HashSet::from([annex]));
        assert!(marks.update(&world, PhaseView::After));
        assert_eq!(marks.hidden, HashSet::from([model, shed]));
        assert!(!marks.update(&world, PhaseView::After), "nothing changed");
        // Marked New again, the shed comes back in After.
        mark(&mut world, model, "New");
        assert!(marks.update(&world, PhaseView::After));
        assert!(marks.hidden.is_empty());
    }
}
