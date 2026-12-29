//! A state machine file made ready to run, and the [`Machine`] that runs it.

use std::collections::BTreeMap;
use std::sync::Arc;

use axcenity_assets::{Pose, Rig};
use axcenity_core::Parameter;

use crate::animators::LoadedClip;
use crate::blend_space::blend_space_weights;
use crate::clip::{Clip, RootMotion};
use crate::files::{
    ANY_STATE, BlendMode, Condition, LayerMode, Motion, MotionMatching, MoveBy, ParameterDef,
    StateMachineFile, Test, blend_weights, with_returns,
};
use crate::inertialize::{Offsets, VELOCITY_STEP, half_life};
use crate::motion_db::MotionDatabase;
use crate::motion_match::{Desired, Matcher};
use crate::property_clip::EvaluatedProperty;

/// An animator's parameters, by name.
pub type Parameters = BTreeMap<String, Parameter>;

/// A state machine with its clips made ready (bound to a rig, if it has one).
#[derive(Debug)]
pub struct Compiled {
    pub file: StateMachineFile,
    states: Vec<CompiledState>,
    transitions: Vec<CompiledTransition>,
    start: usize,
    layers: Vec<CompiledLayer>,
}

/// A layer over the base layer (Phase 78), made ready: its own states, as
/// a state machine of their own, and its mask by bone.
#[derive(Debug)]
pub struct CompiledLayer {
    pub name: String,
    /// Its weight when the game starts, from 0 to 1.
    pub weight: f64,
    pub mode: LayerMode,
    /// Whether it may move each bone of the rig; empty is every bone.
    pub mask: Vec<bool>,
    pub machine: Compiled,
}

impl CompiledLayer {
    /// How much its mask lets it move `bone`: 1 or 0.
    pub fn masks(&self, bone: usize) -> f32 {
        if self.mask.is_empty() || self.mask.get(bone).copied().unwrap_or(false) {
            1.0
        } else {
            0.0
        }
    }

    /// Mixes the layer's pose `over` (covering each bone by `cover`, from
    /// [`Machine::layer_pose`]) into the pose of the layers `under` it, by
    /// `weight`, on the bones its mask picks. Override moves each bone
    /// toward the layer's; Additive adds how far the layer's pose moves the
    /// bone from the rig's rest pose.
    pub fn mix(&self, under: &mut Pose, over: &Pose, cover: &[f32], weight: f32, rig: &Rig) {
        let weight = if weight.is_finite() {
            weight.clamp(0.0, 1.0)
        } else {
            0.0
        };
        for (bone, (under, over)) in under.iter_mut().zip(over).enumerate() {
            let amount = weight * cover.get(bone).copied().unwrap_or(0.0) * self.masks(bone);
            if amount <= 0.0 {
                continue;
            }
            match self.mode {
                LayerMode::Override => *under = under.lerp(over, amount),
                LayerMode::Additive => {
                    let Some(rest) = rig.bones.get(bone).map(|b| b.rest) else {
                        continue;
                    };
                    let turn = rest.rotation.inverse() * over.rotation;
                    let stretch = glam::Vec3::select(
                        rest.scale.abs().cmpgt(glam::Vec3::splat(1e-6)),
                        over.scale / rest.scale,
                        glam::Vec3::ONE,
                    );
                    under.translation += (over.translation - rest.translation) * amount;
                    under.rotation =
                        (under.rotation * glam::Quat::IDENTITY.slerp(turn, amount)).normalize();
                    under.scale *= glam::Vec3::ONE.lerp(stretch, amount);
                }
            }
        }
    }
}

#[derive(Debug)]
struct CompiledState {
    name: String,
    speed: f64,
    motion: CompiledMotion,
}

/// What a state plays, with its clips bound. A clip that's `None` has no
/// path or couldn't be loaded.
#[derive(Debug)]
enum CompiledMotion {
    /// Boxed, as a clip is much bigger than a blend tree's list.
    Clip(Option<Box<Clip>>),
    Tree {
        parameter: String,
        /// Each child's threshold and clip.
        children: Vec<(f64, Option<Clip>)>,
        /// Each child's speed (above 0), in the same order.
        rates: Vec<f64>,
    },
    Space {
        parameters: [String; 2],
        /// Each child's point and clip.
        children: Vec<([f64; 2], Option<Clip>)>,
    },
    /// A Motion Matching state (MM4); `db` is `None` until its Motion Set
    /// is bound ([`Compiled::bind_motion_sets`]), or if it couldn't be.
    Matching {
        settings: MotionMatching,
        db: Option<Arc<MotionDatabase>>,
    },
}

/// A Number parameter's value, 0 if it isn't one.
fn number(parameters: &Parameters, name: &str) -> f64 {
    match parameters.get(name) {
        Some(Parameter::Number(value)) => *value,
        _ => 0.0,
    }
}

/// The clips with a share above 0, their shares made to add up to 1 again
/// (a clip that didn't load gives its share to the others).
fn shared<'a>(children: impl Iterator<Item = (&'a Option<Clip>, f64)>) -> Vec<(&'a Clip, f64)> {
    let playing: Vec<(&Clip, f64)> = children
        .filter(|(_, weight)| *weight > 0.0)
        .filter_map(|(clip, weight)| Some((clip.as_ref()?, weight)))
        .collect();
    let total: f64 = playing.iter().map(|(_, weight)| weight).sum();
    playing
        .into_iter()
        .map(|(clip, weight)| (clip, weight / total.max(1e-12)))
        .collect()
}

