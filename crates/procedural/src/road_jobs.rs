//! Roads made on threads of their own, so a click or a let go that lays a
//! road doesn't wait seconds for its pieces ([`Generators::lay_in_background`]).
//!
//! A road whose inputs changed is copied with the whole world (a cheap
//! copy: terrains are shared) and made there, on a thread, while its old
//! pieces stay. Once made, and if nothing it was made from changed since,
//! its new pieces take the old ones' place; if its inputs changed again in
//! the meantime (a second edit, an undo), that job is dropped and another
//! begins. A road that can't be made keeps its old pieces, and says why.
//!
//! [`Generators::lay_in_background`]: crate::Generators::lay_in_background

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use axcenity_assets::Assets;
use axcenity_core::spline::{kept_children, made_children};
use axcenity_core::{InstanceId, Value, World};

/// A road's pieces are made with this much stack (as the editor's main
/// thread has: meshing a long road goes deep).
const ROAD_STACK: usize = 32 * 1024 * 1024;

/// A road named this fails to be made, in tests.
#[cfg(test)]
pub(crate) const FAILS: &str = "Fails to be made";

/// What a road's thread made: the world it made it in, its pieces there,
/// the models it put in the assets, and what went wrong.
pub(crate) struct Done {
    world: World,
    results: Vec<InstanceId>,
    pub(crate) models: Vec<String>,
    pub(crate) problem: Option<String>,
}

struct Job {
    /// Of the inputs it's made from (as [`Generators::update`] hashes them).
    ///
    /// [`Generators::update`]: crate::Generators::update
    signature: u64,
    /// Of the road and what's kept in it (its poles, its Intersections),
    /// when it began: they're the road's own, so if they change meanwhile
    /// what it made is out of date.
    state: u64,
    /// What was kept in the road when it began.
    kept: Vec<InstanceId>,
    made: Receiver<Result<Done, String>>,
    /// Why it couldn't be made, once it's known (then it isn't tried again
    /// until its inputs change).
    failed: bool,
}

/// What became of a road's job, this frame.
pub(crate) enum Poll {
    /// Made, its pieces put in place of the old ones: their ids here.
    Laid(Box<Done>, Vec<InstanceId>),
    /// Still being made, or couldn't be (its old pieces stay).
    Waiting,
    /// Couldn't be made: why (said once).
    Failed(String),
    /// No job for these inputs yet.
    None,
}

#[derive(Default)]
pub(crate) struct RoadJobs {
    /// Whether roads are made on threads at all (off: in the frame, as the
    /// player and tests want).
    pub(crate) on: bool,
    jobs: HashMap<InstanceId, Job>,
}

impl RoadJobs {
    /// The roads being made now.
    pub(crate) fn making(&self) -> Vec<InstanceId> {
        let mut ids: Vec<InstanceId> = self
            .jobs
            .iter()
            .filter(|(_, job)| !job.failed)
            .map(|(&id, _)| id)
            .collect();
        ids.sort();
        ids
    }

    /// Drops `id`'s job, if it has one (its inputs are back as they were
    /// made).
    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.jobs.remove(&id);
    }

    /// Drops the jobs of roads that are gone (an undone road).
    pub(crate) fn keep_only(&mut self, roads: &[InstanceId]) {
        self.jobs.retain(|id, _| roads.contains(id));
    }

    /// Whether `id` has a job for inputs other than `signature`.
    fn stale(&self, world: &World, id: InstanceId, signature: u64) -> bool {
        self.jobs
            .get(&id)
            .is_some_and(|job| job.signature != signature || job.state != state(world, id))
    }

    /// What became of the road `id`'s job for `signature`; with `wait`,
    /// waiting for it to be made. Its new pieces are put in place of its
    /// old ones (which go) once made.
    pub(crate) fn poll(
        &mut self,
        world: &mut World,
        id: InstanceId,
        signature: u64,
        wait: bool,
    ) -> Poll {
        if self.stale(world, id, signature) {
            self.jobs.remove(&id);
        }
        let Some(job) = self.jobs.get_mut(&id) else {
            return Poll::None;
        };
        if job.failed {
            return Poll::Waiting;
        }
        let made = if wait {
            job.made.recv().map_err(|_| TryRecvError::Disconnected)
        } else {
            job.made.try_recv()
        };
        match made {
            Err(TryRecvError::Empty) => Poll::Waiting,
            Err(TryRecvError::Disconnected) => {
                job.failed = true;
                Poll::Failed("its thread stopped".to_owned())
            }
            Ok(Err(why)) => {
                job.failed = true;
                Poll::Failed(why)
            }
            Ok(Ok(done)) => {
                let job = self.jobs.remove(&id).expect("polled");
                let laid = lay(world, id, &done, &job.kept);
                Poll::Laid(Box::new(done), laid)
            }
        }
    }

    /// Begins making the road `id` (inputs `signature`) on a thread, from
    /// a copy of `world`. False when no thread could be started (then make
    /// it in the frame).
    pub(crate) fn start(
        &mut self,
        world: &World,
        assets: &Assets,
        id: InstanceId,
        signature: u64,
    ) -> bool {
        let mut copy = world.clone();
        let assets = assets.clone();
        let (send, made) = mpsc::channel();
        let started = std::thread::Builder::new()
            .name("road pieces".to_owned())
            .stack_size(ROAD_STACK)
            .spawn(move || {
                let done = catch_unwind(AssertUnwindSafe(|| {
                    #[cfg(test)]
                    if copy.get(id).is_some_and(|road| road.name() == FAILS) {
                        panic!("made to fail");
                    }
                    for child in made_children(&copy, id) {
                        let _ = copy.destroy(child);
                    }
                    let (results, models, problem) =
                        crate::roads::make_road(&mut copy, &assets, id);
                    Done {
                        world: copy,
                        results,
                        models,
                        problem,
                    }
                }))
                .map_err(|panic| {
                    panic
                        .downcast_ref::<&str>()
                        .map(|s| (*s).to_owned())
                        .or_else(|| panic.downcast_ref::<String>().cloned())
                        .unwrap_or_else(|| "it stopped part way".to_owned())
                });
                // No one waits for it any more (its inputs changed): the
                // models it made go.
                if let Err(mpsc::SendError(Ok(done))) = send.send(done) {
                    for model in &done.models {
                        assets.forget(model);
                    }
                }
            });
        if started.is_err() {
            return false;
        }
        self.jobs.insert(
            id,
            Job {
                signature,
                state: state(world, id),
                kept: kept_children(world, id),
                made,
                failed: false,
            },
        );
        true
    }
}

