//! The engine's own network checks as Axcenity Shield rules: each reason a
//! player is flagged for (MP3's budgets and unreadable messages, MP3b's
//! movement checks, EA07's seats and NetworkFunction backlogs) has a rule
//! name, a category, a severity and how sure the check is, so its
//! evidence says what found it. `Players.PlayerFlagged` still gets the
//! reason in words.

use axcenity_core::{InstanceId, World};
use axcenity_shield::{Arg, Category, Confidence, Finding, RuleId, Severity, Traffic};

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

/// The finding for a flag with `reason`. A reason no rule has (a new
/// check that forgot to add one here) is still recorded, as `net.flag`.
pub(crate) fn finding(reason: &str) -> Finding {
    match known().into_iter().find(|known| known.reason == reason) {
        Some(known) => Finding::new(
            RuleId::new(known.rule, 1),
            known.category,
            known.severity,
            known.confidence,
            reason,
        ),
        None => Finding::new(
            RuleId::new("net.flag", 1),
            Category::Custom,
            Severity::Low,
            Confidence::Medium,
            reason,
        ),
    }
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