impl CompiledState {
    /// The clips playing now, each with its share (adding up to 1), by
    /// `parameters` for a blend tree. Empty for a state with nothing to
    /// play: it holds the rest pose.
    fn playing(&self, parameters: &Parameters) -> Vec<(&Clip, f64)> {
        match &self.motion {
            CompiledMotion::Clip(Some(clip)) => vec![(&**clip, 1.0)],
            CompiledMotion::Clip(None) => Vec::new(),
            CompiledMotion::Tree { children, .. } => {
                let weights = self.weights(parameters).unwrap_or_default();
                shared(children.iter().map(|(_, clip)| clip).zip(weights))
            }
            CompiledMotion::Space { children, .. } => {
                let weights = self.weights(parameters).unwrap_or_default();
                shared(children.iter().map(|(_, clip)| clip).zip(weights))
            }
            // Its frames come from its Machine's matcher.
            CompiledMotion::Matching { .. } => Vec::new(),
        }
    }

    /// Each child's share by `parameters`, in the file's order, before
    /// shares of clips that didn't load move to the others. `None` for a
    /// single clip.
    fn weights(&self, parameters: &Parameters) -> Option<Vec<f64>> {
        match &self.motion {
            CompiledMotion::Clip(_) | CompiledMotion::Matching { .. } => None,
            CompiledMotion::Tree {
                parameter,
                children,
                ..
            } => {
                let thresholds: Vec<f64> = children.iter().map(|(t, _)| *t).collect();
                Some(blend_weights(&thresholds, number(parameters, parameter)))
            }
            CompiledMotion::Space {
                parameters: [x, y],
                children,
            } => {
                let points: Vec<[f64; 2]> = children.iter().map(|(p, _)| *p).collect();
                let value = [number(parameters, x), number(parameters, y)];
                Some(blend_space_weights(&points, value))
            }
        }
    }
}

impl CompiledState {
    /// How long one pass of its motion is now, in seconds, before the
    /// state's speed: its clips' lengths by their shares, each over its
    /// blend tree speed. 1 with nothing to play.
    fn length(&self, parameters: &Parameters) -> f64 {
        let playing: Vec<(f64, f64)> = match &self.motion {
            CompiledMotion::Tree {
                children, rates, ..
            } => {
                let weights = self.weights(parameters).unwrap_or_default();
                children
                    .iter()
                    .zip(rates)
                    .zip(weights)
                    .filter(|(_, weight)| *weight > 0.0)
                    .filter_map(|(((_, clip), rate), weight)| {
                        Some((clip.as_ref()?.duration() / rate, weight))
                    })
                    .collect()
            }
            _ => self
                .playing(parameters)
                .into_iter()
                .map(|(clip, weight)| (clip.duration(), weight))
                .collect(),
        };
        let total: f64 = playing.iter().map(|(_, weight)| weight).sum();
        if playing.is_empty() || total <= 0.0 {
            return 1.0;
        }
        playing
            .iter()
            .map(|(length, weight)| length * weight)
            .sum::<f64>()
            / total
    }
}

/// A transition with its states found.
#[derive(Clone, Debug)]
struct CompiledTransition {
    /// Its place in the file's list, which breaks ties of priority.
    index: usize,
    /// `None` for Any State.
    from: Option<usize>,
    to: usize,
    conditions: Vec<Condition>,
    blend: f64,
    mode: BlendMode,
    exit_time: Option<f64>,
    interruptible: bool,
    priority: i32,
}

impl Compiled {
    /// Makes every state's clips ready, bound to `rig` if there is one.
    /// `load_clip` reads a clip file and the takes of the model file it's
    /// linked to (`None` if it isn't). A clip that can't be loaded
    /// leaves its state (or its part of a blend tree) still, and its reason
    /// (and any transition that can't work) is in the returned list.
    pub fn new(
        file: StateMachineFile,
        rig: Option<&Rig>,
        mut load_clip: impl FnMut(&str) -> Result<LoadedClip, String>,
    ) -> (Self, Vec<String>) {
        Self::compile(file, rig, &mut load_clip)
    }

