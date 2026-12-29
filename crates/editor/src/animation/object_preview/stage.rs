//! A skinned root posed as Play poses it. The preview's bones are posed
//! by `anim`'s Animators on a still copy of the root (nothing plays there:
//! its Animator holds the preview's pose, [`Animators::hold`]), so what
//! goes on after the clips goes on here too: a character's identity worn
//! live, its body sliders and twist bones, and the parts inside it (its
//! clothes, hair and eyes) following its skeleton. A part inside it with
//! an Animator of its own (a held prop) keeps that Animator, still, so it
//! isn't fitted to the body like clothing: Play doesn't fit it either. The
//! copy keeps the preview's `InstanceId`s, so its poses draw on the
//! preview's Instances. A face can be shown too ([`Stage::pose`]'s
//! `face`): a FaceControls of the stage's own then holds those values, with
//! no blinking or idle motion of its own, so the face is drawn as Play
//! draws it (its profile, eye bones, jaw and lids).

use axcenity_anim::Animators;
use axcenity_assets::{Assets, BoneTransform, Slot};
use axcenity_core::face::FACE_CONTROLS;
use axcenity_core::{ClassName, InstanceId, Value, World};

/// The name of the FaceControls a shown face is held by.
const SHOWN_FACE: &str = "ShownFace";

/// A pose and the root's place, and the face shown, a stage was posed for.
type MadeFor = (Vec<BoneTransform>, Vec<Option<Value>>, Option<Vec<f32>>);

/// What sets where a MeshPart is.
const PLACE: [&str; 3] = ["Size", "Position", "Orientation"];

pub(super) struct Stage {
    /// The root it was made for.
    pub root: InstanceId,
    world: World,
    animators: Animators,
    /// The pose, the root's place and the face it was last posed for.
    made_for: Option<MadeFor>,
    /// The FaceControls holding a shown face, once one was shown.
    face: Option<InstanceId>,
    /// Every model it needs was loaded when it was last posed.
    complete: bool,
    /// Where each other part was when the copy was taken: one the
    /// Animators move from there (an accessory hung from the body's
    /// socket, a held prop) is placed in the preview as they place it.
    taken: Vec<(InstanceId, Vec<Option<Value>>)>,
}

impl Stage {
    /// A still copy of `root` in `world` (the preview's copy as taken):
    /// nothing in it animates but its Animator, which gets no state
    /// machine (one is made if it has none).
    pub fn new(world: &World, root: InstanceId) -> Stage {
        let mut world = world.clone();
        let animated = world.all_below(world.workspace(), |class| {
            matches!(
                class,
                ClassName::Animator
                    | ClassName::Animation
                    | ClassName::IKControl
                    | ClassName::Ragdoll
                    | ClassName::FaceControls
            )
        });
        let mut animator = None;
        for id in animated {
            let class = world.get(id).map(|i| i.class());
            let parent = world.get(id).and_then(|i| i.parent());
            let mine = parent == Some(root) && animator.is_none();
            // A MeshPart inside the root with an Animator of its own (a
            // held prop) animates itself in Play, so it never follows the
            // body like clothing: it keeps its Animator here, still.
            let own = parent.is_some_and(|parent| {
                parent != root
                    && world.is_descendant_of(parent, root)
                    && world
                        .get(parent)
                        .is_some_and(|i| i.class() == ClassName::MeshPart)
            });
            if class == Some(ClassName::Animator) && (mine || own) {
                let _ = world.set_property(id, "StateMachine", Value::String(String::new()));
                if mine {
                    animator = Some(id);
                }
            } else {
                let _ = world.destroy(id);
            }
        }
        if animator.is_none()
            && let Ok(id) = world.create(ClassName::Animator)
        {
            let _ = world.set_parent(id, Some(root));
        }
        let taken = world
            .descendants_iter(world.workspace())
            .filter(|&id| id != root)
            .filter(|&id| {
                world
                    .get(id)
                    .is_some_and(|i| matches!(i.class(), ClassName::MeshPart | ClassName::Part))
            })
            .map(|id| (id, place_of(&world, id)))
            .collect();
        Stage {
            root,
            world,
            animators: Animators::new(),
            made_for: None,
            face: None,
            complete: false,
            taken,
        }
    }

