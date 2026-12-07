//! Whole poses: copied and pasted by bone path, mirrored left to right, and
//! kept in the project as one-key clips (a pose library is a folder of
//! them, so a pose is an ordinary keyed clip anywhere else).

use axcenity_anim::{
    ClipFile, HumanBone, HumanoidMap, PropertyKeyframe, PropertyName, PropertyTrack,
    bone_from_numbers, bone_numbers, bone_paths, find_bone,
};
use axcenity_assets::{BoneTransform, Rig};
use axcenity_render::glam::{Quat, Vec3};

/// Where the project's saved poses are kept.
pub const POSES_FOLDER: &str = "assets/animations/Poses";

/// Bones' transforms by their paths (`Hips/Spine`), as a `Bone` track
/// names them, so a pose goes onto any skeleton with those bones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NamedPose {
    pub bones: Vec<(String, BoneTransform)>,
}

impl NamedPose {
    /// `bones` of `rig` as posed in `pose`, or every named bone if `bones`
    /// is empty.
    pub fn take(rig: &Rig, pose: &[BoneTransform], bones: &[usize]) -> Self {
        let paths = bone_paths(rig);
        let chosen: Vec<usize> = if bones.is_empty() {
            (0..rig.bones.len()).collect()
        } else {
            bones.to_vec()
        };
        Self {
            bones: chosen
                .into_iter()
                .filter(|&bone| !rig.bones[bone].name.is_empty())
                .filter_map(|bone| {
                    let at = pose.get(bone).copied().unwrap_or(rig.bones[bone].rest);
                    Some((paths.get(bone)?.clone(), at))
                })
                .collect(),
        }
    }

    /// The bones of `rig` it names, with their transforms.
    pub fn put(&self, rig: &Rig) -> Vec<(usize, BoneTransform)> {
        let paths = bone_paths(rig);
        self.bones
            .iter()
            .filter_map(|(path, at)| Some((find_bone(rig, &paths, path)?, *at)))
            .collect()
    }

    /// As a clip of one key a bone at 0 s, a second long.
    pub fn to_clip(&self) -> ClipFile {
        let mut file = ClipFile::new(1.0);
        file.looping = false;
        for (index, (path, at)) in self.bones.iter().enumerate() {
            file.tracks.push(PropertyTrack {
                id: format!("pose{}", index + 1),
                target: path.clone(),
                property: PropertyName::Bone,
                keys: vec![PropertyKeyframe::new(
                    format!("k{}", index + 1),
                    0.0,
                    bone_numbers(at),
                )],
            });
        }
        file
    }

    /// A clip's bone keys at 0 s (each track's first key).
    pub fn from_clip(file: &ClipFile) -> Self {
        Self {
            bones: file
                .tracks
                .iter()
                .filter(|track| track.property == PropertyName::Bone)
                .filter_map(|track| {
                    let key = track.keys.iter().min_by(|a, b| a.time.total_cmp(&b.time))?;
                    Some((track.target.clone(), bone_from_numbers(&key.value)?))
                })
                .collect(),
        }
    }
}

/// Each bone's partner on the other side of the body: by humanoid role, or
/// by its name with Left and Right swapped, or itself.
pub fn partners(rig: &Rig) -> Vec<usize> {
    let map = HumanoidMap::detect(&rig.bones);
    let mut partner: Vec<usize> = (0..rig.bones.len()).collect();
    for (index, bone) in rig.bones.iter().enumerate() {
        if let Some(other) = swapped_name(&bone.name).and_then(|name| rig.bone(&name)) {
            partner[index] = other;
        }
    }
    for (role, bone) in map.roles() {
        if let Some(other) = map.get(role.mirrored()) {
            partner[bone] = other;
        }
    }
    partner
}