/// A hash of the road `id`'s own settings and of what's kept in it.
fn state(world: &World, id: InstanceId) -> u64 {
    let mut hasher = DefaultHasher::new();
    let mut add = |id: InstanceId| {
        id.hash(&mut hasher);
        if let Some(instance) = world.get(id) {
            instance.name().hash(&mut hasher);
            for (name, value) in instance.properties() {
                name.hash(&mut hasher);
                format!("{value:?}").hash(&mut hasher);
            }
        }
    };
    add(id);
    for child in kept_children(world, id) {
        add(child);
    }
    hasher.finish()
}

/// Puts what `done` made of the road `id` in `world`, in place of its old
/// pieces, and gives the new pieces. What it changed of the road itself
/// and of what's kept in it (`kept` when it began: the poles it stands,
/// moves or takes away, and which pole each strings its lines to) changes
/// here too.
fn lay(world: &mut World, id: InstanceId, done: &Done, kept: &[InstanceId]) -> Vec<InstanceId> {
    for child in made_children(world, id) {
        let _ = world.destroy(child);
    }
    let made = &done.world;
    // Each instance new in `made` and its copy here.
    // In the order they're in there, as the frame would leave them.
    let mut copies = HashMap::new();
    let mut pieces = Vec::new();
    let order = made
        .get(id)
        .map(|road| road.children().to_vec())
        .unwrap_or_default();
    let results: HashSet<InstanceId> = done.results.iter().copied().collect();
    let new_kept: HashSet<InstanceId> = kept_children(made, id)
        .into_iter()
        .filter(|child| !kept.contains(child))
        .collect();
    for child in order {
        let piece = results.contains(&child);
        if piece || new_kept.contains(&child) {
            let copy = copy_into(world, made, child, id, &mut copies);
            if piece {
                pieces.extend(copy);
            }
        }
    }
    for &old in kept {
        if made.get(old).is_none() {
            let _ = world.destroy(old);
        }
    }
    // Its own settings and those of what's kept in it, and what everything
    // copied points at (a new pole's lines to another new pole).
    let mut changed: Vec<(InstanceId, InstanceId)> = vec![(id, id)];
    changed.extend(
        kept.iter()
            .filter(|&&old| made.get(old).is_some())
            .map(|&old| (old, old)),
    );
    changed.extend(copies.iter().map(|(&from, &to)| (from, to)));
    for (from, to) in changed {
        set_as_in(world, made, from, to, &copies);
    }
    pieces
}

/// Sets each property of `to` (here) that isn't as `from`'s is in `made`,
/// an instance there pointed at being its copy here (`copies`) if it has
/// one.
fn set_as_in(
    world: &mut World,
    made: &World,
    from: InstanceId,
    to: InstanceId,
    copies: &HashMap<InstanceId, InstanceId>,
) {
    let Some(after) = made.get(from) else {
        return;
    };
    let changed: Vec<(&'static str, Value)> = after
        .properties()
        .map(|(name, value)| {
            let value = match value {
                Value::Instance(Some(other)) => match copies.get(other) {
                    Some(&copy) => Value::Instance(Some(copy)),
                    None if world.get(*other).is_some() => Value::Instance(Some(*other)),
                    None => Value::Instance(None),
                },
                value => value.clone(),
            };
            (name, value)
        })
        .filter(|(name, value)| world.get(to).and_then(|i| i.property(name)) != Some(value))
        .collect();
    for (name, value) in changed {
        let _ = world.set_known_property(to, name, value);
    }
}

/// Copies `piece` of `from` (and what's in it) into `world`, inside
/// `parent`, noting each copy in `copies`.
fn copy_into(
    world: &mut World,
    from: &World,
    piece: InstanceId,
    parent: InstanceId,
    copies: &mut HashMap<InstanceId, InstanceId>,
) -> Option<InstanceId> {
    let (copy, map) = world.copy_from_with(from, piece, |_, _| true).ok()?;
    if world.set_parent(copy, Some(parent)).is_err() {
        let _ = world.destroy(copy);
        return None;
    }
    copies.extend(map);
    Some(copy)
}
