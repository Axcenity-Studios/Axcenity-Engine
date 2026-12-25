//! Renovation phases (`docs/editor/measure.md`, "Renovation phases"):
//! parts, Models and floor plan pieces are marked **Existing**,
//! **Demolish** or **New** with the attribute `RenovationPhase`. An
//! Instance takes the nearest mark at or above it, so marking a Model or a
//! floor plan's wall marks everything in it or made by it; nothing marked
//! is Existing. The editor's phase view and the quantity takeoff read it.

use crate::{InstanceId, Value, World};

/// The attribute that marks a phase.
pub const ATTRIBUTE: &str = "RenovationPhase";

/// What a renovation does with something.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Phase {
    /// There now, and stays.
    #[default]
    Existing,
    /// There now, and comes down.
    Demolish,
    /// Not there yet: built by the work.
    New,
}

impl Phase {
    pub const ALL: [Phase; 3] = [Phase::Existing, Phase::Demolish, Phase::New];

    /// Its name, as the attribute holds it (English, never translated).
    pub fn name(self) -> &'static str {
        match self {
            Phase::Existing => "Existing",
            Phase::Demolish => "Demolish",
            Phase::New => "New",
        }
    }

    /// The phase called `name`, in any case.
    pub fn from_name(name: &str) -> Option<Phase> {
        Phase::ALL
            .into_iter()
            .find(|phase| phase.name().eq_ignore_ascii_case(name.trim()))
    }
}

/// The phase `id` is in: its own mark or the nearest one above it,
/// Existing when there's none.
pub fn phase_of(world: &World, id: InstanceId) -> Phase {
    mark_at_or_above(world, id).unwrap_or_default()
}

/// The mark on `id` or the nearest one above it, if any.
pub fn mark_at_or_above(world: &World, id: InstanceId) -> Option<Phase> {
    let mut at = Some(id);
    while let Some(instance) = at.and_then(|id| world.get(id)) {
        if let Some(Value::String(name)) = instance.attribute(ATTRIBUTE)
            && let Some(phase) = Phase::from_name(name)
        {
            return Some(phase);
        }
        at = instance.parent();
    }
    None
}

/// Whether anything under `root` (or `root` itself) is marked something
/// other than Existing.
pub fn any_marked(world: &World, root: InstanceId) -> bool {
    std::iter::once(root)
        .chain(world.descendants_iter(root))
        .any(|id| {
            world.get(id).is_some_and(|instance| {
                matches!(
                    instance.attribute(ATTRIBUTE),
                    Some(Value::String(name)) if Phase::from_name(name).is_some_and(|p| p != Phase::Existing)
                )
            })
        })
}
