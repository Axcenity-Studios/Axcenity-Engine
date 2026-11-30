//! Which unanchored parts never move in a Play test: [`PlayWatch`] notes
//! them when Play starts, looks at a share of them each frame (every one
//! about once a second at 60 frames a second), and at Stop says which
//! assemblies stayed put the whole time ([`StillReport`]).
//!
//! A part counts as moved once it's 0.05 studs or 1 degree from where it
//! started. It's measured on the game's own world (the server's), whose
//! Instances have the edited world's IDs, so the report names parts the
//! editor can anchor. Parts something could move later without touching
//! them in this test are never watched: characters, Tools, seats, parts
//! with scripts, prompts or click detectors inside, and parts that joints
//! or movers hold.

use std::collections::BTreeSet;

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

/// A Play test shorter than this says nothing about what never moves.
pub const MIN_SECONDS: f64 = 5.0;
/// Farther than this from where it started, in studs, a part has moved.
const MOVED_STUDS: f32 = 0.05;
/// Turned more than this, in degrees, a part has moved.
const MOVED_DEGREES: f32 = 1.0;
/// Each frame looks at this share of the parts.
const FRAMES_PER_ROUND: usize = 60;

/// What a Play test found ([`PlayWatch::finish`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StillReport {
    /// How long the game played, in its own seconds.
    pub seconds: f64,
    /// How many unanchored parts were watched.
    pub watched: usize,
    /// The assemblies (parts welded together) none of whose parts moved.
    pub assemblies: Vec<Vec<InstanceId>>,
}

struct Watched {
    id: InstanceId,
    position: Vector3,
    orientation: Vector3,
    /// The part's motion revision when last looked at: the same number
    /// means it hasn't moved since, so it isn't measured again.
    revision: u64,
    moved: bool,
}

/// The unanchored parts of one Play test, while it plays.
pub struct PlayWatch {
    parts: Vec<Watched>,
    /// Each assembly's parts, as indices into `parts`.
    assemblies: Vec<Vec<usize>>,
    next: usize,
    seconds: f64,
}

impl PlayWatch {
    /// Notes the unanchored parts of `world`, the game's world as Play starts.
    pub fn start(world: &World) -> PlayWatch {
        let busy = held_by_constraints(world);
        let candidates: Vec<InstanceId> = world
            .all_below(world.workspace(), ClassName::is_base_part)
            .into_iter()
            .filter(|&id| !busy.contains(&id) && may_watch(world, id))
            .collect();
        let welds = axcenity_physics::assembly::welds(world);
        let groups = axcenity_physics::assembly::group(&candidates, &welds);
        // A weld to a part that isn't watched (anchored, or held) holds
        // the whole assembly: leave it out.
        let watched: BTreeSet<InstanceId> = candidates.iter().copied().collect();
        let mut parts = Vec::new();
        let mut assemblies = Vec::new();
        for group in groups {
            let welded_out = welds.iter().any(|&(a, b)| {
                (group.contains(&a) && !watched.contains(&b))
                    || (group.contains(&b) && !watched.contains(&a))
            });
            if welded_out {
                continue;
            }
            let mut members = Vec::new();
            for id in group {
                let Some(part) = world.get(id) else {
                    continue;
                };
                members.push(parts.len());
                parts.push(Watched {
                    id,
                    position: vector(part.property("Position")),
                    orientation: vector(part.property("Orientation")),
                    revision: part.motion_revision(),
                    moved: false,
                });
            }
            if !members.is_empty() {
                assemblies.push(members);
            }
        }
        PlayWatch {
            parts,
            assemblies,
            next: 0,
            seconds: 0.0,
        }
    }

    /// One Play frame of `seconds`: looks at the next share of the parts.
    pub fn frame(&mut self, world: &World, seconds: f64) {
        self.seconds += seconds.max(0.0);
        if self.parts.is_empty() {
            return;
        }
        let share = self.parts.len().div_ceil(FRAMES_PER_ROUND);
        for _ in 0..share {
            let index = self.next % self.parts.len();
            self.next = index + 1;
            look(&mut self.parts[index], world);
        }
    }

