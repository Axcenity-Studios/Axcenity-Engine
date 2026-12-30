//! Described characters in edit mode (refinement R10, OPEN-21): a
//! character whose description is kept in it (a HumanoidDescription in
//! its Humanoid) shows that description in the Game Editor's viewport, its
//! identity, items and materials, not its base meshes until Play.
//!
//! No game system runs. Each edit frame:
//!
//! 1. the Character Runtime's [`DescriptionSync`] applies each kept
//!    description that isn't applied in this run yet (a world just opened)
//!    or has changed (an undo, the Properties panel): it registers the
//!    identity in the editor's `Assets` and puts on the parts. For a world
//!    saved after its description was applied this changes nothing in the
//!    world, so nothing becomes unsaved. Like the parts' placement below
//!    it's done unrecorded, so Collaborate doesn't send it: each computer
//!    shows a kept description itself;
//! 2. the described characters are posed **standing** (since 2026-12-30;
//!    before, at rest in the A-pose, which reads as broken to a newcomer),
//!    with their identity worn live (ADR-0041): a copy of each in a World
//!    of its own, where nothing plays but each Animator's state machine,
//!    is posed by `anim`'s Animators in the first frame of the state it
//!    starts in (Idle), a Fighter with bare hands in the first frame of its
//!    boxing stance (`FightStance`), and the poses are drawn on the
//!    editor's own Instances. Nothing moves and nothing is saved: the
//!    rig and animation tools and Character Studio pose their own previews
//!    (at rest where they need it). The parts that follow the body are
//!    placed on it as Play would place them. Posing runs again only when
//!    one of those characters changes (or a model, the body's or a part's,
//!    is still loading).
//!
//! Two things keep that showing honest under the Game Editor's own edits:
//!
//! - **Undo, Revert and other whole-world steps.** A recorded step can put
//!   back a character as it was before edit mode showed it (its base body,
//!   no parts) with the same Instance IDs and the same `Base` and `Data`,
//!   which the sync alone would count as already applied. So what each
//!   character showed after the last step (its body, the body's model and
//!   identity, its parts) is kept, and a character whose showing changed
//!   is forgotten by the sync and applied again.
//! - **Prefab copies.** A copy's overrides are what differs from its
//!   prefab. A prefab file keeps a described character unapplied (the
//!   project crate writes the default `Character` prefab without applying
//!   it; Play applies it where it spawns), so what edit mode derives in a
//!   copy (the body's model, size and identity, its parts and their
//!   placement) would show as the person's overrides. So the source a
//!   copy is compared with is shown the same way: applied and posed at
//!   rest in memory (never written to the file) and set on the copy's
//!   link, unrecorded. A copy nobody changed then has no overrides, Revert
//!   all puts back the shown prefab, and saving writes only what the
//!   person changed; opening the project shows it again.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use axcenity_anim::{Animators, Poses};
use axcenity_assets::{Assets, Slot};
use axcenity_core::prefab::PrefabSource;
use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_gameplay::description::{self as applier, APPLIED_DESCRIPTION, DescriptionSync};

/// See the module documentation. One per open project (its `Assets`).
#[derive(Default)]
pub(crate) struct EditCharacters {
    sync: DescriptionSync,
    /// The edit-mode poses, by the editor's Instances.
    poses: Poses,
    /// What [`Self::poses`] were made from: a hash of each described
    /// character's Instances and their revisions.
    made_from: u64,
    /// Whether every described body was posed (a model still loading
    /// isn't yet, so posing runs again next frame).
    complete: bool,
    /// What each kept description's character showed after the last step,
    /// by the description (see the module documentation).
    shown: HashMap<InstanceId, Showing>,
    /// Prefab sources shown as edit mode shows their copies: each as read
    /// from its file, and shown. `Arc`s, compared by address: a copy's
    /// link holds one or the other.
    sources: Vec<(Arc<PrefabSource>, Arc<PrefabSource>)>,
}

/// What applying a description put on a character: its body, the body's
/// model and identity, and the parts it wears.
#[derive(PartialEq)]
struct Showing {
    body: Option<InstanceId>,
    mesh: Option<Value>,
    identity: Option<Value>,
    parts: Vec<InstanceId>,
}

