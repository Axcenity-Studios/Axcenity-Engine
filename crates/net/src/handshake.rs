//! The join handshake and the roster messages, on the reliable-ordered
//! channel.
//!
//! A joining player's first message is [`Message::Hello`]: the network
//! protocol, the game and its version, the player's name and the password.
//! The host answers [`Message::Welcome`] (the player's id and name, and
//! everyone in the game) or [`Message::Refused`] with why, and says so
//! itself. Then [`Message::Joined`] and [`Message::Left`] keep everyone's
//! roster the same. The game itself follows (Phase 64): the player's
//! [`Message::Snapshot`], each frame's [`Message::Update`] (see
//! `replicate`), and [`Message::Remote`] for RemoteEvents and
//! RemoteFunctions both ways.
//!
//! `Hello` and `Refused` must stay readable by every later engine, so a
//! newer one can still say why it refuses: they always go as the JSON they
//! were from the start (a [`Greeting`]). Every other message goes as
//! postcard (compact binary serde, roadmap M7) after a [`POSTCARD`] byte,
//! or, with `AXCENITY_NET_JSON=1` set on the sending end, as JSON after a
//! [`JSON`] byte, to read while debugging. A receiver reads all three.

use std::sync::OnceLock;

use axcenity_core::ClassName;
use serde::{Deserialize, Serialize};

use crate::PROTOCOL_VERSION;
use crate::replicate::Update;
use crate::wire::WireMessage;
use axcenity_shield::{
    Category, JOIN_FULL, JOIN_MISMATCH, JOIN_NOT_A_REQUEST, JOIN_PASSWORD, JOIN_SILENT,
    JOIN_TOO_BIG,
};

/// A player in the game, as every end knows them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Peer {
    /// The host's number for them: 1 is a listen server's own player.
    pub id: u32,
    /// Their Player's name, unique in the game.
    pub name: String,
    /// The name they joined with (their Player's `DisplayName`).
    pub display_name: String,
    /// Their install's identity (their Player's `UserId`).
    pub user_id: u64,
}

/// Postcard needs every field written, in order, so no message may skip
/// one or be tagged inside (`#[serde(tag)]`): the variant comes first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Message {
    Hello {
        protocol: u32,
        game: String,
        version: String,
        name: String,
        password: Option<String>,
        /// The player's install's identity (Phase 64); 0 from an engine
        /// before it.
        user_id: u64,
        /// The player's engine's [`class_defaults`] (roadmap M7); 0 from
        /// an engine before it.
        defaults: u64,
        /// The rejoin key the host gave this player last time ([`Message::Welcome`]),
        /// when it lost the connection and joins again; 0 otherwise or from
        /// an engine before multiplayer readiness MP2. A host that knows the
        /// key drops that player's stale connection and lets them back in.
        rejoin: u64,
        /// The game's content hash as this device loaded it
        /// (`axcenity_project::content_hash`, Shield Phase 7); empty when
        /// it has none, or from an engine before it.
        content: String,
        /// On a multi-room server, the room asked for
        /// ([`crate::rooms::RoomRequest::from_text`]): empty for any room
        /// with a seat, `new`, or a room's ID. Other hosts ignore it.
        room: String,
    },
    Welcome {
        you: Peer,
        players: Vec<Peer>,
        /// A secret only this player and the host know, to rejoin with
        /// after losing the connection (MP2).
        rejoin: u64,
    },
    Refused {
        reason: String,
    },
    Joined {
        player: Peer,
    },
    Left {
        id: u32,
    },
    /// The server's world, for a player who just joined, and which of its
    /// Players is theirs (a network ID).
    Snapshot {
        you: u64,
        update: Update,
    },
    /// What changed in the server's world this frame.
    Update {
        update: Update,
    },
    /// A RemoteEvent or RemoteFunction message.
    Remote {
        message: WireMessage,
    },
    /// Every part the player's device now moves besides their character
    /// (Phase 66), as network IDs.
    Ownership {
        parts: Vec<u64>,
    },
    /// Where the server has the player's character: their device moved it
    /// further than it may, or a server Script moved it.
    Correction {
        update: Update,
    },
    /// A chat message the player sent (Phase 67).
    Chat {
        text: String,
    },
    /// A chat message for everyone, from a Player (a network ID), or 0 for
    /// a system message.
    ChatLine {
        player: u64,
        text: String,
    },
    /// A line the player typed in their Game Console for the
    /// server's commands (Phase 71).
    Console {
        line: String,
    },
    /// A player's `RequestStreamAroundAsync`: send what's around
    /// `position` before the player's teleport (Phase 80).
    StreamAround {
        request: u64,
        position: [f32; 3],
    },
    /// The answer to [`Message::StreamAround`]: what's around it has been
    /// sent ahead of this message.
    StreamedAround {
        request: u64,
    },
    /// Chunks of Terrains' landscapes server Scripts changed (scripting
    /// coverage SC3), as they are now.
    TerrainPatch {
        chunks: Vec<crate::terrain_sync::WireTerrainChunk>,
    },
    /// Part of a join snapshot too big for one message (engineering audit
    /// EA07-14): Instance changes, in order, that the [`Message::Snapshot`]
    /// following them comes after. The device holds them until it does.
    SnapshotPart {
        update: Update,
    },
    /// Item records (AE-01.2) of the containers this player may see that
    /// changed, each whole, after the Instances they're in.
    Items {
        containers: Vec<crate::item_sync::WireContainer>,
    },
    /// A player asks a multi-room server to move them to another room on
    /// the same connection (`Network::move_to_room`).
    TransferRoom {
        to: crate::rooms::RoomRequest,
    },
    /// The multi-room server put this connection in this room (sent ahead
    /// of the room's `Welcome`), so a rejoin asks for it again.
    InRoom {
        room: String,
        name: String,
    },
    /// The player left their room for this one: the device greets again
    /// (a new `Hello` on the same connection) and the room's `Welcome` and
    /// snapshot follow, as at a join.
    Transferred {
        room: String,
        name: String,
    },
    /// The move asked for can't be made, and why; the player stays.
    TransferRefused {
        reason: String,
    },
    /// Join this server instead (a join link): the device leaves and joins
    /// it with a token of its own, so its host checks the game as usual.
    Redirect {
        link: String,
    },
    /// Sounds and particle bursts the server's Scripts started this
    /// frame (`crate::effects`), after the frame's Instances. Last, so an
    /// engine from before it skips it.
    Effects {
        sounds: Vec<crate::effects::WireSound>,
        emits: Vec<(u64, u32)>,
    },
}