    /// [`new`](Self::new) through a `dyn` loader, so each layer compiles
    /// with the same one (a generic loader would recurse in its type).
    fn compile(
        file: StateMachineFile,
        rig: Option<&Rig>,
        load_clip: &mut dyn FnMut(&str) -> Result<LoadedClip, String>,
    ) -> (Self, Vec<String>) {
        let mut problems = Vec::new();
        let mut bind = |state: &str, path: &str, problems: &mut Vec<String>| {
            if path.is_empty() {
                return None;
            }
            match load_clip(path).and_then(|loaded| loaded.bind(rig)) {
                Ok(clip) => Some(clip),
                Err(problem) => {
                    problems.push(format!(
                        "the state `{state}` can't play `{path}`: {problem}"
                    ));
                    None
                }
            }
        };
        let states: Vec<CompiledState> = file
            .states
            .iter()
            .map(|state| {
                let motion = match &state.motion {
                    Motion::Clip(path) => {
                        CompiledMotion::Clip(bind(&state.name, path, &mut problems).map(Box::new))
                    }
                    Motion::BlendTree(tree) => {
                        if !is_number(&file.parameters, &tree.parameter) {
                            problems.push(format!(
                                "the blend tree of `{}` needs a Number parameter, and `{}` isn't one",
                                state.name, tree.parameter
                            ));
                        }
                        CompiledMotion::Tree {
                            parameter: tree.parameter.clone(),
                            children: tree
                                .children
                                .iter()
                                .map(|child| {
                                    let threshold =
                                        if child.threshold.is_finite() { child.threshold } else { 0.0 };
                                    (threshold, bind(&state.name, &child.clip, &mut problems))
                                })
                                .collect(),
                            rates: tree
                                .children
                                .iter()
                                .map(|child| {
                                    if child.speed.is_finite() && child.speed > 0.0 {
                                        child.speed.max(1e-3)
                                    } else {
                                        1.0
                                    }
                                })
                                .collect(),
                        }
                    }
                    Motion::MotionMatching(matching) => {
                        for filter in &matching.tags {
                            if !file.parameters.iter().any(|p| p.name() == filter.parameter) {
                                problems.push(format!(
                                    "the Motion Matching state `{}` filters `{}` frames by `{}`, which isn't a parameter",
                                    state.name, filter.tag, filter.parameter
                                ));
                            }
                        }
                        CompiledMotion::Matching {
                            settings: matching.clone(),
                            db: None,
                        }
                    }
                    Motion::BlendSpace(space) => {
                        for parameter in [&space.parameter_x, &space.parameter_y] {
                            if !is_number(&file.parameters, parameter) {
                                problems.push(format!(
                                    "the blend space of `{}` needs Number parameters, and `{parameter}` isn't one",
                                    state.name
                                ));
                            }
                        }
                        CompiledMotion::Space {
                            parameters: [space.parameter_x.clone(), space.parameter_y.clone()],
                            children: space
                                .children
                                .iter()
                                .map(|child| {
                                    let point =
                                        child.position.map(|v| if v.is_finite() { v } else { 0.0 });
                                    (point, bind(&state.name, &child.clip, &mut problems))
                                })
                                .collect(),
                        }
                    }
                };
                CompiledState {
                    name: state.name.clone(),
                    speed: if state.speed.is_finite() {
                        state.speed
                    } else {
                        1.0
                    },
                    motion,
                }
            })
            .collect();
        // Return settings make their transitions here too, so a file edited
        // by hand works the same as one saved by the editor.
        let no_parameters = Parameters::new();
        let file = with_returns(&file, |def| {
            let state = states.iter().find(|state| state.name == def.name)?;
            let playing = state.playing(&no_parameters);
            (!playing.is_empty()).then(|| {
                let length: f64 = playing.iter().map(|(clip, w)| clip.duration() * w).sum();
                length / state.speed.abs().max(1e-3)
            })
        });
        let index_of = |name: &str| states.iter().position(|state| state.name == name);
        let mut transitions = Vec::new();
        for (index, transition) in file.transitions.iter().enumerate() {
            let from = if transition.from == ANY_STATE {
                Some(None)
            } else {
                index_of(&transition.from).map(Some)
            };
            let (Some(from), Some(to)) = (from, index_of(&transition.to)) else {
                problems.push(format!(
                    "the transition from `{}` to `{}` names a state it doesn't have",
                    transition.from, transition.to
                ));
                continue;
            };
            if transition.conditions.is_empty() && transition.exit_time.is_none() {
                problems.push(format!(
                    "the transition from `{}` to `{}` never happens: give it a condition or an exit time",
                    transition.from, transition.to
                ));
                continue;
            }
            transitions.push(CompiledTransition {
                index,
                from,
                to,
                conditions: transition.conditions.clone(),
                blend: if transition.blend.is_finite() {
                    transition.blend.max(0.0)
                } else {
                    0.0
                },
                mode: transition.blend_mode,
                exit_time: transition.exit_time.filter(|time| time.is_finite()),
                interruptible: transition.interruptible,
                priority: transition.priority,
            });
        }
        let start = file
            .starting_state()
            .and_then(|start| file.states.iter().position(|s| s.name == start.name))
            .unwrap_or(0);
        let mut layers = Vec::new();
        for layer in &file.layers {
            let (machine, layer_problems) =
                Self::compile(layer.machine(&file.parameters), rig, load_clip);
            problems.extend(
                layer_problems
                    .into_iter()
                    .map(|problem| format!("the layer `{}`: {problem}", layer.name)),
            );
            let mask = match rig {
                Some(rig) if !layer.mask.is_empty() => {
                    let (mask, missing) = bone_mask(rig, &layer.mask);
                    problems.extend(missing.into_iter().map(|path| {
                        format!(
                            "the layer `{}`'s mask names the bone `{path}`, which the skeleton doesn't have",
                            layer.name
                        )
                    }));
                    mask
                }
                _ => Vec::new(),
            };
            layers.push(CompiledLayer {
                name: layer.name.clone(),
                weight: if layer.weight.is_finite() {
                    layer.weight.clamp(0.0, 1.0)
                } else {
                    1.0
                },
                mode: layer.mode,
                mask,
                machine,
            });
        }
        (
            Self {
                file,
                states,
                transitions,
                start,
                layers,
            },
            problems,
        )
    }

