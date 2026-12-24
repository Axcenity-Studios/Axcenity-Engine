//! Motion matching's side of a running state machine: the character's
//! predicted path, the path it wants, and the path a clip's frame matches.

use super::*;

impl RunningMachine {
    /// Whether its file, or a clip one of its states plays, is one that
    /// `is` picks.
    pub(super) fn uses(&self, is: impl Fn(&str) -> bool) -> bool {
        let file = &self.compiled.file;
        is(&self.path)
            || file
                .states
                .iter()
                .chain(file.layers.iter().flat_map(|layer| &layer.states))
                .any(|state| {
                    state.motion.clips().into_iter().any(|clip| is(clip))
                        || state.motion.motion_set().is_some_and(|set| is(set))
                })
            || self
                .compiled
                .motion_databases()
                .iter()
                .any(|(_, db)| db.clips.iter().any(|clip| is(&clip.path)))
    }

    /// Its path, and the name of the state playing and the point in it.
    pub(super) fn where_it_is(self) -> (String, String, f64) {
        let current = self.machine.current;
        let name = self.compiled.state_name(current.state).to_owned();
        (self.path, name, current.phase)
    }
}

/// Moves `animator`'s simulated character on by `dt` toward its intent and
/// writes the path it predicts from where `owner` stands (MM2). Without an
/// intent there's no path.
pub(super) fn predict_path(
    world: &mut World,
    owner: InstanceId,
    animator: InstanceId,
    simulated: &mut Option<crate::trajectory::Simulated>,
    dt: f64,
) {
    use crate::trajectory::Springs;
    let intent = world.animator(animator).and_then(|live| live.intent);
    let at = world.get(owner).and_then(|thing| {
        let position = thing.property("Position").and_then(Value::as_vector3)?;
        let facing = thing
            .property("Orientation")
            .and_then(Value::as_vector3)
            .map_or(0.0, |o| o.y.to_radians());
        Some((Vec3::new(position.x, position.y, position.z), facing))
    });
    let (Some(intent), Some((position, facing_now))) = (intent, at) else {
        *simulated = None;
        if let Some(live) = world.animator_mut(animator) {
            live.trajectory = None;
        }
        return;
    };
    let velocity = Vec3::new(intent.velocity.x, 0.0, intent.velocity.z);
    let velocity = if velocity.is_finite() {
        velocity
    } else {
        Vec3::ZERO
    };
    let facing = intent
        .facing
        .filter(|facing| facing.is_finite())
        .unwrap_or(facing_now);
    let springs = Springs::default();
    let sim = simulated.get_or_insert_with(Default::default);
    sim.step(velocity, facing_now, facing, dt as f32, springs);
    let points = sim.predict(position, facing_now, velocity, facing, springs);
    if let Some(live) = world.animator_mut(animator) {
        live.trajectory = Some(axcenity_core::Trajectory {
            points: points
                .into_iter()
                .map(|point| axcenity_core::TrajectoryPoint {
                    time: point.time,
                    position: axcenity_core::Vector3::new(
                        point.position.x,
                        point.position.y,
                        point.position.z,
                    ),
                    facing: point.facing,
                })
                .collect(),
        });
    }
}

/// Where the character means to go, for a Motion Matching search: its
/// predicted path and speed turned into its model file's space (MM4).
/// `None` without a path.
pub(super) fn desired(
    world: &World,
    owner: InstanceId,
    animator: InstanceId,
    rig: &Rig,
) -> Option<crate::motion_match::Desired> {
    let live = world.animator(animator)?;
    let trajectory = live.trajectory.as_ref()?;
    let part = world.get(owner)?;
    let vector = |name| part.property(name).and_then(Value::as_vector3);
    let (orientation, size) = (vector("Orientation")?, vector("Size")?);
    let rotation = Quat::from_euler(
        EulerRot::YXZ,
        orientation.y.to_radians(),
        orientation.x.to_radians(),
        orientation.z.to_radians(),
    );
    let size = Vec3::new(size.x, size.y, size.z);
    let points: Vec<(Vec3, f32)> = trajectory
        .points
        .iter()
        .map(|point| {
            (
                Vec3::new(point.position.x, point.position.y, point.position.z),
                point.facing,
            )
        })
        .collect();
    let path = crate::motion_db::trajectory_features(&points, rotation, size, rig.fit);
    let velocity = live.intent.map_or(Vec3::ZERO, |intent| {
        Vec3::new(intent.velocity.x, 0.0, intent.velocity.z)
    });
    let size = Vec3::select(size.abs().cmpgt(Vec3::splat(1e-6)), size, Vec3::ONE);
    let local = rig
        .fit
        .inverse()
        .transform_vector3(rotation.inverse() * velocity / size);
    let speed = Vec3::new(local.x, 0.0, local.z).length();
    Some(crate::motion_match::Desired {
        path,
        speed: if speed.is_finite() { speed } else { 0.0 },
    })
}

/// Where the frame a Motion Matching state plays goes (MM5): its path
/// features put back into the world from the character's place now, the
/// way [`desired`] put the predicted path into the model file's space.
pub(super) fn matched_path(
    world: &World,
    owner: InstanceId,
    animator: InstanceId,
    machine: &RunningMachine,
    rig: &Rig,
) -> Option<axcenity_core::Trajectory> {
    let state = machine.machine.current.state;
    let (_, db) = machine.compiled.matching(state)?;
    let matcher = machine.machine.matcher(state)?;
    let now = world
        .animator(animator)?
        .trajectory
        .as_ref()?
        .points
        .first()?;
    let part = world.get(owner)?;
    let vector = |name| part.property(name).and_then(Value::as_vector3);
    let (orientation, size) = (vector("Orientation")?, vector("Size")?);
    let rotation = Quat::from_euler(
        EulerRot::YXZ,
        orientation.y.to_radians(),
        orientation.x.to_radians(),
        orientation.z.to_radians(),
    );
    let size = Vec3::new(size.x, size.y, size.z);
    let path = db.path_of(matcher.frame(db));
    let start = Vec3::new(now.position.x, now.position.y, now.position.z);
    let mut points = vec![*now];
    for (k, &time) in crate::trajectory::TIMES.iter().enumerate() {
        let offset = rig
            .fit
            .transform_vector3(Vec3::new(path[k * 2], 0.0, path[k * 2 + 1]));
        let mut at = start + rotation * (offset * size);
        at.y = start.y;
        let (x, z) = (path[6 + k * 2], path[6 + k * 2 + 1]);
        points.push(axcenity_core::TrajectoryPoint {
            time,
            position: Vector3::new(at.x, at.y, at.z),
            facing: now.facing + (-x).atan2(-z),
        });
    }
    Some(axcenity_core::Trajectory { points })
}
