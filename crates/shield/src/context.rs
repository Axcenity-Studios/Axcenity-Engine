//! Who a security event is about, and the session it happened in.

use serde::{Deserialize, Serialize};

/// How a player's identity was established, from strongest to weakest.
/// An enforcement action on an identity is only as lasting as this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Identity {
    /// The host's own player, or one in the same process (editor Play):
    /// what it says is what the host says.
    Host,
    /// A Steam account Steam authenticated on the connection.
    Steam,
    /// A per-install key that proved the `UserId` on this server (R21.3).
    /// A player can make a new key, and so a new `UserId`.
    Key,
    /// Nothing proved: an unsecured game, or an engine without a key.
    Unverified,
}

/// A player as Shield knows them.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlayerRef {
    /// The host's number for their connection (a `Peer` id).
    pub connection: u32,
    pub user_id: u64,
    pub name: String,
    pub identity: Identity,
}

/// Who runs the authority.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hosting {
    /// `axcenity-server`.
    Dedicated,
    /// A player's game is the server (single-player, `--host`, Steam
    /// lobbies). Its host can change anything: Shield protects them from
    /// joining players, not the other way round.
    Listen,
    /// The editor's Play.
    EditorPlay,
    #[default]
    Unknown,
}

/// How players reach the authority.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    /// Connect tokens from the TLS token port, then encrypted netcode
    /// packets with a replay window (MP4).
    Secured,
    /// Steam Networking Sockets: encrypted, the account authenticated.
    Steam,
    /// `--host --lan` or `--insecure`: nothing encrypted or proved.
    Unsecured,
    /// In the same process.
    #[default]
    Loopback,
}

impl Transport {
    /// Whether packets are authenticated and players' identities can be
    /// proved.
    pub fn is_authenticated(self) -> bool {
        matches!(self, Transport::Secured | Transport::Steam)
    }
}

/// The session events belong to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionRef {
    /// Chosen by the host when it starts hosting, unique enough to tell
    /// its sessions apart in stored evidence.
    pub id: String,
    pub hosting: Hosting,
    pub transport: Transport,
}

impl SessionRef {
    pub fn new(id: &str, hosting: Hosting, transport: Transport) -> SessionRef {
        SessionRef {
            id: id.to_owned(),
            hosting,
            transport,
        }
    }
}