    /// Its layers over the base layer, in the file's order (the last on top).
    pub fn layers(&self) -> &[CompiledLayer] {
        &self.layers
    }

    /// Whether any clip `state` plays now moves each of the rig's `bones`.
    pub fn animated(&self, state: usize, parameters: &Parameters, bones: usize) -> Vec<bool> {
        let mut animated = vec![false; bones];
        for (clip, _) in self.playing(state, parameters) {
            for (bone, moved) in clip.animated_bones().iter().enumerate() {
                if *moved && let Some(slot) = animated.get_mut(bone) {
                    *slot = true;
                }
            }
        }
        animated
    }

    /// The state named `name`'s index.
    pub fn state_index(&self, name: &str) -> Option<usize> {
        self.states.iter().position(|state| state.name == name)
    }

    pub fn state_name(&self, state: usize) -> &str {
        self.states.get(state).map_or("", |s| s.name.as_str())
    }

    /// The state it starts in.
    pub fn start(&self) -> usize {
        self.start
    }

    /// The clips `state` plays now, with their shares.
    fn playing(&self, state: usize, parameters: &Parameters) -> Vec<(&Clip, f64)> {
        self.states
            .get(state)
            .map_or_else(Vec::new, |s| s.playing(parameters))
    }

    /// The clip counting most in `state` now.
    pub(crate) fn main_clip(&self, state: usize, parameters: &Parameters) -> Option<&Clip> {
        self.playing(state, parameters)
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(clip, _)| clip)
    }

    /// Seconds one pass of `state`'s motion lasts at its speed (and the
    /// state's): a blend tree's is its clips' lengths, by their shares, so
    /// their cycles stay in step. A state with nothing to play lasts a second.
    pub fn duration(&self, state: usize, parameters: &Parameters) -> f64 {
        let Some(compiled) = self.states.get(state) else {
            return 1.0;
        };
        let speed = compiled.speed.abs().max(1e-3);
        compiled.length(parameters).max(1.0 / 60.0) / speed
    }

    /// Whether `state`'s motion loops (its main clip's; a state with nothing
    /// to play counts as looping).
    pub fn looping(&self, state: usize, parameters: &Parameters) -> bool {
        self.main_clip(state, parameters).is_none_or(Clip::looping)
    }

    /// Poses `pose` (already at rest) as `state` is at `phase`: a blend
    /// tree samples each of its clips at the same phase and mixes them by
    /// their shares.
    pub fn sample(
        &self,
        state: usize,
        phase: f64,
        rig: &Rig,
        parameters: &Parameters,
        pose: &mut Pose,
    ) {
        let playing = self.playing(state, parameters);
        match playing.as_slice() {
            [] => {}
            [(clip, _)] => clip.sample(phase, rig, pose),
            [(first, first_weight), rest @ ..] => {
                first.sample(phase, rig, pose);
                let mut counted = *first_weight;
                for (clip, weight) in rest {
                    let mut other = rig.rest_pose();
                    clip.sample(phase, rig, &mut other);
                    counted += weight;
                    let share = (weight / counted.max(1e-12)) as f32;
                    for (bone, other) in pose.iter_mut().zip(&other) {
                        *bone = bone.lerp(other, share);
                    }
                }
            }
        }
    }

    /// `state`'s clip, if it plays one clip that loaded (not a blend tree
    /// or space).
    pub fn clip(&self, state: usize) -> Option<&Clip> {
        match &self.states.get(state)?.motion {
            CompiledMotion::Clip(clip) => clip.as_deref(),
            CompiledMotion::Tree { .. }
            | CompiledMotion::Space { .. }
            | CompiledMotion::Matching { .. } => None,
        }
    }

    /// How far `state`'s root motion moves the model from phase `from` to
    /// `to`: its clips' travel, by their shares.
    pub fn root_motion(
        &self,
        state: usize,
        rig: &Rig,
        parameters: &Parameters,
        from: f64,
        to: f64,
    ) -> RootMotion {
        self.playing(state, parameters)
            .into_iter()
            .fold(RootMotion::default(), |motion, (clip, weight)| {
                motion + clip.root_motion(rig, from, to).scaled(weight as f32)
            })
    }

    /// The property values `state`'s main clip has at `phase`.
    pub fn properties(
        &self,
        state: usize,
        phase: f64,
        parameters: &Parameters,
    ) -> Vec<EvaluatedProperty> {
        self.main_clip(state, parameters)
            .map_or_else(Vec::new, |clip| clip.properties(phase))
    }

    /// The events `state`'s main clip passes from phase `from` to `to`.
    pub fn events(&self, state: usize, parameters: &Parameters, from: f64, to: f64) -> Vec<String> {
        self.main_clip(state, parameters)
            .map_or_else(Vec::new, |clip| clip.events_between(from, to))
    }

    /// Each child's share in `state`'s blend tree or blend space now, in
    /// the file's order, for the editor. `None` for a single clip.
    pub fn tree_weights(&self, state: usize, parameters: &Parameters) -> Option<Vec<f64>> {
        self.states.get(state)?.weights(parameters)
    }
}