/// The first byte of a postcard message.
const POSTCARD: u8 = 1;
/// The first byte of a JSON message (`AXCENITY_NET_JSON=1`).
const JSON: u8 = 2;

/// `Hello` and `Refused` as every engine since Phase 63 sends them: a JSON
/// object whose `"type"` is the message (so the first byte is `{`).
#[derive(Serialize, Deserialize)]
#[serde(tag = "type")]
enum Greeting {
    Hello {
        protocol: u32,
        game: String,
        version: String,
        name: String,
        password: Option<String>,
        #[serde(default)]
        user_id: u64,
        #[serde(default)]
        defaults: u64,
        #[serde(default)]
        rejoin: u64,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        content: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        room: String,
    },
    Refused {
        reason: String,
    },
}

/// Whether this end sends JSON (`AXCENITY_NET_JSON=1`), read once.
fn sends_json() -> bool {
    static JSON_WIRE: OnceLock<bool> = OnceLock::new();
    *JSON_WIRE.get_or_init(|| std::env::var_os("AXCENITY_NET_JSON").is_some_and(|v| v == "1"))
}

impl Message {
    pub fn to_bytes(&self) -> Vec<u8> {
        self.encode(sends_json())
    }

    /// The message on the wire, as JSON when `json` (besides the greetings,
    /// which always are).
    pub(crate) fn encode(&self, json: bool) -> Vec<u8> {
        let greeting = match self {
            Message::Hello {
                protocol,
                game,
                version,
                name,
                password,
                user_id,
                defaults,
                rejoin,
                content,
                room,
            } => Some(Greeting::Hello {
                protocol: *protocol,
                game: game.clone(),
                version: version.clone(),
                name: name.clone(),
                password: password.clone(),
                user_id: *user_id,
                defaults: *defaults,
                rejoin: *rejoin,
                content: content.clone(),
                room: room.clone(),
            }),
            Message::Refused { reason } => Some(Greeting::Refused {
                reason: reason.clone(),
            }),
            _ => None,
        };
        if let Some(greeting) = greeting {
            return serde_json::to_vec(&greeting).expect("greetings always serialize");
        }
        if json {
            let mut bytes = vec![JSON];
            serde_json::to_writer(&mut bytes, self).expect("messages always serialize");
            bytes
        } else {
            postcard::to_extend(self, vec![POSTCARD]).expect("messages always serialize")
        }
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Message> {
        match bytes.split_first()? {
            (b'{', _) => Some(match serde_json::from_slice(bytes).ok()? {
                Greeting::Hello {
                    protocol,
                    game,
                    version,
                    name,
                    password,
                    user_id,
                    defaults,
                    rejoin,
                    content,
                    room,
                } => Message::Hello {
                    protocol,
                    game,
                    version,
                    name,
                    password,
                    user_id,
                    defaults,
                    rejoin,
                    content,
                    room,
                },
                Greeting::Refused { reason } => Message::Refused { reason },
            }),
            (&POSTCARD, body) => postcard::from_bytes(body).ok(),
            (&JSON, body) => serde_json::from_slice(body).ok(),
            _ => None,
        }
    }
}

/// A fingerprint of every class's default properties in this engine
/// (FNV-1a over their names and values). A replica makes each Instance
/// with these and is sent only what differs (roadmap M7), so a player
/// whose engine has other defaults is refused rather than shown a
/// different world. The same on every machine for the same engine source.
pub fn class_defaults() -> u64 {
    static DEFAULTS: OnceLock<u64> = OnceLock::new();
    *DEFAULTS.get_or_init(|| {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut add = |bytes: &[u8]| {
            for &byte in bytes.iter().chain(&[0]) {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        };
        for class in ClassName::ALL {
            add(class.as_str().as_bytes());
            let mut properties = class.default_properties();
            properties.sort_unstable_by_key(|(name, _)| *name);
            for (name, value) in properties {
                add(name.as_bytes());
                add(format!("{value:?}").as_bytes());
            }
        }
        hash
    })
}

/// Which game this is, as the handshake compares it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameInfo {
    /// The project's name.
    pub name: String,
    /// The game's version (`version` in `axcenity.json`).
    pub version: String,
}

/// Why a host turns a player away, worded for each end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The rule it's kept as evidence under (Shield Phase 4): one of
    /// `axcenity_shield::PROTOCOL_RULES`.
    pub rule: &'static str,
    /// Sent to the player: their `ConnectionFailed` reason.
    pub to_player: String,
    /// What the host logs.
    pub for_host: String,
}

