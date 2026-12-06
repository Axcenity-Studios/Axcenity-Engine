//! Replication, the plain version (Phase 64): players' devices follow the
//! server's world.
//!
//! A joining player gets a snapshot of everything outside the server-only
//! services (ServerScriptService and ServerStorage): each service's
//! properties, and every Instance inside, parents first. After that, each
//! frame the server sends what changed since the last frame: Instances
//! made, renamed, moved, destroyed (or taken out of the game, or into a
//! server-only service), and their changed properties, attributes and tags.
//!
//! [`Replicator`] finds those changes by comparing the world with what it
//! last sent, so nothing the server does is missed, however it changed
//! (a change record would be missed by a host that took them for its
//! scripts first). These go on the reliable channel. A part's movement
//! doesn't: once a part is on a device it moves by `motion`, quantized and
//! within each player's budget (Phase 65).
//!
//! Animators' parameters and layer weights (Phase 78) aren't Instance
//! properties; each frame's update carries those that changed too, so a
//! device animates what the server's scripts asked for. FaceControls' live
//! state (expressions, overrides, layers, lip sync) goes the same way, by
//! each face's choice and rate (`face_sync`, facial animation F7b).
//!
//! With streaming on (Phase 80), `streaming` passes each player only their
//! share of an update, and what comes and goes as they move.
//!
//! A replica keeps the server's Instances at their own IDs (see
//! `World::empty_replica`), so an ID means the same Instance on every
//! computer. A player's own changes to their replica stay theirs: the
//! server only overwrites what it changes itself.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use rustc_hash::{FxHashMap, FxHashSet};

use crate::face_sync::{self, SentFaces, WireFace};

use axcenity_core::{
    AnimationTrackState, ClassName, Instance, InstanceId, LayerWeight, MOTION_PROPERTIES,
    Parameter, PlayRequest, Value, World,
};
use serde::{Deserialize, Serialize};

use crate::wire::WireValue;

/// An Instance as the server has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WireInstance {
    pub id: u64,
    pub class: String,
    pub name: String,
    pub parent: u64,
    /// The properties that differ from its class's defaults, which a
    /// replica makes it with (roadmap M7).
    pub properties: Vec<(String, WireValue)>,
    pub attributes: Vec<(String, WireValue)>,
    pub tags: Vec<String>,
}

/// What changed about an Instance a player already has.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WireChange {
    pub id: u64,
    pub name: Option<String>,
    /// Its new parent, if it moved.
    pub parent: Option<u64>,
    pub properties: Vec<(String, WireValue)>,
    /// Each changed attribute's new value, or none where it was removed.
    pub attributes: Vec<(String, Option<WireValue>)>,
    pub tags_added: Vec<String>,
    pub tags_removed: Vec<String>,
}

impl WireChange {
    fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.parent.is_none()
            && self.properties.is_empty()
            && self.attributes.is_empty()
            && self.tags_added.is_empty()
            && self.tags_removed.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Op {
    Create(WireInstance),
    Change(WireChange),
    Destroy { id: u64 },
}

/// A snapshot, or one frame's changes, in the order to apply them:
/// parents before their children, and what went away last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Update {
    pub ops: Vec<Op>,
    /// The server's clock when it was made, in seconds: a part's motion
    /// sent before it is stale.
    pub time: f64,
    /// `LevelService`'s levels, when they changed (and in a snapshot).
    pub levels: Option<LevelState>,
    /// Animators' parameters and layer weights that changed (all of them in
    /// a snapshot), applied after the Instances.
    pub animators: Vec<WireAnimator>,
    /// FaceControls' live state that changed (F7b; all of it in a
    /// snapshot), applied after the Animators.
    pub faces: Vec<WireFace>,
    /// Streaming (Phase 80): units the player no longer has (each a loose
    /// part or a Model), whose contents this update takes off their device.
    pub streamed_out: Vec<u64>,
    /// Streaming: units whose contents this update brought.
    pub streamed_in: Vec<u64>,
}

/// What changed of an Animator's live state: parameters by name, layer
/// weights as where each is heading and over how many seconds, a script's
/// latest `Play` request, and its AnimationTracks (weapons POC E8).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WireAnimator {
    pub id: u64,
    pub parameters: Vec<(String, WireParameter)>,
    pub layers: Vec<(String, f64, f64)>,
    /// A state to play (`animator:Play`) and seconds to blend into it.
    /// In a snapshot, the state playing, at once.
    pub play: Option<(String, Option<f64>)>,
    pub tracks: Vec<WireTrack>,
}

impl WireAnimator {
    fn is_empty(&self) -> bool {
        self.parameters.is_empty()
            && self.layers.is_empty()
            && self.play.is_none()
            && self.tracks.is_empty()
    }
}