impl Compiled {
    /// Gives each Motion Matching state its Motion Set's database, from
    /// `get` (a set's path to its database). Returns what went wrong. A
    /// layer's Motion Matching states don't play (only the base layer
    /// moves the character).
    pub fn bind_motion_sets(
        &mut self,
        get: &mut dyn FnMut(&str) -> Result<Arc<MotionDatabase>, String>,
    ) -> Vec<String> {
        let mut problems = Vec::new();
        for state in &mut self.states {
            if let CompiledMotion::Matching { settings, db } = &mut state.motion {
                if settings.set.is_empty() {
                    problems.push(format!(
                        "the Motion Matching state `{}` has no Motion Set",
                        state.name
                    ));
                    continue;
                }
                match get(&settings.set) {
                    Ok(found) => {
                        for filter in &settings.tags {
                            if !found
                                .clips
                                .iter()
                                .any(|clip| clip.tags.contains(&filter.tag))
                            {
                                problems.push(format!(
                                    "no clip of `{}` is tagged `{}`, which the Motion Matching state `{}` filters by",
                                    settings.set, filter.tag, state.name
                                ));
                            }
                        }
                        *db = Some(found);
                    }
                    Err(problem) => problems.push(format!(
                        "the Motion Matching state `{}` can't use `{}`: {problem}",
                        state.name, settings.set
                    )),
                }
            }
        }
        for layer in &self.layers {
            for state in &layer.machine.states {
                if matches!(state.motion, CompiledMotion::Matching { .. }) {
                    problems.push(format!(
                        "the layer `{}`'s state `{}` is a Motion Matching state, which plays only on the base layer",
                        layer.name, state.name
                    ));
                }
            }
        }
        problems
    }

    /// `state`'s Motion Matching settings and database, if it's a Motion
    /// Matching state whose set was bound.
    pub fn matching(&self, state: usize) -> Option<(&MotionMatching, &Arc<MotionDatabase>)> {
        match &self.states.get(state)?.motion {
            CompiledMotion::Matching {
                settings,
                db: Some(db),
            } => Some((settings, db)),
            _ => None,
        }
    }

    /// Every bound Motion Set's database, with the set's path.
    pub fn motion_databases(&self) -> Vec<(&str, &Arc<MotionDatabase>)> {
        self.states
            .iter()
            .filter_map(|state| match &state.motion {
                CompiledMotion::Matching {
                    settings,
                    db: Some(db),
                } => Some((settings.set.as_str(), db)),
                _ => None,
            })
            .collect()
    }

    /// `state`'s speed (1 as recorded).
    fn speed(&self, state: usize) -> f64 {
        self.states.get(state).map_or(1.0, |state| state.speed)
    }
}

/// Whether `parameters` has a Number named `name`.
fn is_number(parameters: &[ParameterDef], name: &str) -> bool {
    parameters
        .iter()
        .any(|def| def.name() == name && matches!(def, ParameterDef::Number { .. }))
}

/// Which of `rig`'s bones a mask of `paths` picks (each with every bone under
/// it), and the paths it doesn't have.
pub fn bone_mask(rig: &Rig, paths: &[String]) -> (Vec<bool>, Vec<String>) {
    let all = crate::bone_paths(rig);
    let mut listed = vec![false; rig.bones.len()];
    let mut missing = Vec::new();
    for path in paths {
        match crate::find_bone(rig, &all, path) {
            Some(bone) => listed[bone] = true,
            None => missing.push(path.clone()),
        }
    }
    // Bones come parents first, so a bone's parent is decided before it.
    let mut mask = vec![false; rig.bones.len()];
    for (bone, def) in rig.bones.iter().enumerate() {
        mask[bone] = listed[bone] || def.parent.is_some_and(|parent| mask[parent]);
    }
    (mask, missing)
}

/// Whether `condition` holds for `parameters`. A parameter that isn't there,
/// or is of another type than its test is for, doesn't hold.
pub fn holds(condition: &Condition, parameters: &Parameters) -> bool {
    match (condition.test, parameters.get(&condition.parameter)) {
        (Test::IsTrue, Some(Parameter::Bool(value))) => *value,
        (Test::IsFalse, Some(Parameter::Bool(value))) => !*value,
        (Test::Triggered, Some(Parameter::Trigger(set))) => *set,
        (Test::Greater, Some(Parameter::Number(value))) => *value > condition.value,
        (Test::Less, Some(Parameter::Number(value))) => *value < condition.value,
        _ => false,
    }
}

/// A state playing: which one, and how far through its motion it is, in
/// passes (0.5 is halfway through the first, 2 the end of the second).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playing {
    pub state: usize,
    pub phase: f64,
}

/// A blend from one state to the one now playing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    pub from: Playing,
    pub elapsed: f64,
    pub duration: f64,
    /// Whether another transition may take over before it ends.
    pub interruptible: bool,
    /// The transition (its index in the file) doing it, or `None` for a
    /// script's `Play`.
    pub transition: Option<usize>,
}

impl Fade {
    /// How much of the pose is the new state's, from 0 to 1.
    pub fn weight(&self) -> f64 {
        if self.duration <= 0.0 {
            1.0
        } else {
            (self.elapsed / self.duration).clamp(0.0, 1.0)
        }
    }
}

/// An inertialized switch to the state now playing (MM1): what's left of
/// each bone's offset from where the old pose had it is added to the new
/// state's pose until the blend is over.
#[derive(Clone, Debug, PartialEq)]
pub struct Inertia {
    /// The state it left, and where in it.
    pub from: Playing,
    pub offsets: Offsets,
    pub elapsed: f64,
    pub duration: f64,
    /// Whether another transition may take over before it ends.
    pub interruptible: bool,
    /// The transition (its index in the file) doing it.
    pub transition: Option<usize>,
}