/// `name` with its side swapped (`LeftHand` / `RightHand`, `hand_l` /
/// `hand_r`, `Hand.L` / `Hand.R`), if it names one.
fn swapped_name(name: &str) -> Option<String> {
    const PAIRS: [(&str, &str); 4] = [
        ("Left", "Right"),
        ("left", "right"),
        ("_l", "_r"),
        (".L", ".R"),
    ];
    for (a, b) in PAIRS {
        for (from, to) in [(a, b), (b, a)] {
            if let Some(rest) = name.strip_prefix(from)
                && from.chars().next().is_some_and(char::is_alphabetic)
            {
                return Some(format!("{to}{rest}"));
            }
            if let Some(start) = name.strip_suffix(from)
                && !from.chars().next().is_some_and(char::is_alphabetic)
            {
                return Some(format!("{start}{to}"));
            }
        }
    }
    None
}

/// Across the body, from right to left, in the rig's file space at rest.
fn across(rig: &Rig) -> Vec3 {
    let map = HumanoidMap::detect(&rig.bones);
    let rest = rig.world(&[]);
    let at = |role| {
        map.get(role)
            .map(|bone: usize| rest[bone].w_axis.truncate())
    };
    for (left, right) in [
        (HumanBone::LeftUpperArm, HumanBone::RightUpperArm),
        (HumanBone::LeftUpperLeg, HumanBone::RightUpperLeg),
        (HumanBone::LeftHand, HumanBone::RightHand),
    ] {
        if let (Some(l), Some(r)) = (at(left), at(right))
            && let Some(dir) = (l - r).try_normalize()
        {
            return dir;
        }
    }
    Vec3::X
}

/// A turn seen in a mirror across the plane with normal `n`.
fn reflect(turn: Quat, n: Vec3) -> Quat {
    let v = Vec3::new(turn.x, turn.y, turn.z);
    let r = v - 2.0 * v.dot(n) * n;
    Quat::from_xyzw(-r.x, -r.y, -r.z, turn.w).normalize()
}