/// An AnimationTrack (from `animator:LoadAnimation`) that started,
/// stopped or changed: a device makes it at the same ID and plays it as
/// the server does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WireTrack {
    pub id: u64,
    pub animation: u64,
    /// It started (again) since the last send: a device plays it from
    /// `time`.
    pub started: bool,
    pub playing: bool,
    /// Seconds into the clip on the server when sent.
    pub time: f64,
    pub speed: f64,
    /// The weight it's heading for, and seconds to get there.
    pub weight: f64,
    pub fade: f64,
    /// Whether it loops, once the server knows or a script set it.
    pub looped: Option<bool>,
}

/// An Animator parameter's value on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum WireParameter {
    Bool(bool),
    Number(f64),
    /// Only sent when it's set: a device uses up its own.
    Trigger,
}

impl WireParameter {
    fn of(parameter: Parameter) -> Option<Self> {
        match parameter {
            Parameter::Bool(value) => Some(WireParameter::Bool(value)),
            Parameter::Number(value) => Some(WireParameter::Number(value)),
            Parameter::Trigger(true) => Some(WireParameter::Trigger),
            Parameter::Trigger(false) => None,
        }
    }

    fn value(self) -> Parameter {
        match self {
            WireParameter::Bool(value) => Parameter::Bool(value),
            WireParameter::Number(value) => Parameter::Number(value),
            WireParameter::Trigger => Parameter::Trigger(true),
        }
    }
}

/// An Animator's live state as it was last sent.
#[derive(Clone, Default, PartialEq)]
struct SentAnimator {
    parameters: BTreeMap<String, Parameter>,
    /// Each layer's target weight.
    layers: BTreeMap<String, f64>,
    /// How many `Play` requests scripts had made.
    plays: u64,
    /// Its tracks by ID.
    tracks: BTreeMap<InstanceId, SentTrack>,
}

/// An AnimationTrack's playback as it was last sent: what a script
/// changes, not what moves on by itself (its time, its weight on the way).
#[derive(Clone, Copy, PartialEq)]
struct SentTrack {
    animation: InstanceId,
    /// Its start's number: a new one is a new start.
    order: u64,
    playing: bool,
    speed: f64,
    target_weight: f64,
    looped: Option<bool>,
}

impl SentTrack {
    fn of(track: &AnimationTrackState) -> Self {
        Self {
            animation: track.animation,
            order: track.order,
            playing: track.playing,
            speed: track.speed,
            target_weight: track.target_weight,
            looped: track.looped,
        }
    }

    /// Sent to a device that had `before` (none: it has never seen it).
    fn wire(&self, id: InstanceId, live: &AnimationTrackState, before: Option<&Self>) -> WireTrack {
        WireTrack {
            id: id.to_bits(),
            animation: self.animation.to_bits(),
            started: self.playing && before.is_none_or(|b| b.order != self.order || !b.playing),
            playing: self.playing,
            time: live.time,
            speed: self.speed,
            weight: self.target_weight,
            fade: live.fade,
            looped: self.looped,
        }
    }
}

/// An Animator before anything about it was sent.
static NOTHING_SENT: std::sync::LazyLock<SentAnimator> =
    std::sync::LazyLock::new(SentAnimator::default);

impl SentAnimator {
    fn of(world: &World, id: InstanceId) -> Option<Self> {
        let live = world.animator(id)?;
        Some(Self {
            parameters: live.parameters.clone(),
            layers: live
                .layer_weights
                .iter()
                .map(|(name, weight)| (name.clone(), weight.target))
                .collect(),
            plays: live.plays,
            tracks: live
                .tracks
                .iter()
                .filter_map(|&track| Some((track, SentTrack::of(world.animation_track(track)?))))
                .collect(),
        })
    }

    /// What of it to send to a device that had `before` (everything, for
    /// none). A Trigger goes when it's set, not when it's used up.
    fn changes(&self, world: &World, id: InstanceId, before: Option<&Self>) -> WireAnimator {
        let mut wire = WireAnimator {
            id: id.to_bits(),
            ..WireAnimator::default()
        };
        for (name, value) in &self.parameters {
            if before.and_then(|b| b.parameters.get(name)) != Some(value)
                && let Some(value) = WireParameter::of(*value)
            {
                wire.parameters.push((name.clone(), value));
            }
        }
        let live = world.animator(id);
        for (name, target) in &self.layers {
            if before.and_then(|b| b.layers.get(name)) != Some(target) {
                let fade = live
                    .and_then(|live| live.layer_weights.get(name))
                    .map_or(0.0, |weight| weight.fade);
                wire.layers.push((name.clone(), *target, fade));
            }
        }
        match before {
            // A snapshot: the state playing, at once.
            None => {
                wire.play = live
                    .map(|live| live.current_state.clone())
                    .filter(|state| !state.is_empty())
                    .map(|state| (state, Some(0.0)));
            }
            Some(before) if before.plays != self.plays => {
                wire.play = live
                    .and_then(|live| live.last_play.as_ref())
                    .map(|play| (play.state.clone(), play.blend));
            }
            Some(_) => {}
        }
        for (&track, now) in &self.tracks {
            let had = before.and_then(|b| b.tracks.get(&track));
            // One never played, or (in a snapshot) not playing, isn't news.
            let news = match (before, had) {
                (_, Some(had)) => had != now,
                (Some(_), None) => now.order > 0,
                (None, None) => now.playing,
            };
            if news && let Some(live) = world.animation_track(track) {
                wire.tracks.push(now.wire(track, live, had));
            }
        }
        wire
    }
}

