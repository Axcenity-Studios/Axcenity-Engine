//! The engine's own network checks as Axcenity Shield rules: each reason a
//! player is flagged for (MP3's budgets and unreadable messages, MP3b's
//! movement checks, EA07's seats and NetworkFunction backlogs) has a rule
//! name, a category, a severity and how sure the check is, so its
//! evidence says what found it. `Players.PlayerFlagged` still gets the
//! reason in words.

use axcenity_core::{InstanceId, World};
use axcenity_shield::{Arg, Category, Confidence, Finding, Severity, Traffic, rule_id};

use crate::movement::{
    IN_THE_AIR, PART_THROUGH_WALL, PART_TOO_FAST, SEAT_REFUSED, THROUGH_WALL, TOO_FAST,
};
use crate::session::{NOT_A_PLAYERS, UNREADABLE};

/// A flag's rule, category, severity and confidence.
struct Known {
    reason: &'static str,
    rule: &'static str,
    category: Category,
    severity: Severity,
    confidence: Confidence,
}

/// Every reason `net` flags a player for. Budgets (`net.rate.*`) are
/// Medium-sure: a burst of a game's own NetworkEvents can run one dry.
/// Moves are Medium: a lag spike's corrections look like them until the
/// strikes run out (which is when a flag is raised). Unreadable and
/// wrong-direction messages are Certain: no game client sends them.
fn known() -> Vec<Known> {
    use Category::*;
    use Confidence::{Certain, High, Medium};
    let rate = |traffic: Traffic, rule: &'static str| Known {
        reason: traffic.reason(),
        rule,
        category: Network,
        severity: Severity::Low,
        confidence: Medium,
    };
    vec![
        rate(Traffic::Bytes, "net.rate.bytes"),
        rate(Traffic::Remote, "net.rate.remote"),
        rate(Traffic::Chat, "net.rate.chat"),
        rate(Traffic::Console, "net.rate.console"),
        rate(Traffic::Stream, "net.rate.stream"),
        rate(Traffic::Datagram, "net.rate.datagram"),
        Known {
            reason: axcenity_script::BACKLOG_REASON,
            rule: "net.remote.backlog",
            category: Network,
            severity: Severity::Low,
            confidence: High,
        },
        Known {
            reason: UNREADABLE,
            rule: "net.protocol.unreadable",
            category: Protocol,
            severity: Severity::Medium,
            confidence: Certain,
        },
        Known {
            reason: NOT_A_PLAYERS,
            rule: "net.protocol.server-only",
            category: Protocol,
            severity: Severity::Medium,
            confidence: Certain,
        },
        Known {
            reason: TOO_FAST,
            rule: "net.movement.speed",
            category: Movement,
            severity: Severity::Medium,
            confidence: Medium,
        },
        Known {
            reason: THROUGH_WALL,
            rule: "net.movement.wall",
            category: Movement,
            severity: Severity::Medium,
            confidence: Medium,
        },
        Known {
            reason: IN_THE_AIR,
            rule: "net.movement.air",
            category: Movement,
            severity: Severity::Medium,
            confidence: Medium,
        },
        Known {
            reason: SEAT_REFUSED,
            rule: "net.movement.seat",
            category: Movement,
            severity: Severity::Low,
            confidence: Medium,
        },
        Known {
            reason: PART_TOO_FAST,
            rule: "net.physics.part-speed",
            category: Physics,
            severity: Severity::Medium,
            confidence: Medium,
        },
        Known {
            reason: PART_THROUGH_WALL,
            rule: "net.physics.part-wall",
            category: Physics,
            severity: Severity::Medium,
            confidence: Medium,
        },
    ]
}

/// The rule that flags for `reason` (`net.flag` for one no rule has).
pub(crate) fn rule_name(reason: &str) -> &'static str {
    known()
        .into_iter()
        .find(|known| known.reason == reason)
        .map_or(FALLBACK, |known| known.rule)
}

/// Where a flag no rule has is recorded.
const FALLBACK: &str = "net.flag";

/// The finding for a flag with `reason`, its rule at its catalogued
/// version. A reason no rule has (a new check that forgot to add one
/// here) is still recorded, as `net.flag`.
pub(crate) fn finding(reason: &str) -> Finding {
    match known().into_iter().find(|known| known.reason == reason) {
        Some(known) => Finding::new(
            rule_id(known.rule),
            known.category,
            known.severity,
            known.confidence,
            reason,
        ),
        None => Finding::new(
            rule_id(FALLBACK),
            Category::Custom,
            Severity::Low,
            Confidence::Medium,
            reason,
        ),
    }
}

/// The finding for a refused move, with what the check saw.
pub(crate) fn refusal_finding(refusal: crate::ownership::Refusal) -> Finding {
    let mut finding = finding(refusal.reason);
    finding.observed = refusal.observed;
    for (key, value) in refusal.context {
        finding = finding.with(key, value);
    }
    finding
}

