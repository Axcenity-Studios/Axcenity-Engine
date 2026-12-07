//! A humanoid's bones by body region (Body, Spine, Head, each arm, hand
//! and leg), for the drawer's grouped list and for selecting a region at
//! once. A bone no role names (a twist bone, a socket, a finger tip) is in
//! the region of the nearest bone above it that has one.

use axcenity_anim::{HumanBone, HumanoidMap, Side};
use axcenity_assets::Rig;

/// A part of a humanoid's body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Region {
    /// The hips and what's above them (a root bone).
    Body,
    Spine,
    /// The neck, the head and what's on it (eyes, jaw).
    Head,
    Arm(Side),
    /// The hand and its fingers.
    Hand(Side),
    Leg(Side),
}

impl Region {
    /// Every region, in the drawer's order.
    pub const ALL: [Region; 9] = [
        Region::Body,
        Region::Spine,
        Region::Head,
        Region::Arm(Side::Left),
        Region::Hand(Side::Left),
        Region::Arm(Side::Right),
        Region::Hand(Side::Right),
        Region::Leg(Side::Left),
        Region::Leg(Side::Right),
    ];

    pub fn label(self) -> &'static str {
        match self {
            Region::Body => "Body",
            Region::Spine => "Spine",
            Region::Head => "Head",
            Region::Arm(Side::Left) => "Left arm",
            Region::Arm(Side::Right) => "Right arm",
            Region::Hand(Side::Left) => "Left hand",
            Region::Hand(Side::Right) => "Right hand",
            Region::Leg(Side::Left) => "Left leg",
            Region::Leg(Side::Right) => "Right leg",
        }
    }

    /// The region a humanoid role is in.
    fn of(role: HumanBone) -> Region {
        use HumanBone::*;
        match role {
            Hips => Region::Body,
            Spine | Chest | UpperChest => Region::Spine,
            Neck | Head => Region::Head,
            LeftShoulder | LeftUpperArm | LeftLowerArm => Region::Arm(Side::Left),
            RightShoulder | RightUpperArm | RightLowerArm => Region::Arm(Side::Right),
            LeftHand => Region::Hand(Side::Left),
            RightHand => Region::Hand(Side::Right),
            Finger(side, ..) => Region::Hand(side),
            LeftUpperLeg | LeftLowerLeg | LeftFoot | LeftToes => Region::Leg(Side::Left),
            RightUpperLeg | RightLowerLeg | RightFoot | RightToes => Region::Leg(Side::Right),
        }
    }
}

/// How many of the body's roles a rig needs matched to be grouped by
/// region: enough that the groups mean something.
const ENOUGH_ROLES: usize = 8;

/// Each named bone's region, or `None` for a rig that isn't a humanoid
/// (too few roles match its bone names). Unnamed bones get `None`.
pub fn regions(rig: &Rig) -> Option<Vec<Option<Region>>> {
    let map = HumanoidMap::detect(&rig.bones);
    let body = map.roles().filter(|(role, _)| !role.is_finger()).count();
    if body < ENOUGH_ROLES || map.get(HumanBone::Hips).is_none() {
        return None;
    }
    let mut own = vec![None; rig.bones.len()];
    for (role, bone) in map.roles() {
        if let Some(slot) = own.get_mut(bone) {
            *slot = Some(Region::of(role));
        }
    }
    // Parents come first, so each bone can take its parent's region.
    let mut regions: Vec<Option<Region>> = vec![None; rig.bones.len()];
    for (index, bone) in rig.bones.iter().enumerate() {
        let inherited = bone.parent.and_then(|parent| regions[parent]);
        regions[index] = own[index].or(inherited);
    }
    // What's above the hips (a root) is the body's.
    for (index, bone) in rig.bones.iter().enumerate() {
        if regions[index].is_none() {
            regions[index] = Some(Region::Body);
        }
        if bone.name.is_empty() {
            regions[index] = None;
        }
    }
    Some(regions)
}

/// The named bones of `rig` in `region`, in [`body_order`].
pub fn region_bones(rig: &Rig, region: Region) -> Vec<usize> {
    let Some(regions) = regions(rig) else {
        return Vec::new();
    };
    let order = body_order(rig);
    let mut bones: Vec<usize> = (0..rig.bones.len())
        .filter(|&bone| regions[bone] == Some(region))
        .collect();
    bones.sort_by_key(|&bone| order[bone]);
    bones
}

/// How a bone is named in its region's list: without the side its region
/// already says (`LeftIndexProximal` is `IndexProximal` under Left hand).
pub fn short_name(name: &str) -> &str {
    ["Left", "Right", "left_", "right_", "L_", "R_"]
        .iter()
        .find_map(|side| {
            name.strip_prefix(side)
                .filter(|rest| rest.chars().next().is_some_and(|c| c.is_uppercase()))
        })
        .unwrap_or(name)
}

/// A sort key for each bone of a humanoid `rig` that lists a region's
/// bones in body order (a hand, then its thumb to its little finger, each
/// from the knuckle out), a bone no role names right after the bone above
/// it that has one.
pub fn body_order(rig: &Rig) -> Vec<(usize, usize, usize)> {
    let map = HumanoidMap::detect(&rig.bones);
    let mut role = vec![None; rig.bones.len()];
    for (human, bone) in map.roles() {
        if let Some(slot) = role.get_mut(bone) {
            *slot = Some(human.index());
        }
    }
    let mut keys: Vec<(usize, usize, usize)> = Vec::with_capacity(rig.bones.len());
    for (index, bone) in rig.bones.iter().enumerate() {
        let key = match (role[index], bone.parent.map(|parent| keys[parent])) {
            (Some(rank), _) => (rank, 0, index),
            (None, Some((rank, depth, _))) => (rank, depth + 1, index),
            (None, None) => (0, 0, index),
        };
        keys.push(key);
    }
    keys
}