impl Inertia {
    /// How far through the blend it is, from 0 to 1.
    pub fn progress(&self) -> f64 {
        if self.duration <= 0.0 {
            1.0
        } else {
            (self.elapsed / self.duration).clamp(0.0, 1.0)
        }
    }

    /// Adds what's left of the offsets to `pose`.
    pub fn apply(&self, pose: &mut Pose) {
        self.offsets
            .apply(pose, self.elapsed as f32, half_life(self.duration));
    }
}

/// What happened as a [`Machine`] moved on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Advanced {
    /// The current state's clip's events passed, in order.
    pub events: Vec<String>,
    pub motion: RootMotion,
}

/// Where an animator is in its controller: the state playing, and the
/// one it's blending from, if any.
#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    pub current: Playing,
    pub fade: Option<Fade>,
    /// An inertialized switch dying away, over the fade if there's one too
    /// (a crossfade that started while it was going).
    pub inertia: Option<Inertia>,
    /// The frames its Motion Matching states play (MM4), one for each such
    /// state that shows.
    pub matchers: Vec<Matcher>,
    /// Where the character means to go, for Motion Matching searches; the
    /// host sets it each frame (`None` is standing still).
    pub desired: Option<Desired>,
}

impl Machine {
    /// Starts in the controller's starting state.
    pub fn new(controller: &Compiled) -> Self {
        Self {
            current: Playing {
                state: controller.start(),
                phase: 0.0,
            },
            fade: None,
            inertia: None,
            matchers: Vec::new(),
            desired: None,
        }
    }

    /// The matcher of Motion Matching state `state`, if it has one.
    pub fn matcher(&self, state: usize) -> Option<&Matcher> {
        self.matchers.iter().find(|matcher| matcher.state == state)
    }

    /// Starts a matcher for `state` if it's a Motion Matching state without
    /// one, at the frame that best fits where the character means to go.
    fn ensure_matcher(&mut self, controller: &Compiled, state: usize, parameters: &Parameters) {
        if self.matcher(state).is_some() {
            return;
        }
        let Some((settings, db)) = controller.matching(state) else {
            return;
        };
        let desired = self.desired.unwrap_or_else(Desired::standing);
        let allowed = crate::motion_match::allowed(&settings.tags, parameters);
        if let Some(matcher) = Matcher::start(state, db, &desired, &allowed) {
            self.matchers.push(matcher);
        }
    }

    /// Poses `pose` (at rest) as `playing` is: a Motion Matching state as
    /// its matcher plays it, any other through the controller.
    fn sample_state(
        &self,
        controller: &Compiled,
        playing: Playing,
        rig: &Rig,
        parameters: &Parameters,
        pose: &mut Pose,
    ) {
        match (
            self.matcher(playing.state),
            controller.matching(playing.state),
        ) {
            (Some(matcher), Some((_, db))) => *pose = matcher.pose(db, rig),
            _ => controller.sample(playing.state, playing.phase, rig, parameters, pose),
        }
    }

    /// Plays its matchers on by `dt` seconds and lets each search when it's
    /// time, dropping those of states that no longer show. Returns each
    /// one's root motion (none for a state that the controller moves).
    fn step_matchers(
        &mut self,
        controller: &Compiled,
        rig: &Rig,
        parameters: &Parameters,
        dt: f64,
    ) -> Vec<(usize, RootMotion)> {
        let showing = [
            Some(self.current.state),
            self.fade.map(|fade| fade.from.state),
        ];
        self.matchers
            .retain(|matcher| showing.contains(&Some(matcher.state)));
        let desired = self.desired.unwrap_or_else(Desired::standing);
        let mut moved = Vec::new();
        for matcher in &mut self.matchers {
            let Some((settings, db)) = controller.matching(matcher.state) else {
                continue;
            };
            let speed = controller.speed(matcher.state).abs();
            let (motion, ran_out) = matcher.step(db, settings, rig, &desired, dt * speed);
            let allowed = crate::motion_match::allowed(&settings.tags, parameters);
            matcher.search(db, settings, rig, &desired, &allowed, ran_out);
            if settings.move_by == MoveBy::Animation {
                moved.push((matcher.state, motion));
            }
        }
        moved
    }

    /// Switches to `state` from its start, blending from the pose now over
    /// `blend` seconds, as a script's `Play` does. A script can always
    /// interrupt, and what it starts can be interrupted.
    pub fn play(&mut self, state: usize, blend: f64) {
        self.start(state, blend, true, None);
    }

    /// Switches to `state` from its start like [`play`](Self::play), but
    /// inertializing over `blend` seconds: the pose now (with its fade and
    /// any inertialization still going) and how fast it moves are taken,
    /// and the difference from the new state's dies away (MM1).
    pub fn play_inertial(
        &mut self,
        controller: &Compiled,
        rig: &Rig,
        parameters: &Parameters,
        state: usize,
        blend: f64,
    ) {
        self.start_inertial(controller, rig, parameters, state, blend, true, None);
    }

