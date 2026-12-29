//! Placing what goes inside a building opens it (coordinator
//! 2026-12-29): while a tool that places something inside is in hand (the
//! Lighting tool's lights, and the Floor Plan tools listed in
//! [`EditorApp::places_inside`]), the building under the pointer is cut
//! away above the storey the pointer is on, as a floor plan drawing cuts
//! one ([`PLAN_CUT_METRES`] over its floor), so its rooms show and the
//! light lands on their floor, walls or ceiling rather than on the roof.
//! The cut is the view's section ([`EditorApp::set_section_height`]); a
//! section someone set themselves is left alone, and the view is put back
//! as it was when the tool is put down or the pointer leaves the
//! building. Clicks go through what's cut away (`viewport/section.rs`
//! `pick_kept`).
//!
//! The storey is the one the pointer is on: pointing at a house from
//! outside, the level whose walls it meets; over a cut-open house, the
//! level whose floor it meets, so the cut holds while the pointer moves
//! round the rooms. Over a roof it's the top storey.

use axcenity_core::{InstanceId, World};
use axcenity_procedural::floor_plan::{Plan, plan_of};
use axcenity_scene::Ray;

use super::sections::PLAN_CUT_METRES;
use super::*;
use crate::viewport::section::SectionCut;

/// The cut Placing inside made, and the view's section before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct InsideCut {
    pub(crate) building: InstanceId,
    pub(crate) height: f32,
    before: Option<SectionCut>,
}

impl EditorApp {
    /// Whether the tool in hand places something that goes inside a
    /// building: the Lighting tool, or a Floor Plan tool for lights and
    /// fixtures inside.
    pub(crate) fn places_inside(&self) -> bool {
        if self.playing() {
            return false;
        }
        self.tool == Tool::Lighting
    }

    /// Opens the building under the pointer while [`places_inside`], or
    /// puts the view back as it was. Once a frame, before the viewport.
    pub(super) fn update_inside_cutaway(&mut self) {
        let wanted = if self.places_inside() {
            self.viewport
                .pointer_ray
                .and_then(|ray| inside_storey(&self.world, ray, self.section_cut()))
        } else {
            None
        };
        match (self.inside_cut, wanted) {
            (None, None) => {}
            (Some(cut), None) => {
                // Put back, unless someone changed the section meanwhile.
                if self.section_cut() == Some(SectionCut::Below(cut.height)) {
                    self.section = cut.before;
                }
                self.inside_cut = None;
            }
            (current, Some((building, height))) => {
                let before = match current {
                    Some(cut) if self.section_cut() == Some(SectionCut::Below(cut.height)) => {
                        cut.before
                    }
                    // Someone's own section: theirs, not ours to change.
                    _ if self.section_cut().is_some() => return,
                    _ => None,
                };
                self.set_section_height(Some(height));
                self.inside_cut = Some(InsideCut {
                    building,
                    height,
                    before,
                });
            }
        }
    }
}

/// The building `ray` points at and where it's cut open to show the
/// storey the ray meets: [`PLAN_CUT_METRES`] over that storey's floor.
/// `cut` is how the view is cut now, which the ray goes through first.
pub(crate) fn inside_storey(
    world: &World,
    ray: Ray,
    cut: Option<SectionCut>,
) -> Option<(InstanceId, f32)> {
    let hit = crate::viewport::section::pick_kept(world, ray, cut, |_| false)?;
    let point = ray.at(hit.distance);
    let root = building_of(world, plan_of_part(world, hit.part)?);
    // Its levels' floors, lowest first.
    let mut floors: Vec<f32> = std::iter::once(root)
        .chain(world.descendants(root))
        .filter_map(|id| Plan::of(world, id))
        .map(|plan| plan.settings.origin.y)
        .collect();
    floors.sort_by(f32::total_cmp);
    floors.dedup();
    // The highest floor at or under the point (a hand's width of slack,
    // for a point on a floor's top).
    let floor = floors
        .iter()
        .copied()
        .rfind(|&y| y <= point.y + 0.3)
        .or_else(|| floors.first().copied())?;
    let units = axcenity_core::units::UNITS_PER_METRE as f32;
    Some((root, floor + PLAN_CUT_METRES * units))
}