    /// Poses the root with `pose` where `posed` has it, with `face` (a
    /// value for each of [`FACE_CONTROLS`]) on its face if one is given,
    /// places the parts that follow it in `posed`, and returns the poses,
    /// by Instance. Empty when the root's model isn't posed (still
    /// loading).
    pub fn pose(
        &mut self,
        posed: &mut World,
        assets: &Assets,
        pose: &[BoneTransform],
        face: Option<&[f32]>,
    ) -> axcenity_scene::Poses {
        let root = self.root;
        let place: Vec<Option<Value>> = PLACE
            .iter()
            .map(|name| posed.get(root).and_then(|i| i.property(name)).cloned())
            .collect();
        let fresh = self.made_for.as_ref().is_some_and(|(made, at, shown)| {
            made == pose && *at == place && shown.as_deref() == face
        });
        if !fresh || !self.complete {
            self.show_face(face);
            for (name, value) in PLACE.iter().zip(&place) {
                if let Some(value) = value {
                    let _ = self.world.set_property(root, name, value.clone());
                }
            }
            self.animators.hold(root, Some(pose.to_vec()));
            self.animators.update(&mut self.world, assets, 0.0);
            // Its problems are Play's to say: the preview shows what it can.
            let _ = self.animators.take_errors();
            self.made_for = Some((pose.to_vec(), place, face.map(<[f32]>::to_vec)));
            self.complete = self.animators.poses().contains_key(&root)
                && self.meshes().iter().all(|mesh| {
                    mesh.is_empty() || !matches!(assets.model_slot(mesh), Slot::Loading)
                });
        }
        // The parts that follow the body, placed on it as Play places them
        // (the preview's copy is posed again from the copy as taken each
        // frame, so this is done each frame).
        for part in self.world.descendants_iter(root).collect::<Vec<_>>() {
            let follows = self.world.get(part).is_some_and(|i| {
                i.class() == ClassName::MeshPart
                    && i.parent()
                        .and_then(|parent| self.world.get(parent))
                        .is_some_and(|parent| parent.class() == ClassName::MeshPart)
            });
            if !follows || posed.get(part).is_none() {
                continue;
            }
            for name in PLACE {
                if let Some(value) = self.world.get(part).and_then(|i| i.property(name)) {
                    let _ = posed.set_property(part, name, value.clone());
                }
            }
        }
        // Parts the Animators moved (sockets): where they put them.
        for (part, taken) in &self.taken {
            let now = place_of(&self.world, *part);
            if now == *taken || posed.get(*part).is_none() {
                continue;
            }
            for (name, value) in PLACE.iter().zip(now) {
                if let Some(value) = value {
                    let _ = posed.set_property(*part, name, value);
                }
            }
        }
        self.animators
            .poses()
            .iter()
            .filter(|(id, _)| **id == root || self.world.is_descendant_of(**id, root))
            .map(|(id, posed)| (*id, posed.clone()))
            .collect()
    }

    /// Sets the stage's FaceControls to `face`, making it the first time,
    /// or sets it back to all zero for none.
    fn show_face(&mut self, face: Option<&[f32]>) {
        if face.is_none() && self.face.is_none() {
            return;
        }
        let id = match self.face {
            Some(id) if self.world.get(id).is_some() => id,
            _ => {
                let Ok(id) = self.world.create(ClassName::FaceControls) else {
                    return;
                };
                let _ = self.world.set_parent(id, Some(self.root));
                let _ = self.world.set_name(id, SHOWN_FACE);
                for (name, value) in [
                    ("BlinkEnabled", Value::Bool(false)),
                    ("IdleMotion", Value::Number(0.0)),
                ] {
                    let _ = self.world.set_property(id, name, value);
                }
                self.face = Some(id);
                id
            }
        };
        for (i, control) in FACE_CONTROLS.iter().enumerate() {
            let value = face.and_then(|f| f.get(i)).copied().unwrap_or(0.0);
            let _ = self
                .world
                .set_property(id, control.name, Value::Number(f64::from(value)));
        }
    }

    /// The `MeshId` of the root and every MeshPart inside it.
    fn meshes(&self) -> Vec<String> {
        std::iter::once(self.root)
            .chain(self.world.descendants_iter(self.root))
            .filter_map(|id| self.world.get(id))
            .filter(|i| i.class() == ClassName::MeshPart)
            .filter_map(|i| i.property("MeshId").and_then(Value::as_str))
            .map(str::to_owned)
            .collect()
    }
}

/// Where `part` is in `world`: its Size, Position and Orientation.
fn place_of(world: &World, part: InstanceId) -> Vec<Option<Value>> {
    PLACE
        .iter()
        .map(|name| world.get(part).and_then(|i| i.property(name)).cloned())
        .collect()
}
