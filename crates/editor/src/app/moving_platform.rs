//! Insert > Moving Platform (the obstacle course walk, 2026-12-31: a
//! platform going back and forth took a Spline Follower, a Spline and a
//! picked path, and rode half buried). One insert makes the platform where
//! the view is aimed and a see-through End beside it, to the camera's
//! right; dragging either in the Scene changes where it goes (see
//! `axcenity_gameplay::moving_platform`).

use super::*;
use axcenity_locale::tr;
use axcenity_render::glam::Vec3;
use axcenity_scene::Ray;

/// How far from the platform a new platform's End goes.
const END_AWAY: f32 = 16.0;
/// How often along the way, in units, [`way_is_clear`] looks.
const WAY_STEP: f32 = 2.0;

/// Where a new platform at `at` sized `size` sends its End: [`END_AWAY`]
/// units to the camera's right (`yaw`), else left, else away from the
/// camera at `eye`, else towards it, whichever way first has nothing in
/// the platform's way (the obstacle course walk: an End to the right ran
/// the platform through a block), one `shown` in the view before one that
/// isn't. To the right when every way is taken.
pub(super) fn end_spot(
    world: &World,
    at: Vector3,
    size: Vector3,
    yaw: f32,
    eye: Vector3,
    shown: impl Fn(Vector3) -> bool,
) -> Vector3 {
    let right = (yaw.cos(), -yaw.sin());
    let across = (-right.1, right.0);
    // The across way that goes from the camera first.
    let from_eye = (at.x - eye.x, at.z - eye.z);
    let away = if across.0 * from_eye.0 + across.1 * from_eye.1 >= 0.0 {
        across
    } else {
        (-across.0, -across.1)
    };
    let tidy = |value: f32| (value * 1000.0).round() / 1000.0 + 0.0;
    let spot = |(x, z): (f32, f32)| {
        Vector3::new(tidy(at.x + x * END_AWAY), at.y, tidy(at.z + z * END_AWAY))
    };
    let ways = [right, (-right.0, -right.1), away, (-away.0, -away.1)];
    let clear: Vec<Vector3> = ways
        .into_iter()
        .map(spot)
        .filter(|&to| way_is_clear(world, at, to, size))
        .collect();
    // One in view first, so both ends can be dragged where they are.
    clear
        .iter()
        .copied()
        .find(|&to| shown(to))
        .or_else(|| clear.first().copied())
        .unwrap_or_else(|| spot(right))
}

/// Whether a platform sized `size` going from `from` to `to` meets
/// nothing standing up into it on the way: looking down over its
/// footprint every [`WAY_STEP`] units, nothing is higher than its bottom.
/// The platform and its End aren't in the world yet, so they don't count.
fn way_is_clear(world: &World, from: Vector3, to: Vector3, size: Vector3) -> bool {
    let (from, to) = (
        Vec3::new(from.x, from.y, from.z),
        Vec3::new(to.x, to.y, to.z),
    );
    let half = Vec3::new(size.x, size.y, size.z).abs() / 2.0 - Vec3::new(0.25, 0.0, 0.25);
    let steps = ((to - from).length() / WAY_STEP).ceil().max(1.0) as usize;
    let top = from.y.max(to.y) + 200.0;
    (0..=steps).all(|k| {
        let middle = from.lerp(to, k as f32 / steps as f32);
        let bottom = middle.y - half.y + 0.05;
        [
            (0.0, 0.0),
            (1.0, 1.0),
            (1.0, -1.0),
            (-1.0, 1.0),
            (-1.0, -1.0),
        ]
        .into_iter()
        .all(|(dx, dz)| {
            let ray = Ray {
                origin: Vec3::new(middle.x + dx * half.x, top, middle.z + dz * half.z),
                direction: Vec3::NEG_Y,
            };
            axcenity_scene::pick_hit(world, ray, None)
                .is_none_or(|hit| ray.at(hit.distance).y <= bottom)
        })
    })
}

impl EditorApp {
    /// Inserts a moving platform and its End as one undo step, the
    /// platform resting on what the view is aimed at, in the Workspace or
    /// the selected Model or Folder (never inside a part or a character),
    /// and selects the platform.
    pub(super) fn insert_moving_platform(&mut self, near: Option<InstanceId>) {
        let workspace = self.world.workspace();
        let mut parent = tree::insert_parent(&self.world, near, Insertable::MovingPlatform);
        while parent != workspace
            && self.world.get(parent).is_some_and(|p| {
                p.class().is_base_part() || tree::has_controller(&self.world, parent)
            })
        {
            parent = self
                .world
                .get(parent)
                .and_then(|p| p.parent())
                .unwrap_or(workspace);
        }
        let position = self.insert_position();
        let (platform, end) = tree::moving_platform(&mut self.world, position, position);
        self.put_in_front_of_camera(platform);
        let at = self
            .world
            .get(platform)
            .and_then(|p| p.property("Position"))
            .and_then(Value::as_vector3)
            .unwrap_or(position);
        let (eye, turn) = self.viewport.camera_view();
        let yaw = turn.y.to_radians();
        let size = self
            .world
            .get(platform)
            .and_then(|p| p.property("Size"))
            .and_then(Value::as_vector3)
            .unwrap_or(Vector3::new(8.0, 1.0, 8.0));
        let viewport = &self.viewport;
        let seen = |p: Vector3| viewport.shows(Vec3::new(p.x, p.y, p.z), size.y);
        let away = end_spot(&self.world, at, size, yaw, eye, seen);
        // Both ends in view, to drag either where it should be.
        if !seen(at) || !seen(away) {
            let (from, to) = (
                Vec3::new(at.x, at.y, at.z),
                Vec3::new(away.x, away.y, away.z),
            );
            let radius = from.distance(to) / 2.0 + size.x.max(size.z) / 2.0;
            self.viewport.frame((from + to) / 2.0, radius, 0.0, 0.0);
        }
        let _ = self
            .world
            .set_property(end, "Position", Value::Vector3(away));
        let mut moves = Vec::new();
        for id in [platform, end] {
            let name = self
                .world
                .get(id)
                .map(|i| i.name().to_owned())
                .unwrap_or_default();
            let name = tree::unique_name(&self.world, parent, &name);
            self.world.set_name(id, &name).expect("just made");
            let index = self.world.get(parent).map_or(0, |p| p.children().len());
            let place = Place { parent, index };
            if history::put(&mut self.world, id, Some(place)).is_ok() {
                moves.push(Move {
                    id,
                    before: None,
                    after: Some(place),
                });
            }
        }
        self.history.record_files_and_tree(
            &mut self.world,
            "Insert Moving Platform".to_owned(),
            Vec::new(),
            moves,
        );
        self.history.seal();
        self.output.info(tr(
            "The platform goes to its see-through End and back during Play. Drag either one in \
             the Scene to change where it goes.",
        ));
        self.select_from_viewport(Some(platform));
    }
}
