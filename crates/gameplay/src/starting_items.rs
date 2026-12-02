//! An ItemContainer's `StartingItems` (feature expansion AE-01.2): its
//! edit-time contents, `"weapons:sword, potions:heal*3"`, given on the
//! server when the game starts (or when the container comes into the
//! Workspace or a Player later, as a copy from PlayerSetup or a chest a
//! Script clones) if it's empty then. What a player kept (`SaveWithPlayer`)
//! comes back first, so it wins. Each container is looked at once, so one
//! emptied later isn't filled again. No Lua (`item_service.rs` is the Lua).

use std::collections::{BTreeMap, HashSet};

use axcenity_core::{ClassName, InstanceId, Value, World};

use crate::items::{self, Definitions, Ledger};

/// The items and counts in a `StartingItems` text: comma-separated, each
/// `table:key` or `table:key*count`.
pub fn parse(text: &str) -> Result<Vec<(String, u32)>, String> {
    let mut out = Vec::new();
    for entry in text.split(',').map(str::trim).filter(|e| !e.is_empty()) {
        let (item, count) = match entry.split_once('*') {
            Some((item, count)) => {
                let count = count.trim();
                let count = count
                    .parse::<u32>()
                    .ok()
                    .filter(|&n| n >= 1)
                    .ok_or_else(|| {
                        format!(
                            "\"{entry}\" has a count of {count}; it's a whole number of at least 1"
                        )
                    })?;
                (item.trim(), count)
            }
            None => (entry, 1),
        };
        if item.is_empty() {
            return Err(format!("\"{entry}\" names no item"));
        }
        out.push((item.to_owned(), count));
    }
    Ok(out)
}

/// Which containers have been looked at.
#[derive(Default)]
pub(crate) struct Starting {
    seeded: HashSet<InstanceId>,
    /// The `World::structure_version` last looked at.
    scanned_at: Option<u64>,
}

impl Starting {
    /// Gives each ItemContainer in the Workspace or Players not looked at
    /// yet its `StartingItems`, if it's empty. Returns what went wrong, for
    /// Output. Looks again only after the tree changed.
    pub(crate) fn seed_pending(
        &mut self,
        world: &mut World,
        defs: &impl Definitions,
        ledger: &mut Ledger,
    ) -> Vec<String> {
        let version = world.structure_version();
        if self.scanned_at == Some(version) {
            return Vec::new();
        }
        self.scanned_at = Some(version);
        self.seeded.retain(|&id| world.contains(id));
        let containers: Vec<InstanceId> = [world.workspace(), world.players()]
            .into_iter()
            .flat_map(|root| world.all_below(root, |class| class == ClassName::ItemContainer))
            .collect();
        let mut problems = Vec::new();
        for container in containers {
            if !self.seeded.insert(container) || !world.items().records(container).is_empty() {
                continue;
            }
            let Some(instance) = world.get(container) else {
                continue;
            };
            let text = instance
                .property("StartingItems")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            if text.trim().is_empty() {
                continue;
            }
            let name = instance.name().to_owned();
            let entries = match parse(&text) {
                Ok(entries) => entries,
                Err(why) => {
                    problems.push(format!("{name}'s StartingItems can't be read: {why}"));
                    continue;
                }
            };
            for (item, count) in entries {
                if let Err(why) = items::give(
                    world,
                    defs,
                    ledger,
                    container,
                    &item,
                    count,
                    BTreeMap::new(),
                ) {
                    problems.push(format!("{name}'s StartingItems: {why}"));
                }
            }
        }
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::ItemDef;

    #[test]
    fn starting_items_read_as_items_and_counts() {
        assert_eq!(
            parse(" weapons:sword, potions:heal*3 ,,"),
            Ok(vec![
                ("weapons:sword".to_owned(), 1),
                ("potions:heal".to_owned(), 3)
            ])
        );
        assert_eq!(parse(""), Ok(Vec::new()));
        assert!(parse("potions:heal*0").unwrap_err().contains("at least 1"));
        assert!(parse("*2").unwrap_err().contains("names no item"));
    }

    #[test]
    fn empty_containers_get_their_starting_items_once() {
        let defs = BTreeMap::from([
            ("weapons:sword".to_owned(), ItemDef::default()),
            (
                "potions:heal".to_owned(),
                ItemDef {
                    max_stack: 5,
                    ..ItemDef::default()
                },
            ),
        ]);
        let mut world = World::new();
        let mut ledger = Ledger::default();
        let make = |world: &mut World, name: &str, text: &str| {
            let id = world.create(ClassName::ItemContainer).unwrap();
            world.set_name(id, name).unwrap();
            world
                .set_property(id, "StartingItems", Value::String(text.into()))
                .unwrap();
            world.set_parent(id, Some(world.workspace())).unwrap();
            id
        };
        let chest = make(&mut world, "Chest", "weapons:sword, potions:heal*7");
        let full = make(&mut world, "Full", "weapons:sword");
        let bad = make(&mut world, "Bad", "potions:heal*x, weapons:sword");
        let unknown = make(&mut world, "Odd", "weapons:axe, weapons:sword");
        items::give(
            &mut world,
            &defs,
            &mut ledger,
            full,
            "potions:heal",
            1,
            BTreeMap::new(),
        )
        .unwrap();
        let mut starting = Starting::default();
        let problems = starting.seed_pending(&mut world, &defs, &mut ledger);
        let counts = |world: &World, id| {
            world
                .items()
                .records(id)
                .iter()
                .map(|r| (r.item.clone(), r.count))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            counts(&world, chest),
            [
                ("weapons:sword".to_owned(), 1),
                ("potions:heal".to_owned(), 5),
                ("potions:heal".to_owned(), 2)
            ]
        );
        assert_eq!(counts(&world, full), [("potions:heal".to_owned(), 1)]);
        assert!(world.items().records(bad).is_empty());
        // What it can give, it gives.
        assert_eq!(counts(&world, unknown), [("weapons:sword".to_owned(), 1)]);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].starts_with("Bad's StartingItems can't be read"));
        assert_eq!(
            problems[1],
            "Odd's StartingItems: there's no item weapons:axe"
        );
        assert_eq!(ledger.given["potions:heal"], 8);

        // Emptied, it isn't filled again; a copy made later is.
        items::take(
            &mut world,
            &mut ledger,
            chest,
            &items::Target::Item("potions:heal".into()),
            Some(7),
        )
        .unwrap();
        let copy = world.duplicate(chest).unwrap();
        world.set_parent(copy, Some(world.workspace())).unwrap();
        assert!(
            starting
                .seed_pending(&mut world, &defs, &mut ledger)
                .is_empty()
        );
        assert_eq!(counts(&world, chest), [("weapons:sword".to_owned(), 1)]);
        assert_eq!(counts(&world, copy).len(), 3);
    }
}