impl EditCharacters {
    /// Applies what isn't applied yet and poses the described characters.
    /// Returns what couldn't be applied, each said once.
    pub(crate) fn step(&mut self, world: &mut World, assets: &Assets) -> Vec<String> {
        // Applying doesn't add or take away kept descriptions, so the
        // characters found now are the ones after it.
        let characters = described_characters(world);
        // A character whose showing a recorded step took away (or changed)
        // since the last step is applied again.
        for &character in &characters {
            if let Some(description) = applier::applied_instance(world, character)
                && let Some(was) = self.shown.get(&description)
                && *was != showing(world, character)
            {
                self.sync.forget(description);
            }
        }
        // What edit mode puts on is the editor's own showing of a kept
        // description, which every computer makes for itself: Collaborate
        // doesn't send it (`World::unrecorded`).
        let sync = &mut self.sync;
        let errors = world.unrecorded(|world| sync.step(world, assets));
        self.shown = characters
            .iter()
            .filter_map(|&character| {
                let description = applier::applied_instance(world, character)?;
                Some((description, showing(world, character)))
            })
            .collect();
        if characters.is_empty() {
            self.poses.clear();
            self.made_from = 0;
            self.complete = true;
            self.sources.clear();
            return errors;
        }
        self.show_sources(world, assets, &characters);
        if self.complete && stamp(world, &characters) == self.made_from {
            return errors;
        }
        let (poses, complete) = pose_standing(world, assets, &characters);
        self.poses = poses;
        self.complete = complete;
        // Taken after the parts were placed, so placing them doesn't
        // count as a change next frame.
        self.made_from = stamp(world, &characters);
        errors
    }

    /// The edit-mode poses, by Instance, for the viewport.
    pub(crate) fn poses(&self) -> &Poses {
        &self.poses
    }

    /// Sets the link of each prefab copy that holds (or is) one of
    /// `characters` to its source as edit mode shows it (see the module
    /// documentation), made once per source. A source whose models are
    /// still loading is tried again next step.
    fn show_sources(&mut self, world: &mut World, assets: &Assets, characters: &[InstanceId]) {
        let mut roots = Vec::new();
        for &character in characters {
            let mut at = Some(character);
            while let Some(id) = at {
                let instance = world.get(id);
                if instance.is_some_and(|i| i.prefab().is_some()) && !roots.contains(&id) {
                    roots.push(id);
                }
                at = instance.and_then(|i| i.parent());
            }
        }
        for root in roots {
            let Some(mut link) = world.get(root).and_then(|i| i.prefab()).cloned() else {
                continue;
            };
            let Some(source) = link.source.clone() else {
                continue;
            };
            if self
                .sources
                .iter()
                .any(|(_, shown)| Arc::ptr_eq(shown, &source))
            {
                continue;
            }
            let shown = match self
                .sources
                .iter()
                .find(|(read, _)| Arc::ptr_eq(read, &source))
            {
                Some((_, shown)) => Arc::clone(shown),
                None => {
                    let Some(shown) = shown_source(&source, assets) else {
                        continue;
                    };
                    self.sources.push((source, Arc::clone(&shown)));
                    shown
                }
            };
            link.source = Some(shown);
            // A link isn't a property: setting it isn't recorded, sent or
            // saved (a copy's file keeps its prefab's path and overrides).
            let _ = world.set_prefab(root, Some(link));
        }
        // Kept while a copy (or an undo step) still holds the shown one.
        self.sources
            .retain(|(_, shown)| Arc::strong_count(shown) > 1);
    }
}

/// What applying a description put on `character` (see [`Showing`]).
fn showing(world: &World, character: InstanceId) -> Showing {
    let body = applier::body_of(world, character);
    let held = body.and_then(|body| world.get(body));
    Showing {
        body,
        mesh: held.and_then(|b| b.property("MeshId")).cloned(),
        identity: held
            .and_then(|b| b.attribute(axcenity_anim::IDENTITY))
            .cloned(),
        parts: held
            .map(|b| b.children().to_vec())
            .unwrap_or_default()
            .into_iter()
            .filter(|id| {
                world
                    .get(*id)
                    .is_some_and(|part| part.attribute(applier::DESCRIPTION_PART).is_some())
            })
            .collect(),
    }
}

/// `source` as edit mode shows a copy of it: its described characters
/// applied and posed standing, in memory. `None` while a model it needs is
/// still loading.
fn shown_source(source: &Arc<PrefabSource>, assets: &Assets) -> Option<Arc<PrefabSource>> {
    let characters = described_characters(&source.world);
    if characters.is_empty() {
        return Some(Arc::clone(source));
    }
    let mut shown = (**source).clone();
    // Errors are the copy's to say (it's applied from the same description).
    let _ = DescriptionSync::default().step(&mut shown.world, assets);
    let (_, complete) = pose_standing(&mut shown.world, assets, &characters);
    complete.then(|| Arc::new(shown))
}

