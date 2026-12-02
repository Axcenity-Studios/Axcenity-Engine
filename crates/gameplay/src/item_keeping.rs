//! Players' kept items (feature expansion AE-01.2, PR 4). An ItemContainer
//! with `SaveWithPlayer`, directly in a Player, is kept with that player's
//! data by UserId (`players/<UserId>.json` on a server, as SaveService's
//! player data is), by its name, and comes back when they join again.
//!
//! - ItemContainers in PlayerSetup (`StarterPlayer`) are copied into each
//!   joining Player before `PlayerAdded` fires, so a game's Backpack is
//!   there, with what was kept, for its handlers.
//! - One a script makes later gets what was kept before ItemService first
//!   changes it, or at the end of that round, whichever comes first.
//! - What comes back gets new IDs from this world's counter, since another
//!   run of the server handed out the old ones.
//! - Each change is kept as it happens, and written with the player's data
//!   (at most once a second, and when they leave).

use std::collections::HashSet;

use axcenity_core::items::ItemRecord;
use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_save::Saves;

use crate::items::Ledger;

/// What the server has given back so far.
#[derive(Default)]
pub(crate) struct Keeping {
    /// Containers already given what was kept (or found holding items).
    restored: HashSet<InstanceId>,
    /// The `World::structure_version` last looked at.
    scanned_at: Option<u64>,
}

/// The player and UserId whose data keeps `container`'s records, and its
/// name: an ItemContainer with `SaveWithPlayer` directly in a Player.
pub(crate) fn keeper(world: &World, container: InstanceId) -> Option<(u64, String)> {
    let instance = world.get(container)?;
    if instance.class() != ClassName::ItemContainer
        || instance.property("SaveWithPlayer").and_then(Value::as_bool) != Some(true)
    {
        return None;
    }
    let player = world.get(instance.parent()?)?;
    if player.class() != ClassName::Player {
        return None;
    }
    let user = player.property("UserId").and_then(Value::as_number)?;
    Some((user.max(0.0) as u64, instance.name().to_owned()))
}

/// Copies each ItemContainer in PlayerSetup into `player`, unless it
/// already has a child of that name.
pub(crate) fn copy_setup(world: &mut World, player: InstanceId) {
    let setup = world.starter_player();
    let templates: Vec<(InstanceId, String)> = world
        .get(setup)
        .map(|setup| setup.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| {
            let instance = world.get(id)?;
            (instance.class() == ClassName::ItemContainer).then(|| (id, instance.name().to_owned()))
        })
        .collect();
    for (template, name) in templates {
        if world.find_first_child(player, &name).is_some() {
            continue;
        }
        if let Ok(copy) = world.duplicate(template) {
            let _ = world.set_parent(copy, Some(player));
        }
    }
}

impl Keeping {
    /// Gives each kept container that hasn't been yet what was kept for
    /// its player, if it's empty. Looks again only after the tree changed.
    pub(crate) fn restore_pending(
        &mut self,
        world: &mut World,
        saves: &mut Saves,
        ledger: &mut Ledger,
    ) {
        let version = world.structure_version();
        if self.scanned_at == Some(version) {
            return;
        }
        self.scanned_at = Some(version);
        self.restored.retain(|&id| world.contains(id));
        let players = world
            .get(world.players())
            .map(|players| players.children().to_vec())
            .unwrap_or_default();
        let mut waiting = Vec::new();
        for player in players {
            for &container in world.get(player).map_or(&[][..], |p| p.children()) {
                if !self.restored.contains(&container)
                    && let Some((user, name)) = keeper(world, container)
                {
                    waiting.push((container, user, name));
                }
            }
        }
        for (container, user, name) in waiting {
            self.restored.insert(container);
            if !world.items().records(container).is_empty() {
                continue;
            }
            let kept = saves.player_items(user, &name);
            if kept.is_empty() {
                continue;
            }
            let store = world.items_mut();
            let records: Vec<ItemRecord> = kept
                .into_iter()
                .map(|record| ItemRecord {
                    id: store.new_id(),
                    ..record
                })
                .collect();
            for record in &records {
                ledger.restore(&record.item, record.count);
            }
            store.set_records(container, records);
        }
    }
}

/// Keeps the records of each kept container in `changed` with its player.
pub(crate) fn keep_changed(world: &World, saves: &mut Saves, changed: &[InstanceId]) {
    for &container in changed {
        if let Some((user, name)) = keeper(world, container) {
            saves.set_player_items(user, &name, world.items().records(container).to_vec());
        }
    }
}
