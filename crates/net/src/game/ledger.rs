//! Shield Phase 2c on the host: each frame, before the world is sent,
//! every player's balance in each currency `shield.json`'s `ledger` names
//! is checked and put back to what it may be, and items marked with the
//! ledger's id attribute that exist twice lose their copy. The player
//! whose balance or bag it is gets flagged (at most once a second for
//! each reason), with the evidence.

use axcenity_core::{InstanceId, Value, World};
use axcenity_script::ScriptRuntime;
use axcenity_shield::{
    CURRENCY_OVER_MAX, CURRENCY_TOO_FAST, Finding, ITEM_DUPLICATED, ShieldError,
};

use super::Network;
use crate::ownership::character_of;

/// The Folder of a Player's stats, and its name before 2026-12-01 (the
/// leaderboard reads both, `ui::leaderboard`).
const STATS_FOLDERS: [&str; 2] = ["scoreboard", "leaderstats"];

/// Where a player's balance in a currency is kept.
enum Place {
    /// An attribute of the Player.
    Attribute(InstanceId),
    /// A Value object's `Value`.
    Value(InstanceId),
}

/// Where `player`'s `currency` is: an attribute of that name on the
/// Player, else a Value object of that name in its stats Folder.
fn place_of(world: &World, player: InstanceId, currency: &str) -> Option<Place> {
    if world.get(player)?.attribute(currency).is_some() {
        return Some(Place::Attribute(player));
    }
    STATS_FOLDERS
        .iter()
        .find_map(|folder| world.find_first_child(player, folder))
        .and_then(|stats| world.find_first_child(stats, currency))
        .map(Place::Value)
}

impl Place {
    fn read(&self, world: &World, currency: &str) -> Option<f64> {
        match *self {
            Place::Attribute(player) => world.get(player)?.attribute(currency)?.as_number(),
            Place::Value(value) => world.get(value)?.property("Value")?.as_number(),
        }
    }

    fn write(&self, world: &mut World, currency: &str, value: f64) {
        let value = Value::Number(value);
        // Both only fail for a name or kind that can't hold a number,
        // which reading it just ruled out.
        match *self {
            Place::Attribute(player) => {
                let _ = world.set_attribute(player, currency, Some(value));
            }
            Place::Value(object) => {
                let _ = world.set_property(object, "Value", value);
            }
        }
    }
}

/// An item's id: its id attribute, as text.
fn item_id(world: &World, id: InstanceId, attribute: &str) -> Option<String> {
    match world.get(id)?.attribute(attribute)? {
        Value::String(text) => Some(text.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

impl Network {
    /// Hosting: holds players' currencies to the ledger's limits and
    /// removes copied items (Shield Phase 2c). `send` does it first, so no
    /// device is ever sent a balance or an item the ledger refused.
    pub(super) fn check_ledger(&mut self, world: &mut World, scripts: &mut ScriptRuntime) {
        let ledger = &self.shield.policy().ledger;
        if !self.is_hosting()
            || (ledger.currencies.is_empty() && ledger.item_id_attribute.is_none())
        {
            return;
        }
        let currencies: Vec<String> = ledger.currencies.keys().cloned().collect();
        let id_attribute = ledger.item_id_attribute.clone();
        let players: Vec<(u32, InstanceId)> = self
            .players
            .iter()
            .map(|(&connection, &player)| (connection, player))
            .collect();
        let mut flags: Vec<(u32, Finding)> = Vec::new();
        for &(connection, player) in &players {
            for currency in &currencies {
                let Some(place) = place_of(world, player, currency) else {
                    continue;
                };
                let Some(value) = place.read(world, currency) else {
                    continue;
                };
                let check = self
                    .shield
                    .check_currency(connection, currency, value, self.clock);
                if check.value.to_bits() != value.to_bits() {
                    place.write(world, currency, check.value);
                }
                if let Some(finding) = check.finding {
                    flags.push((connection, finding));
                }
            }
        }
        if let Some(attribute) = id_attribute {
            // What each player holds: under their Player, and on their
            // character.
            let mut carried: Vec<(InstanceId, u32, String)> = Vec::new();
            for &(connection, player) in &players {
                for holder in [Some(player), character_of(world, player)]
                    .into_iter()
                    .flatten()
                {
                    for id in world.descendants(holder) {
                        if let Some(item) = item_id(world, id, &attribute) {
                            carried.push((id, connection, item));
                        }
                    }
                }
            }
            let keys: Vec<(u64, &str)> = carried
                .iter()
                .map(|(id, _, item)| (id.to_bits(), item.as_str()))
                .collect();
            let copies = self.shield.check_items(&keys);
            for (index, finding) in copies {
                let (copy, connection, _) = &carried[index];
                scripts.destroy(world, *copy);
                flags.push((*connection, finding));
            }
        }
        for (connection, finding) in flags {
            let reason = match finding.reason.as_str() {
                CURRENCY_OVER_MAX => CURRENCY_OVER_MAX,
                ITEM_DUPLICATED => ITEM_DUPLICATED,
                _ => CURRENCY_TOO_FAST,
            };
            let last = self.event_flags.get(&(connection, reason)).copied();
            if last.is_some_and(|at| self.clock - at < 1.0) {
                continue;
            }
            self.event_flags.insert((connection, reason), self.clock);
            self.flag_with(world, scripts, connection, finding, reason);
        }
    }

    /// Lets `player`'s balance in `currency` grow by `amount` beyond the
    /// ledger's rate within `seconds` (a purchase, a reward given at
    /// once; Shield Phase 2c), recorded as Shield evidence. The host's own
    /// player isn't checked, so it needs none; anything that isn't a
    /// player in the game, or a currency the ledger doesn't name, is an
    /// error.
    pub fn allow_gain(
        &mut self,
        world: &World,
        player: InstanceId,
        currency: &str,
        amount: f64,
        seconds: f64,
    ) -> Result<(), ShieldError> {
        let moment = self.moment();
        match self.exception_for(world, player)? {
            Some(who) => self
                .shield
                .allow_gain(moment, &who, currency, amount, seconds),
            None => Ok(()),
        }
    }
}
