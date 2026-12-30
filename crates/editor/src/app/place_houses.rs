//! Quick Building's houses placed like the Place panel's pieces
//! (coordinator 2026-12-30): a house picked from the menu is armed, its
//! see-through ghost follows the mouse over the ground, orange with what's
//! in the way when it would stand on a road or anything else, turned with
//! `,` and `.`, and a click puts it there. Picked without the mouse moving
//! (or from the command palette), its ghost waits on open ground near the
//! middle of the view, where Enter or a click there puts it.
//!
//! A house's piece name is its name ([`QuickHouse::name`]); its pose's
//! foot is the middle of its walls on the ground, and its yaw its plan's
//! `Orientation` (its front, +Z, turned toward the camera).

use std::sync::OnceLock;

use axcenity_core::{ClassName, InstanceId, Vector3, World};
use axcenity_locale::{tr, tr_args};
use axcenity_render::glam::{DVec3, Quat, Vec2, Vec3};

use super::place_browser::{Look, Pose, tidy_yaw};
use super::quick_house_menu::front_towards;
use super::quick_houses::HOUSES;
use super::*;
use crate::spawning::{InTheWay, in_the_way, open_ground_for};
use crate::viewport::ghost::{Scratch, Verdict};

/// Room kept clear round a house's walls, in units (a porch and its steps
/// reach out in front).
const ROOM: f32 = 2.0;

/// The house whose piece name `piece` is.
pub(in crate::app) fn house_of(piece: &str) -> Option<usize> {
    HOUSES.iter().position(|house| house.name == piece)
}

/// What a house is called, in the editor's language.
pub(in crate::app) fn house_name(index: usize) -> &'static str {
    HOUSES.get(index).map_or("", |house| tr(house.name))
}

/// Units each house's walls cover across and deep, and about how tall it
/// stands to its roof's ridge, worked out once (each is made to measure
/// it).
fn measures(index: usize) -> (f32, f32, f32) {
    static MEASURES: OnceLock<Vec<(f32, f32, f32)>> = OnceLock::new();
    MEASURES.get_or_init(|| {
        HOUSES
            .iter()
            .map(|house| {
                let (width, depth) = house.size();
                let mut world = World::new();
                let plan = house.make(&mut world, Vector3::new(0.0, 0.0, 0.0));
                let levels = std::iter::once(plan)
                    .chain(world.descendants(plan))
                    .filter(|&id| is_plan(&world, id))
                    .count();
                (width, depth, tall(house.floor_up, levels, width, depth))
            })
            .collect()
    })[index]
}

/// About how tall a house `levels` high stands, to its roof's ridge.
fn tall(floor_up: f32, levels: usize, width: f32, depth: f32) -> f32 {
    floor_up + levels as f32 * 11.0 + width.min(depth) * 0.4
}

fn size_of(index: usize) -> (f32, f32) {
    let (width, depth, _) = measures(index);
    (width, depth)
}

/// The ground a house needs: its walls and [`ROOM`] round them.
fn footprint(index: usize) -> Vec2 {
    let (width, depth) = size_of(index);
    Vec2::new(width + 2.0 * ROOM, depth + 2.0 * ROOM)
}

/// Where the corner a house is made round goes for its middle to stand at
/// `middle` turned `degrees`.
fn corner_for(index: usize, middle: Vec3, degrees: f32) -> Vec3 {
    let (width, depth) = size_of(index);
    let turn = Quat::from_rotation_y(degrees.to_radians());
    middle - turn * Vec3::new(width / 2.0, 0.0, depth / 2.0)
}

/// House `index`'s look standing with its middle on its own origin,
/// unturned: its walls, floors and roof made in a world of their own.
pub(in crate::app) fn house_look(
    assets: &axcenity_assets::Assets,
    folder: Option<&std::path::Path>,
    index: usize,
    camera: axcenity_render::Camera,
) -> Option<Look> {
    let house = HOUSES.get(index)?;
    let mut scratch = Scratch::of(&World::new(), &[]);
    let corner = corner_for(index, Vec3::ZERO, 0.0);
    let plan = house.make(
        &mut scratch.world,
        Vector3::new(corner.x, corner.y, corner.z),
    );
    let workspace = scratch.world.workspace();
    scratch.world.set_parent(plan, Some(workspace)).ok()?;
    // Every wall, floor, opening and roof is a generator of its own; the
    // scratch world keeps what they make while the ghost is kept.
    let made: Vec<InstanceId> = std::iter::once(plan)
        .chain(scratch.world.descendants(plan))
        .collect();
    scratch.make(assets, &made);
    // The built-in materials its pieces name (its roof covering, its
    // downpipes' steel) go into the project first, as a put-down house's
    // do, or drawing them asks for files that aren't there yet.
    if let Some(folder) = folder {
        super::project_materials::write_named(folder, &scratch.world, plan, assets);
    }
    let items = scratch.draw_items(assets, camera, &[plan]);
    let (_, _, height) = measures(index);
    (!items.is_empty()).then_some((items, scratch, height))
}

fn is_plan(world: &World, id: InstanceId) -> bool {
    world
        .get(id)
        .is_some_and(|i| i.class() == ClassName::FloorPlan)
}

/// A ghost's reason for what's in a house's way.
fn reason(in_the_way: InTheWay) -> String {
    match in_the_way {
        InTheWay::Thing(name) => tr_args("Overlaps {name}", &[("name", &name)]),
        InTheWay::NoGround => tr("There's no ground under all of it").to_owned(),
    }
}

