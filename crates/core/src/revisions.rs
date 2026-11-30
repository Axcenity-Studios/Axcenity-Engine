//! Which Instances changed, in order, so a reader that keeps something per
//! Instance (physics' bodies, the query bounds) can look at only those
//! instead of every Instance's revision (performance PI-17).
//!
//! Every time an Instance's [`revision`](crate::Instance::revision) goes up,
//! its ID is noted here. A reader keeps the [`version`](RevisionLog::version)
//! it last read at and asks for what changed since: the IDs come in the
//! order they changed, an ID can come more than once, and an ID can be for
//! an Instance that's gone since. The log keeps the last
//! [`REVISIONS_KEPT`] notes; a reader further behind than that, or one
//! reading a copy of the World it didn't read before, gets `None` and
//! looks at everything, as it would without the log.
//!
//! The same Instance changed twice in a row is noted once (a part's
//! Position and Orientation set together), so a frame of physics' writes
//! notes each moved part about once; but not when someone asked for the
//! version between the two, since that reader would miss the second.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::world::InstanceId;

/// How many notes the log keeps: half a megabyte. A reader reads every
/// frame, and one with more than this to read would look at everything
/// anyway.
pub const REVISIONS_KEPT: usize = 1 << 16;

#[derive(Debug, Default)]
pub(crate) struct RevisionLog {
    /// How many notes were dropped from the front.
    dropped: u64,
    notes: VecDeque<InstanceId>,
    /// The last note's ID, kept apart so the check for a repeat is cheap
    /// (physics writes four properties of each moving part in a row).
    last: Option<InstanceId>,
    /// How many notes were ever made: the version now.
    count: u64,
    /// The highest version anyone asked for: a note at or after it can't
    /// be folded into the one before (an atomic, as readers ask through
    /// `&World` from several threads).
    asked: AtomicU64,
}

impl RevisionLog {
    /// Notes that `id`'s revision went up.
    #[inline]
    pub(crate) fn note(&mut self, id: InstanceId) {
        if self.last == Some(id) && *self.asked.get_mut() < self.count {
            return;
        }
        self.push(id);
    }

    /// Out of line, so the repeat check is all a property write inlines.
    #[inline(never)]
    fn push(&mut self, id: InstanceId) {
        if self.notes.len() == REVISIONS_KEPT {
            self.notes.pop_front();
            self.dropped += 1;
        }
        self.notes.push_back(id);
        self.last = Some(id);
        self.count += 1;
    }

    /// The version now: how many notes were ever made.
    pub(crate) fn version(&self) -> u64 {
        self.asked.fetch_max(self.count, Ordering::Relaxed);
        self.count
    }

    /// The IDs noted since `version`, or `None` when they aren't all kept
    /// any more or `version` is one this log never had.
    pub(crate) fn since(
        &self,
        version: u64,
    ) -> Option<impl ExactSizeIterator<Item = InstanceId> + '_> {
        let skip = usize::try_from(version.checked_sub(self.dropped)?).ok()?;
        if skip > self.notes.len() {
            return None;
        }
        Some(self.notes.range(skip..).copied())
    }
}

/// A copy of a World starts its own log: readers tell copies apart by
/// [`World::identity`](crate::World::identity) and start over on a copy,
/// so copying the notes would only cost time. The version carries on, so
/// it never goes back.
impl Clone for RevisionLog {
    fn clone(&self) -> Self {
        Self {
            dropped: self.count,
            notes: VecDeque::new(),
            last: None,
            count: self.count,
            asked: AtomicU64::new(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;
    use crate::class::ClassName;

    fn ids(world: &World, n: usize) -> Vec<InstanceId> {
        let mut world = world.clone();
        (0..n)
            .map(|_| world.create(ClassName::Part).expect("made"))
            .collect()
    }

    #[test]
    fn notes_come_back_in_order_once_for_a_run() {
        let world = World::new();
        let [a, b] = ids(&world, 2)[..] else {
            unreachable!()
        };
        let mut log = RevisionLog::default();
        log.note(a);
        log.note(a);
        log.note(b);
        log.note(a);
        assert_eq!(log.version(), 3);
        // Asked between them, the same ID is noted again.
        log.note(a);
        assert_eq!(log.version(), 4);
        assert_eq!(log.since(3).unwrap().collect::<Vec<_>>(), [a]);
        assert_eq!(log.since(0).unwrap().collect::<Vec<_>>(), [a, b, a, a]);
        assert_eq!(log.since(2).unwrap().collect::<Vec<_>>(), [a, a]);
        assert_eq!(log.since(4).unwrap().count(), 0);
        assert!(log.since(5).is_none(), "a version it never had");
    }

    #[test]
    fn a_reader_too_far_behind_starts_over() {
        let world = World::new();
        let [a, b] = ids(&world, 2)[..] else {
            unreachable!()
        };
        let mut log = RevisionLog::default();
        for i in 0..REVISIONS_KEPT + 10 {
            log.note(if i % 2 == 0 { a } else { b });
        }
        assert!(log.since(9).is_none());
        assert_eq!(log.since(10).unwrap().count(), REVISIONS_KEPT);
        let copy = log.clone();
        assert_eq!(copy.version(), log.version());
        assert!(copy.since(log.version() - 1).is_none());
        assert_eq!(copy.since(log.version()).unwrap().count(), 0);
    }

    /// Every way an Instance's revision goes up notes it: a reader that
    /// looks only at what the log names misses nothing.
    #[test]
    fn every_change_to_an_instance_is_noted() {
        use crate::Value;
        let mut world = World::new();
        let part = world.create(ClassName::Part).unwrap();
        let other = world.create(ClassName::Model).unwrap();
        let workspace = world.workspace();
        type Edit = fn(&mut World, InstanceId, InstanceId, InstanceId);
        let edits: [(&str, Edit); 8] = [
            ("parent", |w, p, _, ws| w.set_parent(p, Some(ws)).unwrap()),
            ("name", |w, p, _, _| w.set_name(p, "Brick").unwrap()),
            ("property", |w, p, _, _| {
                w.set_property(p, "Transparency", Value::Number(0.5))
                    .unwrap()
            }),
            ("material", |w, p, _, _| {
                w.set_property(p, "Material", Value::Material(crate::Material::Metal))
                    .unwrap()
            }),
            ("attribute", |w, p, _, _| {
                w.set_attribute(p, "Speed", Some(Value::Number(3.0)))
                    .unwrap()
            }),
            ("tag", |w, p, _, _| {
                w.add_tag(p, "Lava").unwrap();
            }),
            ("untag", |w, p, _, _| {
                w.remove_tag(p, "Lava").unwrap();
            }),
            ("reparent", |w, p, o, _| w.set_parent(p, Some(o)).unwrap()),
        ];
        for (what, edit) in edits {
            let version = world.revision_version();
            let revision = world.get(part).unwrap().revision();
            edit(&mut world, part, other, workspace);
            assert!(
                world.get(part).unwrap().revision() > revision,
                "{what} changed nothing"
            );
            let noted: Vec<_> = world.revised_since(version).unwrap().collect();
            assert!(noted.contains(&part), "{what} wasn't noted: {noted:?}");
        }
    }
}
