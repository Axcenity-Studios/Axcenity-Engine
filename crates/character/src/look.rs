//! Where the camera goes: zoom limits and distance, the camera's place
//! behind the character or at its eyes, following where it looks, and
//! the eyes found on the posed skeleton.

use crate::*;

/// How close and how far a third-person camera may be.
pub(crate) fn zoom_limits(world: &World, id: InstanceId) -> (f32, f32) {
    let min = number(world, id, "CameraMinZoomDistance")
        .unwrap_or(0.5)
        .max(MIN_CAMERA_DISTANCE);
    let max = number(world, id, "CameraMaxZoomDistance")
        .unwrap_or(128.0)
        .max(min);
    (min, max)
}

pub(crate) fn camera_distance(world: &World, id: InstanceId) -> f32 {
    let (min, max) = zoom_limits(world, id);
    number(world, id, "CameraDistance")
        .unwrap_or(12.0)
        .clamp(min, max)
}

/// Moves a third-person camera `notches` wheel notches closer (out when
/// negative), within its zoom limits, and keeps the distance in
/// `CameraDistance`, so a script reads the zoom and can set it.
pub(crate) fn zoom(world: &mut World, id: InstanceId, notches: f32) {
    if notches == 0.0 || !notches.is_finite() {
        return;
    }
    let distance = camera_distance(world, id);
    let (min, max) = zoom_limits(world, id);
    let step = (distance * ZOOM_PER_NOTCH).max(MIN_ZOOM_STEP);
    let zoomed = (distance - notches * step).clamp(min, max);
    let _ = world.set_property(id, "CameraDistance", Value::Number(f64::from(zoomed)));
}

pub(crate) fn camera_height(world: &World, id: InstanceId) -> f32 {
    number(world, id, "CameraHeight").unwrap_or(4.0)
}

/// `standing` is the standing height of a crouched character: the camera
/// drops as far as its top did. A first-person camera sits at the eyes,
/// above the middle of the body; a third-person one sits behind the point
/// it looks at.
pub(crate) fn pose_camera(
    world: &World,
    id: InstanceId,
    eye: Eye,
    orbit: Orbit,
    standing: Option<f32>,
    eyes: Option<Vector3>,
    reach: Option<f32>,
) -> Option<CharacterCamera> {
    let body = Body::read(world, id)?;
    let drop = standing.map_or(0.0, |height| (height - body.height).max(0.0));
    let (sy, cy) = orbit.yaw.sin_cos();
    let (sp, cp) = orbit.pitch.sin_cos();
    let forward = (-sy * cp, sp, -cy * cp);
    let yaw = (orbit.yaw.to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
    let orientation = Vector3::new(orbit.pitch.to_degrees(), yaw, 0.0);
    if let Some(eyes) = eyes {
        // The posed eyes, turned as the body is now, and a little in front
        // of them the way the camera faces (more looking down).
        let turn = world
            .get(body.parts[0])
            .and_then(|part| part.property("Orientation"))
            .and_then(Value::as_vector3)
            .map_or(0.0, |o| o.y.to_radians());
        let (x, z) = turn_by(eyes.x, eyes.z, turn);
        let ahead = EYE_FORWARD + EYE_FORWARD_DOWN * (-sp).max(0.0);
        let position = Vector3::new(
            body.pivot_x + x - sy * ahead,
            body.feet_y + eyes.y,
            body.pivot_z + z - cy * ahead,
        );
        return Some(CharacterCamera {
            position,
            orientation,
            heard_at: position,
        });
    }
    let (height, distance) = match eye {
        Eye::Follow => (camera_height(world, id), camera_distance(world, id)),
        Eye::Eyes => match Eye::of(world, id) {
            // A third-person body without eye bones: where its camera looks.
            Some(Eye::Follow) => (camera_height(world, id), 0.0),
            _ => (number(world, id, "EyeHeight").unwrap_or(4.5), 0.0),
        },
    };
    // A wall behind it holds the camera closer (`camera.rs`).
    let distance = reach.map_or(distance, |reach| distance.min(reach));
    let look_y = body.feet_y + height - drop;
    Some(CharacterCamera {
        position: Vector3::new(
            body.pivot_x - forward.0 * distance,
            look_y - forward.1 * distance,
            body.pivot_z - forward.2 * distance,
        ),
        orientation,
        heard_at: Vector3::new(body.pivot_x, look_y, body.pivot_z),
    })
}

/// Where a third-person camera looks (above the feet by `CameraHeight`),
/// and the way back from there to the camera (a unit vector).
pub(crate) fn follow_look(
    world: &World,
    id: InstanceId,
    orbit: Orbit,
    standing: Option<f32>,
) -> Option<(Vector3, Vector3)> {
    let body = Body::read(world, id)?;
    let drop = standing.map_or(0.0, |height| (height - body.height).max(0.0));
    let (sy, cy) = orbit.yaw.sin_cos();
    let (sp, cp) = orbit.pitch.sin_cos();
    let look = Vector3::new(
        body.pivot_x,
        body.feet_y + camera_height(world, id) - drop,
        body.pivot_z,
    );
    Some((look, Vector3::new(sy * cp, -sp, cy * cp)))
}

/// `(x, z)` turned `angle` radians about Y, the way [`Controllers::turn`]
/// turns parts.
pub(crate) fn turn_by(x: f32, z: f32, angle: f32) -> (f32, f32) {
    let (sin, cos) = angle.sin_cos();
    (x * cos + z * sin, -x * sin + z * cos)
}

/// Whether a bone's name is a left or right eye's: `LeftEye`, `RightEye`,
/// `eye.L`, `eye_R`, `rig:LeftEye` and the like.
pub(crate) fn is_eye_bone(name: &str) -> bool {
    let name = name.rsplit(':').next().unwrap_or(name);
    let plain: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase();
    matches!(plain.as_str(), "lefteye" | "righteye" | "eyel" | "eyer")
}

/// The middle of the eyes of skinned MeshPart `part` in the world, as
/// `poses` has it posed (at rest without a pose); `None` unless it has
/// two eye bones.
pub(crate) fn eyes_of(
    world: &World,
    assets: &Assets,
    poses: &Poses,
    part: InstanceId,
) -> Option<Vector3> {
    let instance = world.get(part)?;
    if instance.class() != ClassName::MeshPart {
        return None;
    }
    let mesh = instance.property("MeshId").and_then(Value::as_str)?;
    let rig = assets.model_blocking(mesh)?.rig.clone()?;
    let bones: Vec<usize> = (0..rig.bones.len())
        .filter(|&bone| is_eye_bone(&rig.bones[bone].name))
        .collect();
    if bones.len() != 2 {
        return None;
    }
    let posed = poses.get(&part).map(|posed| &**posed);
    let mut sum = Vector3::new(0.0, 0.0, 0.0);
    for bone in bones {
        let at = axcenity_anim::ragdoll::bone_in_world(world, part, &rig, posed, bone)?.w_axis;
        sum = Vector3::new(sum.x + at.x, sum.y + at.y, sum.z + at.z);
    }
    Some(Vector3::new(sum.x * 0.5, sum.y * 0.5, sum.z * 0.5))
}