    #[allow(clippy::too_many_arguments)]
    fn start_inertial(
        &mut self,
        controller: &Compiled,
        rig: &Rig,
        parameters: &Parameters,
        state: usize,
        blend: f64,
        interruptible: bool,
        transition: Option<usize>,
    ) {
        if blend <= 0.0 {
            self.current = Playing { state, phase: 0.0 };
            self.fade = None;
            self.inertia = None;
            return;
        }
        let from = self.pose(controller, rig, parameters);
        let from_before = self
            .rewound(controller, parameters, VELOCITY_STEP)
            .pose(controller, rig, parameters);
        let left = self.current;
        self.ensure_matcher(controller, state, parameters);
        let mut to = rig.rest_pose();
        let mut to_after = rig.rest_pose();
        match (self.matcher(state), controller.matching(state)) {
            (Some(matcher), Some((_, db))) => {
                to = matcher.pose(db, rig);
                to_after = matcher.shifted(db, VELOCITY_STEP).pose(db, rig);
            }
            _ => {
                controller.sample(state, 0.0, rig, parameters, &mut to);
                let ahead = VELOCITY_STEP / controller.duration(state, parameters);
                controller.sample(state, ahead, rig, parameters, &mut to_after);
            }
        }
        self.current = Playing { state, phase: 0.0 };
        self.fade = None;
        self.inertia = Some(Inertia {
            from: left,
            offsets: Offsets::between(&from_before, &from, &to, &to_after),
            elapsed: 0.0,
            duration: blend,
            interruptible,
            transition,
        });
    }

    /// Where it was `seconds` ago, roughly: every clock moved back.
    fn rewound(&self, controller: &Compiled, parameters: &Parameters, seconds: f64) -> Self {
        let mut back = self.clone();
        back.current.phase -= seconds / controller.duration(back.current.state, parameters);
        if let Some(fade) = &mut back.fade {
            fade.from.phase -= seconds / controller.duration(fade.from.state, parameters);
            fade.elapsed = (fade.elapsed - seconds).max(0.0);
        }
        if let Some(inertia) = &mut back.inertia {
            inertia.elapsed = (inertia.elapsed - seconds).max(0.0);
        }
        for matcher in &mut back.matchers {
            if let Some((_, db)) = controller.matching(matcher.state) {
                *matcher = matcher.shifted(db, -seconds);
            }
        }
        back
    }

    /// Blending from a blend starts from whichever of its two states counts
    /// more. An inertialization still going carries on over the new fade,
    /// so the pose doesn't jump.
    fn start(&mut self, state: usize, blend: f64, interruptible: bool, transition: Option<usize>) {
        let from = match self.fade {
            Some(fade) if fade.weight() < 0.5 => fade.from,
            _ => self.current,
        };
        self.current = Playing { state, phase: 0.0 };
        if blend <= 0.0 {
            // A cut is a cut.
            self.inertia = None;
        }
        self.fade = (blend > 0.0).then_some(Fade {
            from,
            elapsed: 0.0,
            duration: blend,
            interruptible,
            transition,
        });
    }

    /// Takes the transition whose time has come, if any: from Any State
    /// (never to the state already playing) or from the current state, with
    /// every condition holding and its exit time reached; the highest
    /// priority wins, then the first in the file. A fade that can't be
    /// interrupted is let finish first. The triggers its conditions test are
    /// used up. Returns the transition taken (its index in the file).
    /// An inertial transition needs the `rig` to take the pose it leaves;
    /// without one (a layer over the base layer) it crossfades.
    pub fn evaluate(
        &mut self,
        controller: &Compiled,
        rig: Option<&Rig>,
        parameters: &mut Parameters,
    ) -> Option<usize> {
        if self.fade.is_some_and(|fade| !fade.interruptible)
            || self
                .inertia
                .as_ref()
                .is_some_and(|inertia| !inertia.interruptible)
        {
            return None;
        }
        let current = self.current;
        let looping = controller.looping(current.state, parameters);
        let chosen = controller
            .transitions
            .iter()
            .filter(|t| match t.from {
                None => t.to != current.state,
                Some(from) => from == current.state,
            })
            .filter(|t| {
                t.exit_time
                    .is_none_or(|exit| exit_reached(exit, current.phase, looping))
            })
            .filter(|t| t.conditions.iter().all(|c| holds(c, parameters)))
            // `max_by_key` keeps the last of equals, so ties go to the
            // earlier transition by comparing indices the other way.
            .max_by_key(|t| (t.priority, std::cmp::Reverse(t.index)))?
            .clone();
        for condition in &chosen.conditions {
            if condition.test == Test::Triggered
                && let Some(Parameter::Trigger(set)) = parameters.get_mut(&condition.parameter)
            {
                *set = false;
            }
        }
        match (chosen.mode, rig) {
            (BlendMode::Inertial, Some(rig)) => self.start_inertial(
                controller,
                rig,
                parameters,
                chosen.to,
                chosen.blend,
                chosen.interruptible,
                Some(chosen.index),
            ),
            _ => self.start(
                chosen.to,
                chosen.blend,
                chosen.interruptible,
                Some(chosen.index),
            ),
        }
        self.ensure_matcher(controller, chosen.to, parameters);
        Some(chosen.index)
    }