/// Poses `characters` standing in a World of their own and takes the
/// placement of the parts that follow each body back to `world`'s
/// Instances. Returns the poses, by `world`'s Instances, and whether every
/// body was posed (or its model can't be read).
fn pose_standing(world: &mut World, assets: &Assets, characters: &[InstanceId]) -> (Poses, bool) {
    // Whether any part is still loading, taken before posing: a part whose
    // model comes in while the others are posed (it loads on its own
    // thread) isn't posed this time, so this pose isn't complete even
    // though nothing is loading any more by the end of it. Taken after
    // posing, a hairstyle that came in during it (reading its strands
    // makes it one of the last) was left unposed for good.
    let parts_in = characters.iter().all(|&character| {
        applier::body_of(world, character).is_none_or(|body| none_loading(world, assets, body))
    });
    let mut shadow = World::new();
    let shadow_workspace = shadow.workspace();
    // The shadow's Instance → the editor's.
    let mut back: HashMap<InstanceId, InstanceId> = HashMap::new();
    for &character in characters {
        let Ok(copy) = shadow.copy_from(world, character) else {
            continue;
        };
        let _ = shadow.set_parent(copy, Some(shadow_workspace));
        pair(world, character, &shadow, copy, &mut back);
    }
    // Nothing plays in edit mode: each Animator keeps its state machine,
    // which stands its body in the first frame of its starting state (a
    // Fighter's in its boxing stance), and nothing else animates.
    let animated = shadow.all_below(shadow_workspace, |class| {
        matches!(
            class,
            ClassName::Animation
                | ClassName::IKControl
                | ClassName::Ragdoll
                | ClassName::FaceControls
        )
    });
    for id in animated {
        let _ = shadow.destroy(id);
    }
    let fighters: Vec<InstanceId> = back
        .keys()
        .copied()
        .filter(|&copy| {
            shadow
                .get(copy)
                .is_some_and(|i| i.class() == ClassName::Fighter)
        })
        .collect();
    for fighter in fighters {
        stand_in_stance(&mut shadow, assets, fighter);
    }
    // A fresh Animators each time: the shadow's IDs are new. The first
    // step takes each state machine into its starting state; the second,
    // of no time, poses the bodies there at its full weight.
    let mut animators = Animators::new();
    animators.update(&mut shadow, assets, 0.0);
    animators.update(&mut shadow, assets, 0.0);
    let poses: Poses = animators
        .poses()
        .iter()
        .filter_map(|(id, posed)| back.get(id).map(|own| (*own, posed.clone())))
        .collect();
    // The parts that follow a body, placed on it as Play places them.
    for (&copy, &own) in &back {
        let follows = shadow.get(copy).is_some_and(|part| {
            part.class() == ClassName::MeshPart
                && part
                    .parent()
                    .and_then(|parent| shadow.get(parent))
                    .is_some_and(|parent| parent.class() == ClassName::MeshPart)
        });
        if !follows {
            continue;
        }
        for name in ["Size", "Position", "Orientation"] {
            let wanted = shadow
                .get(copy)
                .and_then(|part| part.property(name))
                .cloned();
            let now = world.get(own).and_then(|part| part.property(name));
            if let Some(wanted) = wanted
                && now != Some(&wanted)
            {
                world.unrecorded(|world| {
                    let _ = world.set_property(own, name, wanted);
                });
            }
        }
    }
    // Done when every body is posed, or its model can't be read, and no
    // part on it was still loading when it was posed: a part (a garment,
    // the hair) whose model comes in after the body's is placed and posed
    // only by posing again, so until then it would stay where it was made,
    // unposed.
    let complete = parts_in
        && characters.iter().all(|&character| {
            applier::body_of(world, character).is_none_or(|body| {
                poses.contains_key(&body)
                    || matches!(
                        assets.model_slot(&mesh_of(world, body).unwrap_or_default()),
                        Slot::Failed
                    )
            })
        });
    (poses, complete)
}