/// The level in the Workspace and those added beside it, each with its
/// Model's network ID.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelState {
    pub current: String,
    pub added: Vec<(String, u64)>,
}

impl Update {
    /// Its size on the wire as a snapshot message, in bytes (for
    /// benchmarks: it encodes a copy).
    pub fn encoded_len(&self) -> usize {
        crate::Message::Snapshot {
            you: 0,
            update: self.clone(),
        }
        .to_bytes()
        .len()
    }

    /// This update as one or more updates in order, each holding Instance
    /// changes of at most about `max_bytes` on the wire (an op bigger than
    /// that goes alone), so a burst of changes goes out in parts that fit a
    /// channel (engineering audit EA07-14). Applying the parts in order is
    /// applying this: the Animators, faces, levels and streaming notes,
    /// which come after the Instances, go with the last part. A property
    /// naming an Instance a later part brings is kept by its ID until that
    /// Instance arrives. One part when it all fits.
    pub fn split(self, max_bytes: usize) -> Vec<Update> {
        let Update {
            ops,
            time,
            levels,
            animators,
            faces,
            streamed_out,
            streamed_in,
        } = self;
        let mut parts = vec![Vec::new()];
        let mut bytes = 0;
        for op in ops {
            let size = postcard::to_stdvec(&op).map_or(0, |encoded| encoded.len());
            let current = parts.last_mut().expect("never empty");
            if !current.is_empty() && bytes + size > max_bytes {
                parts.push(Vec::new());
                bytes = 0;
            }
            bytes += size;
            parts.last_mut().expect("never empty").push(op);
        }
        let mut updates: Vec<Update> = parts
            .into_iter()
            .map(|ops| Update {
                ops,
                time,
                ..Update::default()
            })
            .collect();
        let last = updates.last_mut().expect("never empty");
        last.levels = levels;
        last.animators = animators;
        last.faces = faces;
        last.streamed_out = streamed_out;
        last.streamed_in = streamed_in;
        updates
    }

    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
            && self.levels.is_none()
            && self.animators.is_empty()
            && self.faces.is_empty()
            && self.streamed_out.is_empty()
            && self.streamed_in.is_empty()
    }
}

/// An Instance as it was last sent.
struct Sent {
    /// The Instance's [`revision_without_motion`] when this was made: the
    /// same number means nothing below has changed, however the part moved.
    ///
    /// [`revision_without_motion`]: Instance::revision_without_motion
    revision: u64,
    name: String,
    parent: Option<InstanceId>,
    /// In the Instance's own order (by name), which never changes: its
    /// class decides which properties it has.
    properties: Vec<(&'static str, Value)>,
    attributes: BTreeMap<String, Value>,
    tags: Vec<String>,
}

/// The properties updates carry of `instance`: a part's motion goes on its
/// own.
fn sent_properties(instance: &Instance) -> impl Iterator<Item = (&'static str, &Value)> {
    let part = instance.class().is_base_part();
    instance
        .properties()
        .filter(move |(name, _)| !(part && MOTION_PROPERTIES.contains(name)))
}

impl Sent {
    fn of(instance: &Instance) -> Sent {
        Sent {
            revision: instance.revision_without_motion(),
            name: instance.name().to_owned(),
            parent: instance.parent(),
            properties: sent_properties(instance)
                .map(|(name, value)| (name, value.clone()))
                .collect(),
            attributes: instance.attributes().clone(),
            tags: instance.tags().to_vec(),
        }
    }