/// The FloorPlan a generated part (or a plan item's part) belongs to.
fn plan_of_part(world: &World, part: InstanceId) -> Option<InstanceId> {
    let mut id = part;
    for _ in 0..4 {
        if let Some(plan) = plan_of(world, id) {
            return Some(plan);
        }
        id = world.get(id)?.parent()?;
    }
    None
}

/// The ground floor's plan of the building `plan` is a level of.
fn building_of(world: &World, plan: InstanceId) -> InstanceId {
    super::style_pictures::root_of(world, plan)
}

#[cfg(test)]
mod tests {
    use axcenity_core::Vector3;
    use axcenity_render::glam::Vec3;

    use super::*;
    use crate::app::quick_houses::HOUSES;

    /// Where the view is cut over a floor `y` up.
    fn over(y: f32) -> f32 {
        y + PLAN_CUT_METRES * axcenity_core::units::UNITS_PER_METRE as f32
    }

    /// A Farmhouse (two storeys, its floors 2 and 13 up, its front along
    /// Z = 24) in the Workspace of a new editor, its parts made.
    fn farmhouse() -> EditorApp {
        let mut app = EditorApp::new(None);
        let index = HOUSES.iter().position(|h| h.name == "Farmhouse").unwrap();
        let root = HOUSES[index].make(&mut app.world, Vector3::new(0.0, 0.0, 0.0));
        let workspace = app.world.workspace();
        app.world.set_parent(root, Some(workspace)).unwrap();
        app.generate_frame();
        app
    }

    /// A ray from the street straight at the front wall, `y` up, between
    /// the windows.
    fn at_the_front(y: f32) -> Ray {
        Ray {
            origin: Vec3::new(13.0, y, 60.0),
            direction: Vec3::NEG_Z,
        }
    }

    #[test]
    fn the_lighting_tool_opens_the_storey_the_pointer_is_on_and_puts_the_view_back() {
        let mut app = farmhouse();
        app.tool = Tool::Lighting;
        // The upstairs wall: cut over the upstairs floor.
        app.viewport.pointer_ray = Some(at_the_front(18.0));
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), Some(SectionCut::Below(over(13.0))));
        // The ground floor's wall: down to it.
        app.viewport.pointer_ray = Some(at_the_front(6.0));
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), Some(SectionCut::Below(over(2.0))));
        // Down into the open rooms from above: on the ground floor's
        // floor, so it stays, and that's where a light would go.
        let down = Ray {
            origin: Vec3::new(10.0, 60.0, 12.0),
            direction: Vec3::NEG_Y,
        };
        app.viewport.pointer_ray = Some(down);
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), Some(SectionCut::Below(over(2.0))));
        let hit =
            crate::viewport::section::pick_kept(&app.world, down, app.section_cut(), |_| false)
                .expect("the floor inside");
        let y = down.at(hit.distance).y;
        // The floor's top: its level is 2 up and the boards on it.
        assert!((2.0..3.5).contains(&y), "landed at {y}, not on the floor");
        // Off the house: the view as it was.
        app.viewport.pointer_ray = Some(Ray {
            origin: Vec3::new(200.0, 10.0, 200.0),
            direction: Vec3::Y,
        });
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), None);
        // And with the tool put down.
        app.viewport.pointer_ray = Some(at_the_front(6.0));
        app.update_inside_cutaway();
        assert!(app.section_cut().is_some());
        app.tool = Tool::Select;
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), None);
    }

    #[test]
    fn a_section_someone_set_is_left_alone() {
        let mut app = farmhouse();
        app.set_section_height(Some(30.0));
        app.tool = Tool::Lighting;
        app.viewport.pointer_ray = Some(at_the_front(6.0));
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), Some(SectionCut::Below(30.0)));
        app.tool = Tool::Select;
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), Some(SectionCut::Below(30.0)));
    }
}