impl Refusal {
    /// What kind of thing it's evidence of.
    pub fn category(&self) -> Category {
        match self.rule {
            JOIN_PASSWORD => Category::Identity,
            JOIN_FULL => Category::Network,
            _ => Category::Protocol,
        }
    }

    /// Whether it counts towards cooling its address off (Phase 4): every
    /// refusal but a full game, which an honest player can meet again
    /// and again.
    pub fn counts_against_address(&self) -> bool {
        self.rule != JOIN_FULL
    }

    /// A connection that never said who it was, dropped after
    /// `HANDSHAKE_TIMEOUT`.
    pub fn silent() -> Refusal {
        Refusal {
            rule: JOIN_SILENT,
            to_player: "The server didn't hear a join request in time.".to_owned(),
            for_host: "dropped a connection that never said who it was".to_owned(),
        }
    }
}

/// Whether `given` is the password a host `wanted` (any, when it wants
/// none). The bytes are compared in a time that doesn't depend on where
/// they first differ, so timing answers can't spell the password out.
pub fn password_matches(wanted: Option<&str>, given: Option<&str>) -> bool {
    let Some(wanted) = wanted else {
        return true;
    };
    let Some(given) = given else {
        return false;
    };
    let given = given.as_bytes();
    let wanted = wanted.as_bytes();
    let differ = wanted
        .iter()
        .zip(given)
        .fold(0u8, |differ, (a, b)| differ | (a ^ b));
    std::hint::black_box(differ) == 0 && wanted.len() == given.len()
}

/// What a host lets in.
pub struct Admission<'a> {
    pub game: &'a GameInfo,
    pub password: Option<&'a str>,
    /// Players in the game now, the host's own among them.
    pub players: usize,
    pub max_players: usize,
}

/// The most bytes a join request may take: a real one is a few hundred.
pub const MAX_HELLO_BYTES: usize = 4096;
/// The most characters a player's name may have, once cleaned
/// ([`clean_name`]).
pub const MAX_NAME_CHARS: usize = 32;
/// The most bytes a join password may have.
pub const MAX_PASSWORD_BYTES: usize = 128;