/// The pose mirrored left to right: each bone takes its partner's turn
/// from rest, seen in the mirror, and a root's move from rest is mirrored.
/// With `only`, just the partners of those bones change (the selection's
/// shape copied to the other side). Returns the bones it set and their
/// transforms. It assumes the skeleton is symmetric at rest, as humanoids
/// are.
pub fn mirrored(
    rig: &Rig,
    pose: &[BoneTransform],
    only: Option<&[usize]>,
) -> Vec<(usize, BoneTransform)> {
    let n = across(rig);
    let partner = partners(rig);
    let rest_world = rig.world(&[]);
    let world = rig.world(pose);
    let turn_of = |m: &axcenity_render::glam::Mat4| m.to_scale_rotation_translation().1.normalize();
    let targets: Vec<bool> = match only {
        Some(bones) => {
            let mut chosen = vec![false; rig.bones.len()];
            for &bone in bones {
                if let Some(&other) = partner.get(bone) {
                    chosen[other] = true;
                }
            }
            chosen
        }
        None => vec![true; rig.bones.len()],
    };
    let source = |bone: usize| match only {
        Some(_) => (0..rig.bones.len())
            .find(|&b| partner[b] == bone)
            .unwrap_or(bone),
        None => partner[bone],
    };
    // Each bone's turn in the file's space after mirroring, parents first.
    let mut turned: Vec<Quat> = Vec::with_capacity(rig.bones.len());
    let mut out = Vec::new();
    for (bone, info) in rig.bones.iter().enumerate() {
        let current = pose.get(bone).copied().unwrap_or(info.rest);
        if !targets[bone] || info.name.is_empty() {
            turned.push(turn_of(&world[bone]));
            continue;
        }
        let from = source(bone);
        let delta = turn_of(&world[from]) * turn_of(&rest_world[from]).inverse();
        let goal = (reflect(delta, n) * turn_of(&rest_world[bone])).normalize();
        let parent = info.parent.map_or(Quat::IDENTITY, |parent| turned[parent]);
        let mut set = current;
        set.rotation = (parent.inverse() * goal).normalize();
        // A bone in the middle (the hips) moved off its rest is moved the
        // mirrored way, across the plane as its parent sees it.
        if partner[bone] == bone {
            let moved = current.translation - info.rest.translation;
            let n_here = info.parent.map_or(n, |parent| {
                (turn_of(&rest_world[parent]).inverse() * n).normalize_or(n)
            });
            set.translation = info.rest.translation + moved - 2.0 * moved.dot(n_here) * n_here;
        }
        turned.push(goal);
        out.push((bone, set));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn humanoid() -> std::sync::Arc<axcenity_assets::Model> {
        let project =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/humanoid");
        axcenity_assets::Assets::new(project)
            .model_blocking("assets/models/Humanoid/Humanoid.glb")
            .unwrap()
    }

    #[test]
    fn a_pose_saved_as_a_clip_comes_back_the_same() {
        let model = humanoid();
        let rig = model.rig.as_ref().unwrap();
        let mut pose = rig.rest_pose();
        let arm = rig.bone("LeftUpperArm").unwrap();
        pose[arm].rotation = Quat::from_rotation_z(0.7) * pose[arm].rotation;
        let named = NamedPose::take(rig, &pose, &[arm]);
        let clip = ClipFile::from_json(&named.to_clip().to_json()).unwrap();
        let back = NamedPose::from_clip(&clip).put(rig);
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].0, arm);
        assert!(back[0].1.rotation.angle_between(pose[arm].rotation) < 1e-5);
    }

    #[test]
    fn mirroring_a_raised_left_arm_raises_the_right_one_the_same_way_and_twice_is_the_start() {
        let model = humanoid();
        let rig = model.rig.as_ref().unwrap();
        let rest = rig.rest_pose();
        let mut pose = rest.clone();
        let left = rig.bone("LeftUpperArm").unwrap();
        let (lhand, rhand) = (
            rig.bone("LeftHand").unwrap(),
            rig.bone("RightHand").unwrap(),
        );
        // Turn the left arm about the body's front-back axis, raising it.
        let n = across(rig);
        let up = Vec3::Y;
        let forward = n.cross(up).normalize();
        let world = rig.world(&rest);
        let parent = world[rig.bones[left].parent.unwrap()]
            .to_scale_rotation_translation()
            .1;
        let raise = Quat::from_axis_angle(forward, 0.8);
        pose[left].rotation = (parent.inverse() * raise * parent * pose[left].rotation).normalize();

        let mut flipped = pose.clone();
        for (bone, at) in mirrored(rig, &pose, None) {
            flipped[bone] = at;
        }
        let joint = |pose: &[BoneTransform], bone: usize| rig.world(pose)[bone].w_axis.truncate();
        let reflect_point = |p: Vec3| p - 2.0 * p.dot(n) * n;
        // The right hand is where the left one was, seen in the mirror, and
        // the left is back at rest.
        assert!(joint(&flipped, rhand).distance(reflect_point(joint(&pose, lhand))) < 1e-3);
        assert!(joint(&flipped, lhand).distance(joint(&rest, lhand)) < 1e-3);
        // Mirroring again gives the pose back.
        let mut twice = flipped.clone();
        for (bone, at) in mirrored(rig, &flipped, None) {
            twice[bone] = at;
        }
        assert!(joint(&twice, lhand).distance(joint(&pose, lhand)) < 1e-3);

        // Mirroring only the left arm copies its shape to the right arm and
        // leaves the left as it is.
        let arm: Vec<usize> = vec![left, rig.bone("LeftLowerArm").unwrap(), lhand];
        let copied = mirrored(rig, &pose, Some(&arm));
        assert!(copied.iter().all(|(bone, _)| !arm.contains(bone)));
        let mut both = pose.clone();
        for (bone, at) in copied {
            both[bone] = at;
        }
        assert!(joint(&both, rhand).distance(reflect_point(joint(&pose, lhand))) < 1e-3);
        assert!(joint(&both, lhand).distance(joint(&pose, lhand)) < 1e-6);
    }

    #[test]
    fn side_names_swap() {
        assert_eq!(swapped_name("LeftHand").as_deref(), Some("RightHand"));
        assert_eq!(swapped_name("hand_r").as_deref(), Some("hand_l"));
        assert_eq!(swapped_name("Hand.L").as_deref(), Some("Hand.R"));
        assert_eq!(swapped_name("Spine"), None);
    }
}