    /// Brings this up to `instance` and says what changed: only what
    /// differs is copied.
    fn update(&mut self, id: InstanceId, instance: &Instance) -> WireChange {
        let mut change = WireChange {
            id: id.to_bits(),
            ..WireChange::default()
        };
        self.revision = instance.revision_without_motion();
        if self.name != instance.name() {
            self.name = instance.name().to_owned();
            change.name = Some(self.name.clone());
        }
        if self.parent != instance.parent() {
            self.parent = instance.parent();
            change.parent = self.parent.map(InstanceId::to_bits);
        }
        // A Material or a MovementPreset that changed writes others where
        // it's applied, so what it writes goes too, even where it ended as
        // it was (a preset's value tuned back).
        let rewritten: Vec<&str> = self
            .properties
            .iter()
            .filter(|(name, was)| {
                axcenity_core::writes_others(name) && instance.property(name) != Some(was)
            })
            .flat_map(|(name, _)| axcenity_core::may_write(name).iter().copied())
            .collect();
        // Both lists are in the same order, with the same names.
        let mut now = sent_properties(instance);
        for (name, was) in &mut self.properties {
            let Some((now_name, value)) = now.next() else {
                break;
            };
            debug_assert_eq!(*name, now_name, "an Instance's properties never change");
            if was != value || rewritten.contains(name) {
                was.clone_from(value);
                change
                    .properties
                    .push(((*name).to_owned(), WireValue::from_value(value)));
            }
        }
        let attributes = instance.attributes();
        if &self.attributes != attributes {
            for (name, value) in attributes {
                if self.attributes.get(name) != Some(value) {
                    change
                        .attributes
                        .push((name.clone(), Some(WireValue::from_value(value))));
                }
            }
            for name in self.attributes.keys() {
                if !attributes.contains_key(name) {
                    change.attributes.push((name.clone(), None));
                }
            }
            self.attributes.clone_from(attributes);
        }
        let tags = instance.tags();
        if self.tags != tags {
            change.tags_added = tags
                .iter()
                .filter(|tag| !self.tags.contains(tag))
                .cloned()
                .collect();
            change.tags_removed = self
                .tags
                .iter()
                .filter(|tag| !tags.contains(tag))
                .cloned()
                .collect();
            self.tags = tags.to_vec();
        }
        change
    }
}

/// The services players get, in the order they're sent: every service of
/// `game` but the server-only ones, each with what's inside (StarterPlayer
/// holds StarterPlayerScripts).
fn replicated_services(world: &World) -> Vec<InstanceId> {
    let server_only = world.server_only_services();
    let mut services = vec![world.root()];
    if let Some(game) = world.get(world.root()) {
        services.extend(
            game.children()
                .iter()
                .copied()
                .filter(|id| !server_only.contains(id)),
        );
    }
    services.push(world.starter_player_scripts());
    services
}

/// Every Instance players get, parents first, with the services.
fn replicated(world: &World) -> (Vec<InstanceId>, Vec<InstanceId>) {
    let services = replicated_services(world);
    let mut inside = Vec::new();
    for &service in &services {
        if service == world.root() {
            continue;
        }
        let children = world.get(service).map(|s| s.children().to_vec());
        for child in children.unwrap_or_default() {
            let is_service = world
                .get(child)
                .is_some_and(|instance| instance.class().is_service());
            if is_service {
                continue;
            }
            inside.push(child);
            // A data layer goes to players, what a switched-off one has
            // set aside doesn't (roadmap R16.4).
            if service == world.data_layer_service() {
                continue;
            }
            // Each device makes what SplineMeshes and SplineScatters make
            // itself (Phase 74).
            inside.extend(
                world
                    .descendants_iter(child)
                    .filter(|&id| !axcenity_core::spline::is_generated(world, id)),
            );
        }
    }
    (services, inside)
}

/// The BaseParts players get, which move by `motion`.
pub fn replicated_parts(world: &World) -> Vec<InstanceId> {
    let (_, inside) = replicated(world);
    inside
        .into_iter()
        .filter(|&id| world.get(id).is_some_and(|i| i.class().is_base_part()))
        .collect()
}

fn properties(instance: &Instance) -> Vec<(String, WireValue)> {
    instance
        .properties()
        .map(|(name, value)| (name.to_owned(), WireValue::from_value(value)))
        .collect()
}

thread_local! {
    /// Each class's default properties, in name order, as a new Instance
    /// has them.
    static DEFAULTS: RefCell<HashMap<ClassName, Vec<(&'static str, Value)>>> =
        RefCell::new(HashMap::new());
}

/// What `instance` has that a new Instance of its class doesn't. A replica
/// makes each Instance with its class's defaults, so a Create carries only
/// the rest (roadmap M7): a part has about 40 properties and changes a
/// handful. With a Material that isn't the default go Metalness and
/// Roughness, since setting the Material resets them, and with a
/// MovementPreset that isn't, every value it writes (the replica sets
/// these first, [`axcenity_core::writes_others`]).
fn changed_properties(instance: &Instance) -> Vec<(String, WireValue)> {
    let class = instance.class();
    DEFAULTS.with_borrow_mut(|defaults| {
        let defaults = defaults.entry(class).or_insert_with(|| {
            let mut defaults = class.default_properties();
            defaults.sort_unstable_by_key(|(name, _)| *name);
            defaults
        });
        let rewritten: Vec<&str> = defaults
            .iter()
            .filter(|(name, default)| {
                axcenity_core::writes_others(name)
                    && instance
                        .property(name)
                        .is_some_and(|value| value != default)
            })
            .flat_map(|(name, _)| axcenity_core::may_write(name).iter().copied())
            .collect();
        let mut defaults = defaults.iter();
        instance
            .properties()
            .filter(|(name, value)| {
                if rewritten.contains(name) {
                    return true;
                }
                // Both are in name order with the same names; look the name
                // up if they ever aren't.
                match defaults.next() {
                    Some((default_name, default)) if default_name == name => default != *value,
                    _ => true,
                }
            })
            .map(|(name, value)| (name.to_owned(), WireValue::from_value(value)))
            .collect()
    })
}

/// `properties` with those that write others when set (a Material, a
/// MovementPreset) first, so the values sent for what they write win.
fn first_what_writes_others(
    properties: &[(String, WireValue)],
) -> impl Iterator<Item = &(String, WireValue)> {
    let (first, rest): (Vec<_>, Vec<_>) = properties
        .iter()
        .partition(|(name, _)| axcenity_core::writes_others(name));
    first.into_iter().chain(rest)
}

pub(crate) fn create(world: &World, id: InstanceId) -> Option<Op> {
    let instance = world.get(id)?;
    Some(Op::Create(WireInstance {
        id: id.to_bits(),
        class: instance.class().as_str().to_owned(),
        name: instance.name().to_owned(),
        parent: instance.parent()?.to_bits(),
        properties: changed_properties(instance),
        attributes: instance
            .attributes()
            .iter()
            .map(|(name, value)| (name.clone(), WireValue::from_value(value)))
            .collect(),
        tags: instance.tags().to_vec(),
    }))
}

/// The server's side of replication: what each Instance was when it was
/// last sent.
#[derive(Default)]
pub struct Replicator {
    sent: FxHashMap<InstanceId, Sent>,
    animators: BTreeMap<InstanceId, SentAnimator>,
    /// What's sent, as `replicated` lists it, for the tree as it was at
    /// `structure` (the tree rarely changes, and walking it is most of the
    /// cost in a big world).
    services: Vec<InstanceId>,
    inside: Vec<InstanceId>,
    /// Each of `services` and `inside` by its place among them: the order
    /// an update's changes go in.
    places: FxHashMap<InstanceId, u32>,
    animator_ids: Vec<InstanceId>,
    face_ids: Vec<InstanceId>,
    faces: SentFaces,
    structure: Option<u64>,
    /// The World (its identity) and its `revision_version` at the last
    /// frame: while the tree stays the same, a frame looks at only the
    /// Instances revised since (performance PI-12).
    read: Option<(u64, u64)>,
    /// Look at every Instance each frame, as before the revision log, so a
    /// test can compare the two.
    #[cfg(test)]
    pub(crate) look_at_everything: bool,
    /// How many frames looked at only the revised Instances.
    #[cfg(test)]
    pub(crate) revised_frames: usize,
}

/// A frame looks at every Instance instead of the revised ones when more
/// than one in this many were revised (as `motion.rs`).
const REVISED_SHARE: usize = 8;

/// The Animators players get that have live state.
fn animators(world: &World, inside: &[InstanceId]) -> Vec<(InstanceId, SentAnimator)> {
    inside
        .iter()
        .filter(|&&id| {
            world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::Animator)
        })
        .filter_map(|&id| Some((id, SentAnimator::of(world, id)?)))
        .collect()
}

impl Replicator {
    /// Everything players get, for one who just joined. Call it after
    /// [`frame`](Self::frame), so it matches what the others have.
    pub fn snapshot(&self, world: &World) -> Update {
        self.snapshot_of(world, |_| true)
    }