/// A name as a player asked for it, without what could make it look like
/// another player's or forge a log line: control characters (newlines,
/// tabs), zero-width characters, and the marks that turn text right to
/// left. Spaces at either end go too. (EA07-7)
pub fn clean_name(name: &str) -> String {
    let hidden = |c: char| {
        c.is_control()
            || matches!(
                c,
                '\u{00AD}'
                    | '\u{061C}'
                    | '\u{180E}'
                    | '\u{200B}'..='\u{200F}'
                    | '\u{202A}'..='\u{202E}'
                    | '\u{2060}'..='\u{2069}'
                    | '\u{FEFF}'
            )
    };
    name.chars()
        .filter(|&c| !hidden(c))
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Whether a join request of `size` bytes is within bounds: its name (once
/// cleaned) and password not too long, and the whole not too big. Checked
/// before [`admit`], so nothing longer reaches the host's log.
pub fn check_bounds(hello: Option<&Message>, size: usize) -> Result<(), Refusal> {
    if let Some(Message::Hello { name, password, .. }) = hello {
        let length = clean_name(name).chars().count();
        if length > MAX_NAME_CHARS {
            return Err(Refusal {
                rule: JOIN_TOO_BIG,
                to_player: format!("That name is too long: {MAX_NAME_CHARS} characters at most."),
                for_host: format!("refused a player whose name has {length} characters"),
            });
        }
        if password
            .as_ref()
            .is_some_and(|password| password.len() > MAX_PASSWORD_BYTES)
        {
            return Err(Refusal {
                rule: JOIN_TOO_BIG,
                to_player: format!(
                    "That password is too long: {MAX_PASSWORD_BYTES} bytes at most."
                ),
                for_host: "refused a player with a password too long".to_owned(),
            });
        }
    }
    if size > MAX_HELLO_BYTES {
        return Err(Refusal {
            rule: JOIN_TOO_BIG,
            to_player: "The join request is too big.".to_owned(),
            for_host: format!("refused a join request of {size} bytes"),
        });
    }
    Ok(())
}

/// Whether the host takes the player whose first message was `hello`
/// (`None` when it couldn't be read).
pub fn admit(hello: Option<&Message>, admission: &Admission) -> Result<(), Refusal> {
    let Some(Message::Hello {
        protocol,
        game,
        version,
        password,
        defaults,
        ..
    }) = hello
    else {
        return Err(Refusal {
            rule: JOIN_NOT_A_REQUEST,
            to_player: "The server didn't understand the join request.".to_owned(),
            for_host: "refused a player whose first message wasn't a join request".to_owned(),
        });
    };
    let ours = admission.game;
    if *protocol != PROTOCOL_VERSION {
        return Err(Refusal {
            rule: JOIN_MISMATCH,
            to_player: format!(
                "The server uses network protocol {PROTOCOL_VERSION} and you use {protocol}: \
                 play the game with the same Axcenity version."
            ),
            for_host: format!(
                "refused a player using network protocol {protocol}; this server uses \
                 {PROTOCOL_VERSION}"
            ),
        });
    }
    if *defaults != class_defaults() {
        return Err(Refusal {
            rule: JOIN_MISMATCH,
            to_player: "The server's Axcenity makes Instances with other defaults than yours: \
                        play the game with the same Axcenity version."
                .to_owned(),
            for_host: "refused a player whose Axcenity has other class defaults".to_owned(),
        });
    }
    if *game != ours.name {
        return Err(Refusal {
            rule: JOIN_MISMATCH,
            to_player: format!("The server runs \"{}\", not \"{game}\".", ours.name),
            for_host: format!(
                "refused a player of another game, \"{}\"",
                game.escape_debug()
            ),
        });
    }
    if *version != ours.version {
        return Err(Refusal {
            rule: JOIN_MISMATCH,
            to_player: format!(
                "Version mismatch: the server runs version {} of \"{}\" and you have version \
                 {version}.",
                ours.version, ours.name
            ),
            for_host: format!(
                "refused a player with version {} of \"{}\": this server runs version {}",
                version.escape_debug(),
                ours.name,
                ours.version
            ),
        });
    }
    if !password_matches(admission.password, password.as_deref()) {
        let to_player = if password.is_none() {
            "This game needs a password."
        } else {
            "Wrong password."
        };
        return Err(Refusal {
            rule: JOIN_PASSWORD,
            to_player: to_player.to_owned(),
            for_host: "refused a player with the wrong password".to_owned(),
        });
    }
    if admission.players >= admission.max_players {
        return Err(Refusal {
            rule: JOIN_FULL,
            to_player: format!(
                "The game is full ({} of {} players).",
                admission.players, admission.max_players
            ),
            for_host: format!(
                "refused a player: the game is full ({} of {})",
                admission.players, admission.max_players
            ),
        });
    }
    Ok(())
}

/// `wanted`, or with a number after it when another player has it already:
/// a second `Player` is `Player2`.
pub fn unique_name<'a>(wanted: &str, taken: impl Iterator<Item = &'a str> + Clone) -> String {
    let wanted = match wanted.trim() {
        "" => "Player",
        name => name,
    };
    let free = |name: &str| !taken.clone().any(|other| other == name);
    if free(wanted) {
        return wanted.to_owned();
    }
    (2..)
        .map(|n| format!("{wanted}{n}"))
        .find(|name| free(name))
        .expect("some number is free")
}