/// A remote message's arguments as Shield's event schemas see them
/// (Phase 2b): an Instance the player can't `reach` is nil, as Scripts
/// get it.
pub(crate) fn args(
    world: &World,
    args: &[crate::wire::WireArg],
    reach: &dyn Fn(InstanceId) -> bool,
) -> Vec<Arg> {
    use crate::wire::WireArg;
    args.iter()
        .map(|arg| match arg {
            WireArg::Nil => Arg::Nil,
            WireArg::Bool(b) => Arg::Bool(*b),
            WireArg::Integer(n) => Arg::Number(*n as f64),
            WireArg::Number(n) => Arg::Number(*n),
            WireArg::String(bytes) => Arg::String(String::from_utf8_lossy(bytes).into_owned()),
            WireArg::Vector3([x, y, z]) => {
                Arg::Vector3([f64::from(*x), f64::from(*y), f64::from(*z)])
            }
            WireArg::Color3(_) => Arg::Other,
            WireArg::EnumItem { enum_name, item } => Arg::EnumItem {
                enum_name: enum_name.clone(),
                item: item.clone(),
            },
            WireArg::Instance(bits) => {
                let id = InstanceId::from_bits(*bits);
                Arg::Instance {
                    class: reach(id)
                        .then(|| world.get(id).map(|i| i.class().as_str().to_owned()))
                        .flatten(),
                }
            }
            WireArg::Table(pairs) => Arg::Table {
                entries: pairs.len(),
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reason_net_flags_for_has_its_own_rule() {
        let known = known();
        let mut names: Vec<&str> = known.iter().map(|known| known.rule).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), known.len(), "one rule per reason");
        for known in &known {
            let found = finding(known.reason);
            assert_eq!(found.rule.name, known.rule);
            assert_eq!(found.reason, known.reason);
            assert!(
                found.severity > Severity::Info,
                "{}: every flag counts",
                known.rule
            );
        }
        assert_eq!(finding("did something new").rule.name, "net.flag");
    }

    /// Each rule `net` flags under, at its version, with what it counts
    /// (the reason, how bad and how sure, and for movement the check's
    /// own numbers). Changing any of it fails here: raise the rule's
    /// version in Shield's catalogue (`crates/shield/src/catalogue.rs`)
    /// so new evidence says the rule changed, then update this list.
    #[test]
    fn each_flag_reason_is_held_to_its_rules_version() {
        use crate::movement::{
            AIR_GRACE, AIR_SLACK, PLACED_MOVES, SHALLOW, SKIPS, STILL_FOR, SUPPORT_REACH,
            WALL_DEPTH,
        };
        use crate::ownership::{BURST, GRAVITY, SEAT_REACH, SLACK};
        let numbers = |rule: &str| match rule {
            "net.movement.speed" | "net.physics.part-speed" => {
                format!(" burst={BURST} slack={SLACK}")
            }
            "net.movement.wall" => {
                format!(
                    " depth={WALL_DEPTH} shallow={SHALLOW} skips={SKIPS} at=root+probes still={STILL_FOR} placed={PLACED_MOVES}"
                )
            }
            "net.physics.part-wall" => {
                format!(" depth={WALL_DEPTH} shallow={SHALLOW} skips={SKIPS}")
            }
            "net.movement.air" => format!(
                " reach={SUPPORT_REACH} grace={AIR_GRACE} slack={AIR_SLACK} gravity={GRAVITY}"
            ),
            "net.movement.seat" => format!(" reach={SEAT_REACH}"),
            _ => String::new(),
        };
        let seen: Vec<String> = known()
            .iter()
            .map(|known| {
                let found = finding(known.reason);
                format!(
                    "{} {:?}/{:?}/{:?} \"{}\"{}",
                    found.rule,
                    found.category,
                    found.severity,
                    found.confidence,
                    found.reason,
                    numbers(known.rule)
                )
            })
            .collect();
        let pinned = [
            "net.rate.bytes@1 Network/Low/Medium \"sent more data than a game client does\"",
            "net.rate.remote@1 Network/Low/Medium \"fired remote events faster than a game client does\"",
            "net.rate.chat@1 Network/Low/Medium \"sent chat messages too fast\"",
            "net.rate.console@1 Network/Low/Medium \"sent console commands too fast\"",
            "net.rate.stream@1 Network/Low/Medium \"asked for parts of the world too fast\"",
            "net.rate.datagram@1 Network/Low/Medium \"sent motion faster than a game client does\"",
            "net.remote.backlog@1 Network/Low/High \"asked a RemoteFunction more questions than a game client does\"",
            "net.protocol.unreadable@1 Protocol/Medium/Certain \"sent a message the server can't read\"",
            "net.protocol.server-only@1 Protocol/Medium/Certain \"sent a message only the server sends\"",
            "net.movement.speed@1 Movement/Medium/Medium \"moved its character faster than it can go\" burst=0.25 slack=2",
            "net.movement.wall@3 Movement/Medium/Medium \"moved its character through a wall\" depth=0.3 shallow=0.25 skips=4 at=root+probes still=2 placed=8",
            "net.movement.air@1 Movement/Medium/Medium \"kept its character in the air\" reach=1.5 grace=0.3 slack=2 gravity=196.2",
            "net.movement.seat@1 Movement/Low/Medium \"claimed a seat it can't sit in\" reach=6",
            "net.physics.part-speed@1 Physics/Medium/Medium \"moved a part faster than physics does\" burst=0.25 slack=2",
            "net.physics.part-wall@1 Physics/Medium/Medium \"moved a part through a wall\" depth=0.3 shallow=0.25 skips=4",
        ];
        assert_eq!(seen, pinned, "a rule changed: raise its version");
        for known in known() {
            let catalogued = axcenity_shield::engine_rule(known.rule).expect("catalogued");
            assert_eq!(catalogued.category, known.category, "{}", known.rule);
            assert_eq!(rule_name(known.reason), known.rule);
        }
        assert_eq!(rule_name("did something new"), "net.flag");
    }

    #[test]
    fn the_flags_scripts_see_are_unchanged() {
        // `PlayerFlagged`'s reasons are a script API: Shield doesn't
        // reword them.
        assert_eq!(
            finding(TOO_FAST).reason,
            "moved its character faster than it can go"
        );
        assert_eq!(
            finding(Traffic::Chat.reason()).reason,
            "sent chat messages too fast"
        );
    }
}
