//! The player's own head in first person (`TerrainCache::set_headless`):
//! the camera is inside it, so it sees a copy of the body without it, while
//! the whole body still casts its shadow.
//!
//! Each of the character's items is drawn only into shadows
//! (`DrawList::shadow_only`, under an ID of its own). A skinned item with
//! corners on both the head and the rest of the body (the body's skin, a
//! collar, long hair) gets a copy the camera sees, casting no shadow, whose
//! head joints (the `Head` bone and every bone under it: the jaw, the eyes)
//! squash what they move to the head bone's base (`Skin::with_joints_squashed`).
//! One whose corners all hang on the head (a hairstyle and its strands, the
//! brows, lashes, eyes, teeth, tongue, a hat) gets no copy, and a plain part
//! named `Head` (a block character's) none either. Everything else of the
//! character (its legs' trousers, a held tool) is drawn as it was.

use std::sync::Arc;

use axcenity_assets::{Assets, Model, Rig, Slot};
use axcenity_core::{InstanceId, Value, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{DrawItem, MeshSource, Shape, Skin};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::draw_list::{draw_id, item_ids};

/// A skin joint's index in a corner's joints: the high bits hold a
/// strand corner's anchor (`MeshSource::anchors`).
const JOINT_BITS: u16 = 0xffff;

/// A corner counts as on a joint with at least this much of its weight.
const WEIGHED: f32 = 0.01;

/// What's kept between frames for [`OwnHead::draw`].
#[derive(Default)]
pub(crate) struct OwnHead {
    /// The character whose head the camera is in, if any.
    pub(crate) character: Option<InstanceId>,
    /// Each model's head joints, by model key: `None` for a model without
    /// a skeleton or a `Head` bone.
    heads: FxHashMap<u64, Option<Arc<Head>>>,
    /// Where each mesh's corners hang, by mesh key.
    meshes: FxHashMap<u64, Hangs>,
    /// Last frame's squashed skins, by the skin they were made from: a pose
    /// that didn't change keeps its copy, posed once on the GPU.
    squashed: Vec<(Arc<Skin>, Arc<Skin>)>,
}

/// A model's head joints.
struct Head {
    /// Indices into the rig's joints (and so a skin's) of the head bone and
    /// every bone under it.
    joints: Vec<usize>,
    /// The joint whose bone's base the head squashes to, and that base
    /// where the model was bound, in its fitted space.
    base: (usize, Vec3),
}

/// Where a mesh's corners hang.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hangs {
    /// None on the head: drawn as it is.
    Off,
    /// Only on the head: drawn only into shadows.
    Head,
    /// On both: a squashed copy for the camera.
    Both,
}

impl OwnHead {
    /// Draws the head of [`character`](Self::character) only into shadows,
    /// as the module says, changing `items` and returning the IDs of those
    /// drawn only into shadows. Nothing changes without a character.
    pub(crate) fn draw(
        &mut self,
        world: &World,
        assets: &Assets,
        items: &mut Vec<DrawItem>,
    ) -> Vec<u64> {
        let Some(character) = self.character.filter(|&id| world.get(id).is_some()) else {
            self.squashed.clear();
            return Vec::new();
        };
        let parts: FxHashMap<u64, InstanceId> = std::iter::once(character)
            .chain(world.descendants_iter(character))
            .filter(|&id| world.get(id).is_some_and(|i| i.class().is_base_part()))
            .flat_map(|id| item_ids(id).map(|item| (item, id)))
            .collect();
        let mut shadow_only = FxHashSet::default();
        let mut copies = Vec::new();
        let mut squashed = Vec::new();
        for item in items.iter_mut() {
            let Some(&part) = parts.get(&item.id).filter(|_| item.id != 0) else {
                continue;
            };
            let copy = match self.camera_sees(world, assets, part, item) {
                Seen::AsItIs => continue,
                Seen::Nothing => None,
                Seen::Without(skin) => {
                    let skin = self.squash(&skin.0, skin.1, &mut squashed);
                    Some(DrawItem {
                        skin: Some(skin),
                        casts_shadow: false,
                        ..item.clone()
                    })
                }
            };
            // The copy keeps the item's own ID (its level of detail, its
            // motion between frames); the shadow is drawn under another.
            item.id = draw_id((item.id, "own head"));
            shadow_only.insert(item.id);
            copies.extend(copy);
        }
        self.squashed = squashed;
        items.extend(copies);
        let mut ids: Vec<u64> = shadow_only.into_iter().collect();
        ids.sort_unstable();
        ids
    }

