//! Insert > Moving Platform (the obstacle course walk, 2026-12-31: a
//! platform going back and forth took a Spline Follower, a Spline and a
//! picked path, and rode half buried). One insert makes the platform where
//! the view is aimed and a see-through End beside it, to the camera's
//! right; dragging either in the Scene changes where it goes (see
//! `axcenity_gameplay::moving_platform`).

use super::*;
use axcenity_locale::tr;

/// How far to the camera's right a new platform's End goes.
const END_AWAY: f32 = 16.0;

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
        let (_, turn) = self.viewport.camera_view();
        let yaw = turn.y.to_radians();
        let tidy = |value: f32| (value * 1000.0).round() / 1000.0 + 0.0;
        let away = Vector3::new(
            tidy(at.x + yaw.cos() * END_AWAY),
            at.y,
            tidy(at.z - yaw.sin() * END_AWAY),
        );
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