    /// The BaseParts players get, as of the last [`frame`](Self::frame).
    pub fn parts(&self, world: &World) -> Vec<InstanceId> {
        self.inside
            .iter()
            .copied()
            .filter(|&id| world.get(id).is_some_and(|i| i.class().is_base_part()))
            .collect()
    }

    /// A snapshot with only the Instances `keep` says (streaming: what
    /// the player starts with).
    pub fn snapshot_of(&self, world: &World, keep: impl Fn(InstanceId) -> bool) -> Update {
        let (services, inside) = replicated(world);
        let mut ops = Vec::new();
        for service in services {
            if let Some(instance) = world.get(service) {
                ops.push(Op::Change(WireChange {
                    id: service.to_bits(),
                    properties: properties(instance),
                    ..WireChange::default()
                }));
            }
        }
        ops.extend(
            inside
                .iter()
                .filter(|&&id| keep(id))
                .filter_map(|&id| create(world, id)),
        );
        let animators = animators(world, &inside)
            .into_iter()
            .filter(|(id, _)| keep(*id))
            .map(|(id, now)| now.changes(world, id, None))
            .filter(|wire| !wire.is_empty())
            .collect();
        let faces: Vec<InstanceId> = face_sync::face_ids(world, &inside)
            .into_iter()
            .filter(|&id| keep(id))
            .collect();
        Update {
            ops,
            animators,
            faces: face_sync::snapshot(world, &faces),
            ..Update::default()
        }
    }