    /// What the camera sees of `item`, one of `part`'s.
    fn camera_sees(
        &mut self,
        world: &World,
        assets: &Assets,
        part: InstanceId,
        item: &DrawItem,
    ) -> Seen {
        let Some(instance) = world.get(part) else {
            return Seen::AsItIs;
        };
        let (Some(skin), Shape::Mesh(mesh)) = (&item.skin, &item.shape) else {
            // A block character's head.
            return if instance.name().eq_ignore_ascii_case("head") {
                Seen::Nothing
            } else {
                Seen::AsItIs
            };
        };
        let Some(model) = instance
            .property("MeshId")
            .and_then(Value::as_str)
            .and_then(|mesh_id| match assets.model_slot(mesh_id) {
                Slot::Ready(model) => Some(model),
                _ => None,
            })
        else {
            return Seen::AsItIs;
        };
        let Some(head) = self.head(&model) else {
            return Seen::AsItIs;
        };
        if skin.joints().len() != model.rig.as_ref().map_or(0, |rig| rig.joints.len()) {
            return Seen::AsItIs;
        }
        let hangs = *self
            .meshes
            .entry(mesh.key())
            .or_insert_with(|| hangs(&**mesh, &head.joints));
        match hangs {
            Hangs::Off => Seen::AsItIs,
            Hangs::Head => Seen::Nothing,
            Hangs::Both => {
                let (joint, bound) = head.base;
                let base = skin.joints()[joint].transform_point3(bound);
                Seen::Without((skin.clone(), (head.joints.clone(), base)))
            }
        }
    }

    /// `model`'s head joints, found once.
    fn head(&mut self, model: &Model) -> Option<Arc<Head>> {
        self.heads
            .entry(model.key())
            .or_insert_with(|| head_of(model.rig.as_deref()?).map(Arc::new))
            .clone()
    }

    /// `skin` with `joints` squashed to `base`, the same copy as last
    /// frame's while it's the same skin.
    fn squash(
        &self,
        skin: &Arc<Skin>,
        (joints, base): (Vec<usize>, Vec3),
        kept: &mut Vec<(Arc<Skin>, Arc<Skin>)>,
    ) -> Arc<Skin> {
        let found = kept
            .iter()
            .chain(&self.squashed)
            .find(|(from, _)| Arc::ptr_eq(from, skin))
            .map(|(_, to)| to.clone());
        let to = found.unwrap_or_else(|| Arc::new(skin.with_joints_squashed(&joints, base)));
        if !kept.iter().any(|(from, _)| Arc::ptr_eq(from, skin)) {
            kept.push((skin.clone(), to.clone()));
        }
        to
    }
}

/// What the camera sees of one of the character's items.
enum Seen {
    AsItIs,
    Nothing,
    /// The skin, its head joints and where they squash to.
    Without((Arc<Skin>, (Vec<usize>, Vec3))),
}

/// Whether `name` is a head bone's: `Head`, or `head` after a rig's prefix
/// (`Armature|head`, `rig:Head`).
fn is_head_bone(name: &str) -> bool {
    let name = name.rsplit([':', '|']).next().unwrap_or(name);
    name.eq_ignore_ascii_case("head")
}

/// The head joints of `rig`: those of its first head bone and every bone
/// under it. `None` without one, or when no joint is on them.
fn head_of(rig: &Rig) -> Option<Head> {
    let top = rig.bones.iter().position(|bone| is_head_bone(&bone.name))?;
    // Bones come parents first, so one pass finds every bone under it.
    let mut under = vec![false; rig.bones.len()];
    under[top] = true;
    for (index, bone) in rig.bones.iter().enumerate().skip(top + 1) {
        under[index] = bone.parent.is_some_and(|parent| under[parent]);
    }
    let joints: Vec<usize> = (0..rig.joints.len())
        .filter(|&joint| under.get(rig.joints[joint].bone) == Some(&true))
        .collect();
    let first = *joints.first()?;
    // The head bone's own joint, else the first under it: its bone's base.
    let joint = joints
        .iter()
        .copied()
        .find(|&joint| rig.joints[joint].bone == top)
        .unwrap_or(first);
    let bound = rig.joints[joint].inverse_bind.inverse();
    let base = rig.fit.transform_point3(bound.transform_point3(Vec3::ZERO));
    Some(Head {
        joints,
        base: (joint, base),
    })
}

/// Where `mesh`'s corners hang, with `head` its head joints.
fn hangs(mesh: &dyn MeshSource, head: &[usize]) -> Hangs {
    let (joints, weights) = (mesh.skin_joints(), mesh.skin_weights());
    let (mut on_head, mut off_head) = (false, false);
    for (joints, weights) in joints.iter().zip(weights) {
        for (&joint, &weight) in joints.iter().zip(weights) {
            if weight < WEIGHED {
                continue;
            }
            if head.contains(&usize::from(joint & JOINT_BITS)) {
                on_head = true;
            } else {
                off_head = true;
            }
        }
        if on_head && off_head {
            return Hangs::Both;
        }
    }
    if on_head { Hangs::Head } else { Hangs::Off }
}

#[cfg(test)]
#[path = "own_head_tests.rs"]
mod tests;