    /// The test is over: looks at every part once more, in `world` as Play
    /// stops.
    pub fn finish(mut self, world: &World) -> StillReport {
        for part in &mut self.parts {
            look(part, world);
        }
        let assemblies = self
            .assemblies
            .iter()
            .filter(|members| members.iter().all(|&index| !self.parts[index].moved))
            .map(|members| members.iter().map(|&index| self.parts[index].id).collect())
            .collect();
        StillReport {
            seconds: self.seconds,
            watched: self.parts.len(),
            assemblies,
        }
    }
}

fn look(part: &mut Watched, world: &World) {
    if part.moved {
        return;
    }
    let Some(instance) = world.get(part.id) else {
        // Destroyed in Play: something did something to it.
        part.moved = true;
        return;
    };
    if instance.motion_revision() == part.revision {
        return;
    }
    part.revision = instance.motion_revision();
    let position = vector(instance.property("Position"));
    let orientation = vector(instance.property("Orientation"));
    let distance = ((position.x - part.position.x).powi(2)
        + (position.y - part.position.y).powi(2)
        + (position.z - part.position.z).powi(2))
    .sqrt();
    let turned = [
        orientation.x - part.orientation.x,
        orientation.y - part.orientation.y,
        orientation.z - part.orientation.z,
    ]
    .into_iter()
    .map(|degrees| {
        let wrapped = degrees.rem_euclid(360.0);
        wrapped.min(360.0 - wrapped)
    })
    .fold(0.0_f32, f32::max);
    if distance > MOVED_STUDS || turned > MOVED_DEGREES || !distance.is_finite() {
        part.moved = true;
    }
}

fn vector(value: Option<&Value>) -> Vector3 {
    value
        .and_then(Value::as_vector3)
        .unwrap_or(Vector3::new(0.0, 0.0, 0.0))
}

/// Whether `id`, a BasePart in the Workspace, is unanchored and nothing
/// but physics is likely to move it.
fn may_watch(world: &World, id: InstanceId) -> bool {
    let Some(part) = world.get(id) else {
        return false;
    };
    if part.property("Anchored") != Some(&Value::Bool(false))
        || part.class().is_seat()
        || axcenity_core::csg::out_of_world(world, id)
    {
        return false;
    }
    // Something inside it that acts on it, or a way to interact with it.
    let acts = world.descendants_iter(id).any(|inner| {
        world.get(inner).is_some_and(|inner| {
            let class = inner.class();
            class.is_script()
                || class.is_mover()
                || class.is_joint()
                || matches!(class, ClassName::ProximityPrompt | ClassName::ClickDetector)
        })
    });
    if acts {
        return false;
    }
    // In a character, or a Tool lying in the world.
    let mut at = part.parent();
    while let Some(ancestor) = at.and_then(|ancestor| world.get(ancestor).map(|a| (ancestor, a))) {
        let (ancestor_id, ancestor) = ancestor;
        if ancestor_id == world.workspace() {
            break;
        }
        if ancestor.class() == ClassName::Tool {
            return false;
        }
        let character = ancestor.children().iter().any(|&child| {
            world.get(child).is_some_and(|child| {
                child.class() == ClassName::Humanoid || child.class().is_character_controller()
            })
        });
        if character {
            return false;
        }
        at = ancestor.parent();
    }
    true
}

/// The parts that a joint or mover holds (through its Attachments), or
/// that a weld which can break joins: physics moves them in ways one test
/// may not show.
fn held_by_constraints(world: &World) -> BTreeSet<InstanceId> {
    let mut held = BTreeSet::new();
    let solid_welds: BTreeSet<(InstanceId, InstanceId)> = axcenity_physics::assembly::welds(world)
        .into_iter()
        .collect();
    let part_of = |attachment: Option<InstanceId>| {
        let attachment = world.get(attachment?)?;
        attachment.parent()
    };
    for id in world.all_below(world.root(), |class| {
        class.is_joint() || class.is_mover() || class == ClassName::WeldConstraint
    }) {
        let Some(constraint) = world.get(id) else {
            continue;
        };
        let reference = |name: &str| constraint.property(name).and_then(Value::as_instance);
        if constraint.class() == ClassName::WeldConstraint {
            let (Some(a), Some(b)) = (reference("Part0"), reference("Part1")) else {
                continue;
            };
            if !solid_welds.contains(&(a, b)) {
                held.extend([a, b]);
            }
            continue;
        }
        held.extend(part_of(reference("Attachment0")));
        held.extend(part_of(reference("Attachment1")));
    }
    held
}
