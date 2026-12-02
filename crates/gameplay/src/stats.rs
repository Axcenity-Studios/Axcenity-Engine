//! Stats and modifiers (feature expansion AE-01.1, Decision S1): a stat is
//! a number attribute (or a Health's or character controller's number
//! property) whose *base* the server keeps while something modifies it.
//!
//! Scripts read the attribute as before: that's the *current* value. A
//! lasting Effect is a modifier on it rather than a write to undo, so
//! modifiers come and go in any order and the base comes back exactly:
//!
//! current = Override if any, else (base + the Adds) × the Multiplies
//!
//! recomputed only when a modifier comes, goes or changes, or the base
//! changes. While a stat has modifiers its base is also kept in the
//! attribute `<name>Base` beside it, so a world saved mid-effect loads the
//! same; it's removed once the last modifier goes.
//!
//! Anything else that writes the current value while modifiers are on it
//! (an ability's cost, damage, a script's `SetAttribute`) is read as a
//! change to the base, the one that gives that current value under the
//! same modifiers ([`Stats::sync`], each server step and before each
//! change). So spending 20 Mana under a +50 buff leaves 20 less once the
//! buff ends, as the old write-and-undo did.

use std::collections::HashMap;

use axcenity_core::items::ItemId;
use axcenity_core::{ClassName, InstanceId, Value, World, is_attribute_name};

use crate::health::HealthEvent;

/// Where a stat's current value is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    /// A number property of an Instance: a Health or a character
    /// controller.
    Property(InstanceId, String),
    /// A number attribute of the Model.
    Attribute(InstanceId, String),
}

impl Place {
    fn holder(&self) -> InstanceId {
        match self {
            Place::Property(id, _) | Place::Attribute(id, _) => *id,
        }
    }

    fn name(&self) -> &str {
        match self {
            Place::Property(_, name) | Place::Attribute(_, name) => name,
        }
    }

    /// The attribute that keeps the base while modifiers are on it,
    /// `<name>Base` beside the value, if that's a name an attribute can
    /// have.
    fn base_attribute(&self) -> Option<String> {
        let name = format!("{}Base", self.name());
        is_attribute_name(&name).then_some(name)
    }
}

/// What a modifier does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Modify {
    Add(f64),
    Multiply(f64),
    /// The value, whatever the base and the other modifiers.
    Override(f64),
}

/// What gave a modifier: a lasting Effect, or an equipped item's record
/// (AE-01.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Effect(InstanceId),
    Item(ItemId),
}

impl From<InstanceId> for Source {
    fn from(effect: InstanceId) -> Self {
        Source::Effect(effect)
    }
}

impl From<ItemId> for Source {
    fn from(item: ItemId) -> Self {
        Source::Item(item)
    }
}

/// A stat with modifiers on it.
#[derive(Clone, Debug)]
struct Stat {
    base: f64,
    /// The current value as last written, to notice other writes.
    written: f64,
    /// By source, in the order they came.
    modifiers: Vec<(Source, Modify)>,
}

impl Stat {
    fn current(&self) -> f64 {
        let mut overridden = None;
        let mut added = 0.0;
        let mut factor = 1.0;
        for (_, modify) in &self.modifiers {
            match *modify {
                Modify::Add(n) => added += n,
                Modify::Multiply(n) => factor *= n,
                Modify::Override(n) => overridden = Some(n),
            }
        }
        overridden.unwrap_or((self.base + added) * factor)
    }

    /// The base that gives `current` under these modifiers, if one does.
    fn base_for(&self, current: f64) -> Option<f64> {
        let mut added = 0.0;
        let mut factor = 1.0;
        for (_, modify) in &self.modifiers {
            match *modify {
                Modify::Add(n) => added += n,
                Modify::Multiply(n) => factor *= n,
                Modify::Override(_) => return None,
            }
        }
        (factor != 0.0).then(|| current / factor - added)
    }
}

/// The stats with modifiers on them, by where they are. The server's.
#[derive(Default)]
pub struct Stats {
    stats: HashMap<Place, Stat>,
}

/// A little slack for comparing what was written with what's there.
const SAME: f64 = 1e-9;

impl Stats {
    /// Gives `place` `source`'s modifier, or changes the one it gave.
    pub fn set_modifier(
        &mut self,
        world: &mut World,
        place: &Place,
        source: impl Into<Source>,
        modify: Modify,
    ) {
        let source = source.into();
        self.sync_one(world, place);
        let stat = self.stats.entry(place.clone()).or_insert_with(|| {
            let base =
                saved_base(world, place).unwrap_or_else(|| read(world, place).unwrap_or(0.0));
            Stat {
                base,
                written: f64::NAN,
                modifiers: Vec::new(),
            }
        });
        match stat.modifiers.iter_mut().find(|(from, _)| *from == source) {
            Some((_, kept)) => *kept = modify,
            None => stat.modifiers.push((source, modify)),
        }
        self.recompute(world, place);
    }