    /// What changed since the last call, for the players who have the
    /// world as it was then, with every face change in it.
    pub fn frame(&mut self, world: &World) -> Update {
        self.frame_at(world, None)
    }

    /// [`frame`](Self::frame) at the server's clock `clock` in seconds:
    /// a face's changes wait for its ReplicationRate.
    pub fn frame_at(&mut self, world: &World, clock: Option<f64>) -> Update {
        profiling::scope!("Replicator::frame");
        let structure = Some(world.structure_version());
        let tree_changed = self.structure != structure;
        // What was sent before the tree changed.
        let mut before: Option<(Vec<InstanceId>, Vec<InstanceId>)> = None;
        if tree_changed {
            self.structure = structure;
            let (services, inside) = replicated(world);
            self.animator_ids = inside
                .iter()
                .copied()
                .filter(|&id| {
                    world
                        .get(id)
                        .is_some_and(|i| i.class() == ClassName::Animator)
                })
                .collect();
            self.face_ids = face_sync::face_ids(world, &inside);
            self.places = services
                .iter()
                .chain(&inside)
                .enumerate()
                .map(|(place, &id)| (id, u32::try_from(place).unwrap_or(u32::MAX)))
                .collect();
            before = Some((
                std::mem::replace(&mut self.services, services),
                std::mem::replace(&mut self.inside, inside),
            ));
        }
        let mut wire_animators = Vec::new();
        let now_animators: Vec<(InstanceId, SentAnimator)> = self
            .animator_ids
            .iter()
            .filter_map(|&id| Some((id, SentAnimator::of(world, id)?)))
            .collect();
        for (id, now) in &now_animators {
            // One new since the last frame is news from nothing, not a
            // snapshot (which sends the state playing).
            let before = self.animators.get(id);
            let wire = now.changes(world, *id, Some(before.unwrap_or(&NOTHING_SENT)));
            if !wire.is_empty() {
                wire_animators.push(wire);
            }
        }
        self.animators = now_animators.into_iter().collect();
        let read = self
            .read
            .replace((world.identity(), world.revision_version()));
        let mut ops = Vec::new();
        match (self.revised(world, read), before) {
            (Some(revised), None) => {
                #[cfg(test)]
                {
                    self.revised_frames += 1;
                }
                self.changes_of(world, revised, &[], &mut ops);
            }
            (Some(revised), Some((services, inside))) => {
                #[cfg(test)]
                {
                    self.revised_frames += 1;
                }
                // What came: what's sent now that wasn't before.
                let had: FxHashSet<InstanceId> = services.iter().chain(&inside).copied().collect();
                let came: Vec<InstanceId> = self
                    .services
                    .iter()
                    .chain(&self.inside)
                    .copied()
                    .filter(|id| !had.contains(id))
                    .collect();
                self.changes_of(world, revised, &came, &mut ops);
                // What went: what was sent that isn't now.
                let mut gone: Vec<InstanceId> = had
                    .into_iter()
                    .filter(|id| !self.places.contains_key(id))
                    .collect();
                self.destroy(gone.as_mut_slice(), &mut ops);
            }
            (None, before) => self.compare_everything(world, before.is_some(), &mut ops),
        }
        Update {
            ops,
            animators: wire_animators,
            faces: self.faces.frame(world, &self.face_ids, clock),
            ..Update::default()
        }
    }

    /// The Instances revised since the last frame, if the revision log
    /// still has them all for this World and they're few enough to be
    /// worth it; otherwise `None`, and the frame looks at everything.
    fn revised(&self, world: &World, read: Option<(u64, u64)>) -> Option<Vec<InstanceId>> {
        #[cfg(test)]
        if self.look_at_everything {
            return None;
        }
        let (identity, version) = read?;
        if identity != world.identity() {
            return None;
        }
        let revised = world.revised_since(version)?;
        if revised.len() > self.sent.len() / REVISED_SHARE {
            return None;
        }
        Some(revised.collect())
    }

