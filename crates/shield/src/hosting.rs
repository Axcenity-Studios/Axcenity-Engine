//! Hosting requirements (Shield Phase 3): who a policy lets join. The host
//! knows how each joining player reached it and whether their identity was
//! proved; [`Requirements::check_join`] says whether that's enough. Moving
//! characters on the server is the host's to do (`net` sets
//! `Players.CharacterAuthority`), since it's about the World, not a join.

use serde::{Deserialize, Serialize};

use crate::event::Category;
use crate::policy::Requirements;

/// The rule a join refused for its connection is recorded under.
pub const JOIN_UNSECURED: &str = "shield.join.unsecured";
/// The rule a join refused for an unproved identity is recorded under.
pub const JOIN_UNVERIFIED: &str = "shield.join.unverified";
/// The rule a join refused for its game content is recorded under
/// (Phase 7).
pub const JOIN_CONTENT: &str = "shield.join.content";
/// The rule a player let in with other game content than the host's is
/// recorded under (Phase 7, `matching_content: "record"`).
pub const CONTENT_DIFFERS: &str = "shield.content.differs";

/// How a joining player's game content compares with the host's (Phase
/// 7): a hash of the game's scripts and data as each end loaded them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentMatch {
    /// The same, or a player in the host's own process.
    Same,
    /// Another hash: an edited or another build of the game.
    Different,
    /// The player sent none: an engine before Phase 7, or a device that
    /// left it out.
    Missing,
    /// The host has no hash of its own to compare with.
    Unchecked,
}

/// What a policy does about a player whose content isn't the host's
/// (`requirements.matching_content`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ContentCheck {
    /// Nothing (Standard: as before Shield).
    #[default]
    Off,
    /// Let them in and keep it as evidence (Enhanced).
    Record,
    /// Refuse them, with why (Strict).
    Require,
}

impl ContentCheck {
    /// How `shield.json` names it.
    pub fn name(self) -> &'static str {
        match self {
            ContentCheck::Off => "off",
            ContentCheck::Record => "record",
            ContentCheck::Require => "require",
        }
    }

    pub fn from_name(name: &str) -> Option<ContentCheck> {
        [
            ContentCheck::Off,
            ContentCheck::Record,
            ContentCheck::Require,
        ]
        .into_iter()
        .find(|check| check.name() == name)
    }
}

/// How a joining player reached the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// In the host's own process (the editor's Play, tests): the host.
    Host,
    /// Steam Networking Sockets: encrypted, the account authenticated.
    Steam,
    /// A connect token from the host's token port, then encrypted packets
    /// (MP4), directly or through the relay.
    Secured,
    /// Unsecured, from this computer or a local network address.
    LocalNetwork,
    /// Unsecured, from the internet or through the relay.
    Internet,
}

/// What the host knows of a joining player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JoinFacts {
    pub link: Link,
    /// Whether their `UserId` was proved: by their key, by Steam, or by
    /// being in the host's process.
    pub verified: bool,
    /// Their game content against the host's (Phase 7).
    pub content: ContentMatch,
}

/// Why a join was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinRefusal {
    /// [`JOIN_UNSECURED`], [`JOIN_UNVERIFIED`], [`JOIN_CONTENT`] or
    /// [`CONTENT_DIFFERS`] (a note, not a refusal).
    pub rule: &'static str,
    pub category: Category,
    /// The reason the player's device shows.
    pub to_player: String,
    /// What the host logs, after the player's name.
    pub for_host: String,
}

impl Requirements {
    /// Whether a player who reached the host as `facts` says may join:
    /// `None` lets them in.
    pub fn check_join(&self, facts: &JoinFacts) -> Option<JoinRefusal> {
        if self.secure_connections && facts.link == Link::Internet {
            return Some(JoinRefusal {
                rule: JOIN_UNSECURED,
                category: Category::Network,
                to_player: "This game only takes secured connections from outside the host's \
                            local network, and this server isn't secured."
                    .to_owned(),
                for_host: "an unsecured connection from outside the local network \
                           (Shield's secure_connections)"
                    .to_owned(),
            });
        }
        if self.verified_identity && !facts.verified {
            return Some(JoinRefusal {
                rule: JOIN_UNVERIFIED,
                category: Category::Identity,
                to_player: "This game only takes players whose identity is proved: join with \
                            its join link or through Steam, with the same Axcenity version."
                    .to_owned(),
                for_host: "nothing proved who they are (Shield's verified_identity)".to_owned(),
            });
        }
        if self.matching_content == ContentCheck::Require {
            return content_finding(facts.content, JOIN_CONTENT, true);
        }
        None
    }

    /// What to keep as evidence about a player these requirements let in
    /// (Phase 7): their content, when the policy records it and it isn't
    /// the host's.
    pub fn note_join(&self, facts: &JoinFacts) -> Option<JoinRefusal> {
        if self.matching_content == ContentCheck::Record {
            return content_finding(facts.content, CONTENT_DIFFERS, false);
        }
        None
    }

    /// What these requirements make a host do, in words, for its log.
    pub fn in_words(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.secure_connections {
            out.push("refusing unsecured joins from outside the local network");
        }
        if self.verified_identity {
            out.push("refusing players whose identity nothing proved");
        }
        if self.server_moved_characters {
            out.push("moving players' characters on the server");
        }
        match self.matching_content {
            ContentCheck::Off => {}
            ContentCheck::Record => {
                out.push("noting players whose game content isn't the server's");
            }
            ContentCheck::Require => {
                out.push("refusing players whose game content isn't the server's");
            }
        }
        out
    }
}

/// Why a player whose game content a rule bundle lists as a known-bad
/// build is refused (Phase 10), whatever `matching_content` says; `why`
/// is the bundle's reason.
pub fn blocked_build(why: &str) -> JoinRefusal {
    JoinRefusal {
        rule: JOIN_CONTENT,
        category: Category::Integrity,
        to_player: "Your copy of this game is a known-bad build this server refuses: download \
                    the game again from where it's published."
            .to_owned(),
        for_host: format!("their game is a known-bad build: {why} (Shield rule bundle)"),
    }
}

/// What a content that isn't the host's is kept as, worded for each end.
fn content_finding(
    content: ContentMatch,
    rule: &'static str,
    refused: bool,
) -> Option<JoinRefusal> {
    let (to_player, for_host) = match content {
        ContentMatch::Same | ContentMatch::Unchecked => return None,
        ContentMatch::Different => (
            "Your copy of this game isn't the one the server runs: its files were changed, \
             or it's another build. Download the game again, or update it.",
            "their game's files aren't the server's (an edited copy or another build)",
        ),
        ContentMatch::Missing => (
            "This game needs a newer Axcenity that says which build of the game you have: \
             update the game.",
            "their device didn't say which build of the game it runs (an older engine, or \
             one that left it out)",
        ),
    };
    Some(JoinRefusal {
        rule,
        category: Category::Integrity,
        to_player: if refused {
            to_player.to_owned()
        } else {
            String::new()
        },
        for_host: if refused {
            format!("{for_host} (Shield's matching_content)")
        } else {
            for_host.to_owned()
        },
    })
}