    /// Takes `source`'s modifier off `place`.
    pub fn remove_modifier(&mut self, world: &mut World, place: &Place, source: impl Into<Source>) {
        let source = source.into();
        self.sync_one(world, place);
        let Some(stat) = self.stats.get_mut(place) else {
            return;
        };
        stat.modifiers.retain(|(from, _)| *from != source);
        self.recompute(world, place);
    }

    /// The base of the stat at `place`: kept while it has modifiers, else
    /// its value.
    pub fn base(&mut self, world: &World, place: &Place) -> Option<f64> {
        self.sync_one(world, place);
        match self.stats.get(place) {
            Some(stat) => Some(stat.base),
            // A player's device has no modifiers, only the replicated
            // `<name>Base`.
            None => saved_base(world, place).or_else(|| read(world, place)),
        }
    }

    /// Sets the base of the stat at `place`; its current value follows.
    pub fn set_base(&mut self, world: &mut World, place: &Place, base: f64) -> Vec<HealthEvent> {
        self.sync_one(world, place);
        match self.stats.get_mut(place) {
            Some(stat) => {
                stat.base = base;
                self.recompute(world, place);
                Vec::new()
            }
            None => write(world, place, base),
        }
    }

    /// Reads other writes into the bases (see the module's note), and
    /// their saved `<name>Base`, and forgets stats whose Instance is gone.
    pub fn sync(&mut self, world: &mut World) {
        self.stats.retain(|place, _| world.contains(place.holder()));
        let places: Vec<Place> = self.stats.keys().cloned().collect();
        for place in places {
            if let Some(base) = self.sync_one(world, &place)
                && let Some(name) = place.base_attribute()
            {
                let _ = world.set_attribute(place.holder(), &name, Some(Value::Number(base)));
            }
        }
    }

    /// Reads another write at `place` into its base: the new base, if it
    /// changed.
    fn sync_one(&mut self, world: &World, place: &Place) -> Option<f64> {
        let stat = self.stats.get_mut(place)?;
        let now = read(world, place)?;
        if (now - stat.written).abs() <= SAME {
            return None;
        }
        stat.written = now;
        let base = stat.base_for(now)?;
        stat.base = base;
        Some(base)
    }

    /// Writes the current value, and keeps or drops the saved base.
    fn recompute(&mut self, world: &mut World, place: &Place) {
        let Some(stat) = self.stats.get_mut(place) else {
            return;
        };
        let saved = place.base_attribute();
        let holder = place.holder();
        if stat.modifiers.is_empty() {
            let base = stat.base;
            self.stats.remove(place);
            write(world, place, base);
            if let Some(name) = saved {
                let _ = world.set_attribute(holder, &name, None);
            }
            return;
        }
        write(world, place, stat.current());
        stat.written = read(world, place).unwrap_or(f64::NAN);
        if let Some(name) = saved {
            let _ = world.set_attribute(holder, &name, Some(Value::Number(stat.base)));
        }
    }
}

/// The base a saved world kept beside the value, while modifiers were on
/// it.
fn saved_base(world: &World, place: &Place) -> Option<f64> {
    let name = place.base_attribute()?;
    world
        .get(place.holder())?
        .attribute(&name)?
        .as_number()
        .filter(|n| n.is_finite())
}

/// The number at `place`: a missing attribute is 0.
pub fn read(world: &World, place: &Place) -> Option<f64> {
    match place {
        Place::Property(id, name) => world.get(*id)?.property(name)?.as_number(),
        Place::Attribute(id, name) => {
            let instance = world.get(*id)?;
            match instance.attribute(name) {
                Some(value) => value.as_number(),
                None => Some(0.0),
            }
        }
    }
}

/// The Health whose `Health` is at `place`, if it's one: that changes by
/// damage and heals, not by modifiers.
pub fn is_health_value(world: &World, place: &Place) -> Option<InstanceId> {
    match place {
        Place::Property(id, name)
            if name == "Health" && world.get(*id).map(|i| i.class()) == Some(ClassName::Health) =>
        {
            Some(*id)
        }
        _ => None,
    }
}

/// Sets `place` to `to`, as setting it from a script would: a Health's
/// `Health` through [`crate::health::set_health`].
pub fn write(world: &mut World, place: &Place, to: f64) -> Vec<HealthEvent> {
    if !to.is_finite() {
        return Vec::new();
    }
    if let Some(health) = is_health_value(world, place) {
        return crate::health::set_health(world, health, to);
    }
    match place {
        Place::Property(id, name) => {
            let _ = world.set_property(*id, name, Value::Number(to));
        }
        Place::Attribute(id, name) => {
            let _ = world.set_attribute(*id, name, Some(Value::Number(to)));
        }
    }
    Vec::new()
}

#[cfg(test)]
#[path = "stats_tests.rs"]
mod tests;