    /// The changes of the `revised` Instances and the creates of those
    /// that `came` since the last frame, in the order a look at every
    /// Instance would find them, so an update is the same either way. An
    /// ID neither sent before nor sent now isn't sent (a server-only
    /// Instance) or is gone.
    fn changes_of(
        &mut self,
        world: &World,
        revised: Vec<InstanceId>,
        came: &[InstanceId],
        ops: &mut Vec<Op>,
    ) {
        // Each by its place, a create before a change.
        let mut todo: Vec<(u32, bool, InstanceId)> = revised
            .into_iter()
            .filter_map(|id| {
                let place = *self.places.get(&id)?;
                let before = self.sent.get(&id)?;
                let instance = world.get(id)?;
                (before.revision != instance.revision_without_motion()).then_some((place, true, id))
            })
            .collect();
        todo.extend(
            came.iter()
                .filter_map(|&id| Some((*self.places.get(&id)?, false, id))),
        );
        todo.sort_unstable();
        todo.dedup();
        for (_, changed, id) in todo {
            let Some(instance) = world.get(id) else {
                continue;
            };
            if changed {
                if let Some(before) = self.sent.get_mut(&id) {
                    let change = before.update(id, instance);
                    if !change.is_empty() {
                        ops.push(Op::Change(change));
                    }
                }
            } else {
                self.came(world, id, instance, ops);
            }
        }
    }

    /// Sends `id`, which is new to players: what's sent of it from now on.
    fn came(&mut self, world: &World, id: InstanceId, instance: &Instance, ops: &mut Vec<Op>) {
        // A service is always there: only its properties.
        if !instance.class().is_service()
            && let Some(op) = create(world, id)
        {
            ops.push(op);
        }
        self.sent.insert(id, Sent::of(instance));
    }

    /// Destroys `gone` on players' devices, in ID order.
    fn destroy(&mut self, gone: &mut [InstanceId], ops: &mut Vec<Op>) {
        gone.sort_unstable();
        for &id in gone.iter() {
            self.sent.remove(&id);
            ops.push(Op::Destroy { id: id.to_bits() });
        }
    }