/// A MeshPart's `MeshId`.
fn mesh_of(world: &World, id: InstanceId) -> Option<String> {
    world
        .get(id)
        .filter(|part| part.class() == ClassName::MeshPart)
        .and_then(|part| part.property("MeshId"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// Whether no part below `body` has a model still loading.
fn none_loading(world: &World, assets: &Assets, body: InstanceId) -> bool {
    world.descendants_iter(body).all(|part| {
        mesh_of(world, part).is_none_or(|mesh| {
            mesh.is_empty() || !matches!(assets.model_slot(&mesh), Slot::Loading)
        })
    })
}

/// Every character in the Workspace that keeps a description (as
/// `DescriptionSync` finds them), each once, in tree order.
fn described_characters(world: &World) -> Vec<InstanceId> {
    let mut found = Vec::new();
    let kept = world.all_below(world.workspace(), |class| {
        class == ClassName::HumanoidDescription
    });
    for description in kept {
        let Some(holder) = world.get(description).and_then(|held| held.parent()) else {
            continue;
        };
        let Some(holder_instance) = world.get(holder) else {
            continue;
        };
        let character = if holder_instance.class() == ClassName::Humanoid {
            holder_instance.parent()
        } else if world.get(description).map(|held| held.name()) == Some(APPLIED_DESCRIPTION) {
            Some(holder)
        } else {
            None
        };
        if let Some(character) = character
            && !found.contains(&character)
        {
            found.push(character);
        }
    }
    found
}

/// The boxing stance's state, as the Fighter plays it between blows
/// (`gameplay` `combat_system.rs`).
const STANCE_STATE: &str = "FightStance";

/// Stands the character of `fighter` (in the shadow) in the first frame of
/// its state machine's boxing stance, at full weight, when it fights with
/// bare hands and its state machine has one: a Fighter reads as one before
/// Play. Else it stands as its state machine starts.
fn stand_in_stance(shadow: &mut World, assets: &Assets, fighter: InstanceId) {
    let unarmed = shadow
        .get(fighter)
        .and_then(|f| f.property("Moveset"))
        .is_none_or(|moveset| matches!(moveset, Value::EnumItem(item) if item.item == "Unarmed"));
    let Some(model) = shadow.get(fighter).and_then(|f| f.parent()) else {
        return;
    };
    if !unarmed {
        return;
    }
    let animator = shadow.descendants(model).into_iter().find_map(|id| {
        let instance = shadow.get(id)?;
        let machine = match instance.property("StateMachine") {
            Some(Value::String(machine)) if instance.class() == ClassName::Animator => machine,
            _ => return None,
        };
        (!machine.is_empty()).then(|| (id, machine.clone()))
    });
    let Some((animator, machine)) = animator else {
        return;
    };
    let Some(clip) = axcenity_anim::read_state_machine(assets, &machine)
        .ok()
        .and_then(|file| {
            file.states
                .into_iter()
                .find(|state| state.name == STANCE_STATE)
                .and_then(|state| match state.motion {
                    axcenity_anim::files::Motion::Clip(path) => Some(path),
                    _ => None,
                })
        })
    else {
        return;
    };
    let Ok(animation) = shadow.create(ClassName::Animation) else {
        return;
    };
    let _ = shadow.set_property(animation, "Clip", Value::String(clip));
    let _ = shadow.set_parent(animation, Some(animator));
    let Some(track) = shadow.load_animation(animator, animation) else {
        return;
    };
    let order = shadow.animator_mut(animator).map(|a| a.start_order());
    if let Some(state) = shadow.animation_track_mut(track) {
        state.playing = true;
        state.looped = Some(true);
        state.time = 0.0;
        state.speed = 0.0;
        state.weight = 1.0;
        state.target_weight = 1.0;
        state.fade = 0.0;
        if let Some(order) = order {
            state.order = order;
        }
    }
}

/// A hash of `characters` and everything in them, with each Instance's
/// revision: the same number means nothing in them changed.
fn stamp(world: &World, characters: &[InstanceId]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for &character in characters {
        for id in std::iter::once(character).chain(world.descendants(character)) {
            id.hash(&mut hasher);
            world.get(id).map(|i| i.revision()).hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// Notes that `copy` in `shadow` is `own` in `world`, and so on down
/// their trees. `World::copy_from` keeps the children's order and leaves
/// out scripts without a file (and what's in them), so they're skipped
/// here too.
fn pair(
    world: &World,
    own: InstanceId,
    shadow: &World,
    copy: InstanceId,
    back: &mut HashMap<InstanceId, InstanceId>,
) {
    back.insert(copy, own);
    let kept: Vec<InstanceId> = world
        .get(own)
        .map(|instance| instance.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|child| {
            world
                .get(*child)
                .is_some_and(|child| !child.class().is_script() || child.source_file().is_some())
        })
        .collect();
    let copies = shadow
        .get(copy)
        .map(|instance| instance.children().to_vec())
        .unwrap_or_default();
    for (own, copy) in kept.into_iter().zip(copies) {
        pair(world, own, shadow, copy, back);
    }
}