    /// Moves on by `dt` seconds, returning the events the current state's
    /// clip passed and how far root motion moved the model (both states'
    /// travel, by their share of the blend; none without a `rig`).
    /// `parameters` set blend trees' mixes.
    pub fn advance(
        &mut self,
        controller: &Compiled,
        rig: Option<&Rig>,
        parameters: &Parameters,
        dt: f64,
    ) -> Advanced {
        if !(dt.is_finite() && dt > 0.0) {
            return Advanced::default();
        }
        let before = (self.current, self.fade);
        self.ensure_matcher(controller, self.current.state, parameters);
        self.step(controller, parameters, dt);
        let events = controller.events(
            before.0.state,
            parameters,
            before.0.phase,
            self.current.phase,
        );
        let Some(rig) = rig else {
            return Advanced {
                events,
                motion: RootMotion::default(),
            };
        };
        let matched = self.step_matchers(controller, rig, parameters, dt);
        let matched_motion = |state: usize| {
            matched
                .iter()
                .find(|(of, _)| *of == state)
                .map_or_else(RootMotion::default, |(_, motion)| *motion)
        };
        let weight = self.fade.map_or(1.0, |fade| fade.weight()) as f32;
        let mut motion = (controller.root_motion(
            before.0.state,
            rig,
            parameters,
            before.0.phase,
            self.current.phase,
        ) + matched_motion(before.0.state))
        .scaled(weight);
        if let Some(old) = before.1 {
            let to = old.from.phase + dt / controller.duration(old.from.state, parameters);
            let from =
                (controller.root_motion(old.from.state, rig, parameters, old.from.phase, to)
                    + matched_motion(old.from.state))
                .scaled(1.0 - weight);
            motion = motion + from;
        }
        Advanced { events, motion }
    }

    /// Moves the phases and the blend on by `dt` seconds.
    fn step(&mut self, controller: &Compiled, parameters: &Parameters, dt: f64) {
        self.current.phase += dt / controller.duration(self.current.state, parameters);
        if let Some(fade) = &mut self.fade {
            fade.from.phase += dt / controller.duration(fade.from.state, parameters);
            fade.elapsed += dt;
            if fade.elapsed >= fade.duration {
                self.fade = None;
            }
        }
        if let Some(inertia) = &mut self.inertia {
            inertia.elapsed += dt;
            if inertia.elapsed >= inertia.duration {
                self.inertia = None;
            }
        }
    }

    /// The pose now: the current state's, blended with the old one's while
    /// fading.
    pub fn pose(&self, controller: &Compiled, rig: &Rig, parameters: &Parameters) -> Pose {
        let weight = self.fade.map_or(1.0, |fade| fade.weight());
        self.pose_at(controller, rig, parameters, weight)
    }

    /// A layer's pose now, with how much it covers each bone (0 to 1): the
    /// bones its clips move. Fading between a state that moves a bone and
    /// one that doesn't (such as an empty state, which plays nothing) fades
    /// how much it covers that bone, so the layer under it shows through.
    pub fn layer_pose(
        &self,
        controller: &Compiled,
        rig: &Rig,
        parameters: &Parameters,
    ) -> (Pose, Vec<f32>) {
        let bones = rig.bones.len();
        let sample = |playing: Playing| {
            let mut pose = rig.rest_pose();
            self.sample_state(controller, playing, rig, parameters, &mut pose);
            let animated = controller.animated(playing.state, parameters, bones);
            (pose, animated)
        };
        let (mut pose, animated) = sample(self.current);
        let Some(fade) = &self.fade else {
            let cover = animated
                .iter()
                .map(|&a| if a { 1.0 } else { 0.0 })
                .collect();
            return (pose, cover);
        };
        let weight = fade.weight() as f32;
        let (old, old_animated) = sample(fade.from);
        let mut cover = vec![0.0; bones];
        for bone in 0..bones {
            match (animated[bone], old_animated[bone]) {
                (true, true) => {
                    pose[bone] = old[bone].lerp(&pose[bone], weight);
                    cover[bone] = 1.0;
                }
                (true, false) => cover[bone] = weight,
                (false, true) => {
                    pose[bone] = old[bone];
                    cover[bone] = 1.0 - weight;
                }
                (false, false) => {}
            }
        }
        (pose, cover)
    }

    /// The pose with the fade's new state counting `weight` (0 is all the
    /// old state, 1 all the new), for scrubbing a blend in the editor.
    pub fn pose_at(
        &self,
        controller: &Compiled,
        rig: &Rig,
        parameters: &Parameters,
        weight: f64,
    ) -> Pose {
        let mut pose = rig.rest_pose();
        self.sample_state(controller, self.current, rig, parameters, &mut pose);
        if let Some(fade) = &self.fade {
            let mut old = rig.rest_pose();
            self.sample_state(controller, fade.from, rig, parameters, &mut old);
            let weight = weight.clamp(0.0, 1.0) as f32;
            for (new, old) in pose.iter_mut().zip(&old) {
                *new = old.lerp(new, weight);
            }
        }
        if let Some(inertia) = &self.inertia {
            inertia.apply(&mut pose);
        }
        pose
    }
}

/// Whether a state at `phase` has reached exit time `exit`: in each pass
/// from `exit` to its end for a looping state with an exit time below 1,
/// otherwise once it has played that much in all.
pub fn exit_reached(exit: f64, phase: f64, looping: bool) -> bool {
    if looping && exit < 1.0 {
        phase.rem_euclid(1.0) >= exit.max(0.0)
    } else {
        phase >= exit
    }
}