impl EditorApp {
    /// Where house `index` would stand, turned `turn` degrees more than
    /// facing the camera: on the ground under the mouse, or, while it
    /// `waits` (the mouse not moved since it was picked, or not over the
    /// Scene view), on open ground near what the middle of the view looks
    /// at. `None` with nothing to stand on.
    pub(in crate::app) fn house_pose(
        &self,
        index: usize,
        turn: f64,
        waits_at: Option<Vec3>,
    ) -> Option<Pose> {
        let world = &self.world;
        let under_mouse = || -> Option<Vec3> {
            let ray = self.viewport.pointer_ray?;
            let hit = axcenity_scene::pick_hit(world, ray, None)?;
            (hit.normal.y >= 0.5).then(|| ray.at(hit.distance))
        };
        let foot = match (waits_at, under_mouse()) {
            (Some(spot), _) => spot,
            (None, Some(foot)) => foot,
            (None, None) => self.open_spot_for_house(index),
        };
        let foot = Vec3::new(self.snap.units(foot.x), foot.y, self.snap.units(foot.z));
        let eye = self.viewport.render_camera().position;
        let yaw = tidy_yaw(f64::from(front_towards(eye - foot)) + turn);
        let verdict = in_the_way(world, foot, footprint(index), yaw as f32)
            .map_or(Verdict::Fits, |why| Verdict::Blocked(reason(why)));
        Some(Pose {
            foot: foot.as_dvec3(),
            yaw,
            lines_to: None,
            verdict,
        })
    }

    /// Open ground for house `index` near what the middle of the view
    /// looks at (as Quick Building put one before 2026-12-30), or that
    /// spot when there's none near.
    fn open_spot_for_house(&self, index: usize) -> Vec3 {
        let spot = self.viewport.spawn_spot(&self.world).point;
        let size = footprint(index);
        open_ground_for(&self.world, spot, size, 3.0 * size.max_element()).unwrap_or(spot)
    }

    /// Arms house `index`: its ghost waits on open ground near the middle
    /// of the view (the camera stepping back when it wouldn't all be seen)
    /// until the mouse moves over the Scene view, then follows it; a click
    /// or Enter puts it where it is. Its style's materials are written
    /// into the project now, for the ghost to show them.
    pub(in crate::app) fn arm_house(&mut self, index: usize) {
        let Some(house) = HOUSES.get(index) else {
            return;
        };
        if self.playing() {
            return;
        }
        self.install_house_materials(index);
        self.arm_piece(house.name);
        let spot = self.open_spot_for_house(index);
        let (width, depth, height) = measures(index);
        let reach = 0.5 * Vec2::new(width, depth).length();
        let seen = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
            .into_iter()
            .all(|(x, z)| {
                self.viewport
                    .shows(spot + Vec3::new(x * reach, 0.0, z * reach), height)
            });
        if !seen {
            let center = spot + Vec3::Y * (height / 2.0);
            let radius = 0.5 * Vec3::new(width, height, depth).length();
            self.viewport.frame(center, radius, 0.0, 0.0);
        }
        if let Some(placing) = self.placing.as_mut() {
            placing.waits_at = Some(spot);
        }
    }

    /// Writes house `index`'s style's materials into the project.
    fn install_house_materials(&mut self, index: usize) {
        let Some(house) = HOUSES.get(index) else {
            return;
        };
        for file in house.style().material_files() {
            if let Some(entry) = architectural_materials::of_file(&file) {
                self.install_architectural_material(entry);
            }
        }
    }

    /// Puts house `index` with its middle at `foot`, turned `yaw` degrees:
    /// selected, as one undo step, with its style's materials written into
    /// the project first, and the camera stepped back if it would be
    /// inside.
    pub(in crate::app) fn put_house(&mut self, index: usize, foot: DVec3, yaw: f64) -> bool {
        if self.playing() {
            return false;
        }
        let Some(house) = HOUSES.get(index) else {
            return false;
        };
        let degrees = (yaw.rem_euclid(360.0) as f32 * 1000.0).round() / 1000.0;
        let corner = corner_for(index, foot.as_vec3(), degrees);
        let tidy = super::floor_plans::tidy;
        let ground = Vector3::new(tidy(corner.x), tidy(corner.y), tidy(corner.z));
        self.install_house_materials(index);
        let id = house.make_turned(&mut self.world, ground, degrees);
        let workspace = self.world.workspace();
        let name = tree::unique_name(&self.world, workspace, house.name);
        let _ = self.world.set_name(id, &name);
        let end = self.world.get(workspace).map_or(0, |w| w.children().len());
        let place = Place {
            parent: workspace,
            index: end,
        };
        if !self.place(id, Some(place), format!("Insert {name}")) {
            return false;
        }
        self.select_from_viewport(Some(id));
        self.generate_frame();
        // A camera close to where it lands would end up inside it.
        let (width, depth, height) = measures(index);
        let center = foot.as_vec3() + Vec3::Y * (height / 2.0);
        let radius = 0.5 * Vec3::new(width, height, depth).length();
        let eye = self.viewport.fly_camera().position;
        if eye.distance(center) < radius * 2.0 {
            self.viewport.frame(center, radius, 0.0, 0.0);
        }
        true
    }

    /// Puts house `index` where its ghost would wait: on open ground near
    /// the middle of the view, its front to the camera (tests, the
    /// cutaway's house).
    #[cfg(test)]
    pub(in crate::app) fn insert_quick_house(&mut self, index: usize) {
        let spot = self.open_spot_for_house(index);
        if let Some(pose) = self.house_pose(index, 0.0, Some(spot)) {
            self.put_house(index, pose.foot, pose.yaw);
        }
    }
}

#[cfg(test)]
#[path = "place_houses_tests.rs"]
mod tests;
