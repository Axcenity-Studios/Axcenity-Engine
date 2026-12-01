//! Hosting requirements (Shield Phase 3): who a policy lets join. The host
//! knows how each joining player reached it and whether their identity was
//! proved; [`Requirements::check_join`] says whether that's enough. Moving
//! characters on the server is the host's to do (`net` sets
//! `Players.CharacterAuthority`), since it's about the World, not a join.

use crate::event::Category;
use crate::policy::Requirements;

/// The rule a join refused for its connection is recorded under.
pub const JOIN_UNSECURED: &str = "shield.join.unsecured";
/// The rule a join refused for an unproved identity is recorded under.
pub const JOIN_UNVERIFIED: &str = "shield.join.unverified";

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
}

/// Why a join was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JoinRefusal {
    /// [`JOIN_UNSECURED`] or [`JOIN_UNVERIFIED`].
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
        out
    }
}