    /// Compares every Instance sent with what was sent of it, and after
    /// the tree changed (`tree_changed`) destroys what's gone.
    fn compare_everything(&mut self, world: &World, tree_changed: bool, ops: &mut Vec<Op>) {
        let mut seen = FxHashSet::default();
        if tree_changed {
            seen.reserve(self.services.len() + self.inside.len());
        }
        let ids = std::mem::take(&mut self.services);
        let inside = std::mem::take(&mut self.inside);
        for &id in ids.iter().chain(&inside) {
            if tree_changed {
                seen.insert(id);
            }
            let Some(instance) = world.get(id) else {
                continue;
            };
            match self.sent.get_mut(&id) {
                // Nothing but its motion changed: comparing would find
                // nothing.
                Some(before) if before.revision == instance.revision_without_motion() => {}
                Some(before) => {
                    let change = before.update(id, instance);
                    if !change.is_empty() {
                        ops.push(Op::Change(change));
                    }
                }
                None => self.came(world, id, instance, ops),
            }
        }
        self.services = ids;
        self.inside = inside;
        if tree_changed {
            let mut gone: Vec<InstanceId> = self
                .sent
                .keys()
                .copied()
                .filter(|id| !seen.contains(id))
                .collect();
            self.destroy(&mut gone, ops);
        }
    }
}

/// What applying an update did that scripts hear about.
#[derive(Debug, Default, PartialEq)]
pub struct Applied {
    /// Players that arrived, for `PlayerAdded`.
    pub players_added: Vec<InstanceId>,
    /// Players the server removed, still in the replica, so
    /// `PlayerRemoving` can fire before they go.
    pub players_leaving: Vec<InstanceId>,
    /// Parts given their exact place (made, or settled), so motion sent
    /// before it is stale.
    pub placed: Vec<InstanceId>,
    /// Streaming (Phase 80): what was taken off this device, each Instance
    /// (and the Models that stay, now empty), for `StreamingState`.
    pub streamed_out: Vec<InstanceId>,
    /// Streaming: the Models and parts that arrived, for `StreamedIn`.
    pub streamed_in: Vec<InstanceId>,
}

/// Plays the server's AnimationTrack `wire` on `animator` as the server
/// does, making it (at the server's ID) the first time.
fn apply_track(world: &mut World, animator: InstanceId, wire: &WireTrack) {
    let id = InstanceId::from_bits(wire.id);
    if world.animation_track(id).is_none()
        && world
            .load_animation_at(id, animator, InstanceId::from_bits(wire.animation))
            .is_none()
    {
        return;
    }
    let order = if wire.started {
        world.animator_mut(animator).map(|live| live.start_order())
    } else {
        None
    };
    let Some(track) = world.animation_track_mut(id) else {
        return;
    };
    track.speed = wire.speed;
    if wire.looped.is_some() {
        track.looped = wire.looped;
    }
    if let Some(order) = order {
        track.playing = true;
        track.stopping = false;
        track.time = wire.time;
        track.order = order;
    } else if !wire.playing && wire.weight > 0.0 {
        // It reached the end of a clip that doesn't loop: the device's copy
        // ends there by itself, its last frame shown.
        return;
    } else if !wire.playing && track.playing {
        // A script stopped it: it fades out.
        track.playing = false;
        track.stopping = true;
    }
    if track.target_weight != wire.weight || order.is_some() {
        track.target_weight = wire.weight;
        track.fade = wire.fade;
        if wire.fade <= 0.0 {
            track.weight = wire.weight;
        }
    }
}

/// Applies `update` to a replica. Instance properties are set last, so
/// one may name an Instance that came later in the update.
pub fn apply(world: &mut World, update: &Update) -> Applied {
    let mut applied = Applied::default();
    let mut references = Vec::new();
    let mut set = |world: &mut World, id: InstanceId, name: &str, value: &WireValue| {
        let Some(value) = value.to_value() else {
            return;
        };
        if matches!(value, Value::Instance(_)) {
            references.push((id, name.to_owned(), value));
        } else {
            let _ = world.set_property(id, name, value);
        }
    };
    for op in &update.ops {
        match op {
            Op::Create(instance) => {
                let id = InstanceId::from_bits(instance.id);
                let Some(class) = ClassName::from_name(&instance.class) else {
                    continue;
                };
                if world.contains(id) || world.create_at(id, class).is_err() {
                    continue;
                }
                let _ = world.set_name(id, instance.name.clone());
                for (name, value) in first_what_writes_others(&instance.properties) {
                    set(world, id, name, value);
                }
                for (name, value) in &instance.attributes {
                    if let Some(value) = value.to_value() {
                        let _ = world.set_attribute(id, name, Some(value));
                    }
                }
                for tag in &instance.tags {
                    let _ = world.add_tag(id, tag);
                }
                let parent = InstanceId::from_bits(instance.parent);
                let _ = world.set_parent(id, Some(parent));
                if class.is_base_part() {
                    applied.placed.push(id);
                }
                if class == ClassName::Player && parent == world.players() {
                    applied.players_added.push(id);
                }
            }
            Op::Change(change) => {
                let id = InstanceId::from_bits(change.id);
                if !world.contains(id) {
                    continue;
                }
                if let Some(name) = &change.name {
                    let _ = world.set_name(id, name.clone());
                }
                for (name, value) in first_what_writes_others(&change.properties) {
                    set(world, id, name, value);
                }
                if change.properties.iter().any(|(name, _)| name == "Position") {
                    applied.placed.push(id);
                }
                for (name, value) in &change.attributes {
                    let value = value.as_ref().and_then(WireValue::to_value);
                    let _ = world.set_attribute(id, name, value);
                }
                for tag in &change.tags_added {
                    let _ = world.add_tag(id, tag);
                }
                for tag in &change.tags_removed {
                    let _ = world.remove_tag(id, tag);
                }
                if let Some(parent) = change.parent {
                    let _ = world.set_parent(id, Some(InstanceId::from_bits(parent)));
                }
            }
            Op::Destroy { id } => {
                let id = InstanceId::from_bits(*id);
                let is_player = world
                    .get(id)
                    .is_some_and(|instance| instance.class() == ClassName::Player);
                if is_player {
                    applied.players_leaving.push(id);
                } else if world.contains(id) {
                    let _ = world.destroy(id);
                }
            }
        }
    }
    for (id, name, value) in references {
        let _ = world.set_property(id, &name, value);
    }
    for &root in &update.streamed_out {
        let root = InstanceId::from_bits(root);
        let Some(instance) = world.get(root) else {
            continue;
        };
        applied.streamed_out.push(root);
        let removed: Vec<InstanceId> = if instance.class().is_base_part() {
            vec![root]
        } else {
            instance.children().to_vec()
        };
        for id in removed {
            applied.streamed_out.extend(world.descendants_iter(id));
            if id != root {
                applied.streamed_out.push(id);
            }
            let _ = world.destroy(id);
        }
    }
    for &root in &update.streamed_in {
        let root = InstanceId::from_bits(root);
        if world.contains(root) {
            applied.streamed_in.push(root);
            applied.streamed_in.extend(world.descendants_iter(root));
        }
    }
    for wire in &update.animators {
        let Some(live) = world.animator_mut(InstanceId::from_bits(wire.id)) else {
            continue;
        };
        for (name, value) in &wire.parameters {
            live.parameters.insert(name.clone(), value.value());
        }
        for (name, target, fade) in &wire.layers {
            live.layer_weights
                .entry(name.clone())
                .or_insert_with(|| LayerWeight::new(*target))
                .set(*target, *fade);
        }
        if let Some((state, blend)) = &wire.play {
            live.play = Some(PlayRequest {
                state: state.clone(),
                blend: *blend,
            });
        }
        let animator = InstanceId::from_bits(wire.id);
        for track in &wire.tracks {
            apply_track(world, animator, track);
        }
    }
    for wire in &update.faces {
        face_sync::apply(world, wire);
    }
    applied
}
