//! Every rule the engine records evidence under, with its version (Shield
//! Phase 5). A rule's version is raised here when what it counts as a
//! violation changes (a number, a reason, how sure it is), so old
//! evidence says which version found it; every event the engine makes
//! takes its version from here ([`rule_id`]). `net`'s tests pin each flag
//! reason to its rule and version, and fail until the version is raised.
//!
//! `net.*` and `shield.*` are the engine's names: a `shield.json` setting
//! for one that isn't here is a typo, and refused. A game's own rules are
//! named anything else (`game.dash`).

use crate::event::{Category, RuleId};

/// One of the engine's rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineRule {
    pub name: &'static str,
    /// Raised when what the rule counts changes.
    pub version: u32,
    pub category: Category,
    /// What it checks, in a few words, for docs and tools.
    pub what: &'static str,
}

const fn rule(name: &'static str, category: Category, what: &'static str) -> EngineRule {
    EngineRule {
        name,
        version: 1,
        category,
        what,
    }
}

/// The engine's rules, by area.
pub const ENGINE_RULES: &[EngineRule] = &[
    // Budgets (MP3, Phase 1).
    rule(
        "net.rate.bytes",
        Category::Network,
        "bytes a second a device sends",
    ),
    rule(
        "net.rate.remote",
        Category::Network,
        "NetworkEvent and NetworkFunction messages a second",
    ),
    rule("net.rate.chat", Category::Network, "chat messages a second"),
    rule(
        "net.rate.console",
        Category::Network,
        "console commands a second",
    ),
    rule(
        "net.rate.stream",
        Category::Network,
        "streaming requests a second",
    ),
    rule(
        "net.rate.datagram",
        Category::Network,
        "unreliable packets a second",
    ),
    rule(
        "net.remote.backlog",
        Category::Network,
        "NetworkFunction calls waiting on the server",
    ),
    // The protocol.
    rule(
        "net.protocol.unreadable",
        Category::Protocol,
        "messages no game client sends",
    ),
    rule(
        "net.protocol.server-only",
        Category::Protocol,
        "messages only a server sends",
    ),
    // Movement (MP3b, Phase 2a).
    rule(
        "net.movement.speed",
        Category::Movement,
        "a character faster than its controller goes",
    ),
    // 2: also through a wall at a height its walking probes look at, so a
    // part between them isn't one (Shield Phase 11). 3: up and down by its
    // feet or head over where it went, and a moving part by its root alone.
    EngineRule {
        version: 3,
        ..rule(
            "net.movement.wall",
            Category::Movement,
            "a character through an anchored part its controller's probes meet (its root alone for a moving part)",
        )
    },
    rule(
        "net.movement.air",
        Category::Movement,
        "a character higher or longer in the air than a jump",
    ),
    rule(
        "net.movement.seat",
        Category::Movement,
        "a seat out of reach",
    ),
    rule(
        "net.physics.part-speed",
        Category::Physics,
        "an owned part faster than parts go",
    ),
    rule(
        "net.physics.part-wall",
        Category::Physics,
        "an owned part through an anchored wall",
    ),
    rule(
        "net.flag",
        Category::Custom,
        "a flag no rule has (a new check that forgot one)",
    ),
    // Game authority (Phase 2b and 2c).
    rule(
        "net.event.schema",
        Category::Protocol,
        "a NetworkEvent's arguments against its schema",
    ),
    rule(
        "net.event.cooldown",
        Category::Network,
        "a NetworkEvent fired within its cooldown",
    ),
    rule(
        "net.hit.range",
        Category::Combat,
        "a hit further than the weapon reaches",
    ),
    rule(
        "net.hit.position",
        Category::Combat,
        "a hit where the target wasn't",
    ),
    rule(
        "net.ledger.gain",
        Category::Economy,
        "a currency gained faster than its rate",
    ),
    rule(
        "net.ledger.max",
        Category::Economy,
        "a currency over its most",
    ),
    rule(
        "net.ledger.duplicate",
        Category::Inventory,
        "a copy of an item that already exists",
    ),
    // Joins the host refused (Phase 3 and 4).
    rule(
        "net.join.not-a-request",
        Category::Protocol,
        "a first message that isn't a join request",
    ),
    rule(
        "net.join.too-big",
        Category::Protocol,
        "a join request over the bounds",
    ),
    rule(
        "net.join.mismatch",
        Category::Protocol,
        "another protocol, game or version",
    ),
    rule(
        "net.join.password",
        Category::Identity,
        "a wrong or missing password",
    ),
    rule("net.join.full", Category::Network, "a join to a full game"),
    rule(
        "net.join.silent",
        Category::Protocol,
        "a connection that never said who it was",
    ),
    rule(
        "shield.join.unsecured",
        Category::Network,
        "an unsecured join the policy refuses",
    ),
    rule(
        "shield.join.unverified",
        Category::Identity,
        "a player nothing proved",
    ),
    rule(
        "shield.address.cool-off",
        Category::Network,
        "an address refused too often, turned away",
    ),
    // Shield's own notes.
    rule(
        "shield.rule-error",
        Category::Shield,
        "a rule that couldn't decide",
    ),
    rule(
        "shield.allow-movement",
        Category::Movement,
        "a game's movement exception",
    ),
    rule(
        "shield.expect-teleport",
        Category::Movement,
        "a teleport the game expects",
    ),
    rule(
        "shield.allow-gain",
        Category::Economy,
        "a gain the game allows beyond the rate",
    ),
    rule(
        "shield.rejoin",
        Category::Shield,
        "what carried over a rejoin",
    ),
    // Enforcement (Phase 6).
    rule(
        "shield.action",
        Category::Shield,
        "a warning, restriction, kick or ban, and a ban lifted",
    ),
    rule(
        "shield.action-cap",
        Category::Shield,
        "actions held back past most_actions_per_minute",
    ),
    rule(
        "shield.join.banned",
        Category::Identity,
        "a join by a banned player or address",
    ),
    // Game content (Phase 7).
    rule(
        "shield.join.content",
        Category::Integrity,
        "a join whose game content isn't the host's, refused",
    ),
    rule(
        "shield.content.differs",
        Category::Integrity,
        "a player let in whose game content isn't the host's",
    ),
    rule(
        "shield.content.signature",
        Category::Integrity,
        "the host's own game: its developer signature, or none",
    ),
    // Server Scripts' HTTP requests (Roblox parity RP-05).
    rule(
        "shield.script.http",
        Category::Network,
        "an HTTP request a server Script made, or that the allowlist refused",
    ),
];

/// The engine's rule named `name`, if it is one.
pub fn engine_rule(name: &str) -> Option<&'static EngineRule> {
    ENGINE_RULES.iter().find(|rule| rule.name == name)
}

/// The ID the engine records rule `name` under, at its catalogued version.
/// Panics on a name that isn't catalogued: a bug in the engine, which the
/// tests catch.
pub fn rule_id(name: &str) -> RuleId {
    let rule = engine_rule(name)
        .unwrap_or_else(|| panic!("\"{name}\" isn't in Shield's rule catalogue (catalogue.rs)"));
    RuleId::new(rule.name, rule.version)
}

/// Whether `name` is in the engine's namespaces (`net.`, `shield.`).
pub(crate) fn engines_name(name: &str) -> bool {
    name.starts_with("net.") || name.starts_with("shield.")
}
