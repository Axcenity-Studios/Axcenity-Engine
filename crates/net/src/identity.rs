//! Who a joining player is (R21.3, EA07-1, REM-P0-06).
//!
//! A player's `UserId` is a number their install picked
//! (`axcenity_save::user_id`), and before this anyone could say anyone
//! else's: it's on every replica of their Player, and it keys their saved
//! data and `ConsoleService.AllowedUserIds`. Now each install also keeps an
//! Ed25519 key pair ([`PlayerKey`], `player-key.p8` in its data folder).
//! Joining a secured server, the token request (inside TLS) carries the
//! `UserId`, the public key, and a signature over the server certificate's
//! fingerprint and the `UserId` ([`PlayerKey::prove`]), so it can't be replayed to
//! another server. The server checks it and keeps the first key it sees
//! for each `UserId` ([`KeyStore`], trust on first use, per server, as
//! SSH does for hosts). [`identify`] decides the `UserId` a player gets:
//!
//! - A verified claim of a `UserId` that has this key, or none yet: that
//!   `UserId`, verified.
//! - A verified claim of one another key holds: a new `UserId` for this
//!   key, and a line in the host's log.
//! - An unverified claim (an unsecured LAN game, the loopback, or a client
//!   without a key): the `UserId` asked for, unverified, unless a key
//!   holds it already; then a new one.
//! - On a host on Steam, a claim below 2^32 from a player not on Steam
//!   (a Steam account's id) gets a new one, so nobody can pass for a Steam
//!   player.
//!
//! Unverified players can't run console commands. Collaborate's device
//! keys (`collab::identity`) are the same idea for editors; game players
//! keep their own key so a game never needs Collaborate.

use axcenity_platform::fs;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{self, Ed25519KeyPair, KeyPair};

/// The file in a player's data folder that keeps their key pair.
const KEY_FILE: &str = "player-key.p8";
/// The folder in a server's data folder that keeps each `UserId`'s key.
const KEYS_FOLDER: &str = "player-keys";
/// What a proof signs before the fingerprint, so a signature for anything
/// else can't pass for one.
const PROOF_CONTEXT: &[u8] = b"axcenity-join-v1\0";
/// `UserId`s below this are Steam accounts' on a host on Steam.
const STEAM_IDS: u64 = 1 << 32;
/// Lua numbers hold whole numbers exactly up to 2^53.
const LARGEST_ID: u64 = (1 << 53) - 1;

/// An install's key pair.
pub struct PlayerKey {
    pair: Ed25519KeyPair,
}

impl std::fmt::Debug for PlayerKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlayerKey")
            .field("public", &hex(self.public()))
            .finish()
    }
}

impl PlayerKey {
    /// The key kept in `folder`, made and kept there the first time. With
    /// no folder, or one that can't be written, a new key for this run.
    pub fn load_or_create(folder: Option<&Path>) -> Option<PlayerKey> {
        if let Some(path) = folder.map(|folder| folder.join(KEY_FILE))
            && let Ok(bytes) = fs::read(&path)
            && let Ok(pair) = Ed25519KeyPair::from_pkcs8(&bytes)
        {
            return Some(PlayerKey { pair });
        }
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).ok()?;
        if let Some(folder) = folder {
            // Not kept, it's still a fine key for this run.
            let _ = fs::create_dir_all(folder)
                .and_then(|()| write_private(&folder.join(KEY_FILE), pkcs8.as_ref()));
        }
        let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).ok()?;
        Some(PlayerKey { pair })
    }

    pub fn public(&self) -> &[u8] {
        self.pair.public_key().as_ref()
    }

    /// The public key and a signature that this key's owner claims
    /// `user_id` on the server whose certificate has `fingerprint`, in hex.
    pub fn prove(&self, fingerprint: &str, user_id: u64) -> (String, String) {
        let signature = self.pair.sign(&signed(fingerprint, user_id));
        (hex(self.public()), hex(signature.as_ref()))
    }
}

/// Writes a private key only its owner can read, where the system has that.
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(bytes)
    }
    #[cfg(not(unix))]
    {
        fs::write(path, bytes)
    }
}

/// What a proof signs.
fn signed(fingerprint: &str, user_id: u64) -> Vec<u8> {
    let mut bytes = PROOF_CONTEXT.to_vec();
    bytes.extend(fingerprint.to_ascii_lowercase().as_bytes());
    bytes.push(0);
    bytes.extend(user_id.to_le_bytes());
    bytes
}

/// The public key, when `proof` (both hex) signs `user_id` for the server
/// with `fingerprint`.
pub fn verify(key: &str, proof: &str, fingerprint: &str, user_id: u64) -> Option<[u8; 32]> {
    let key: [u8; 32] = from_hex(key)?.try_into().ok()?;
    let proof = from_hex(proof)?;
    signature::UnparsedPublicKey::new(&signature::ED25519, key)
        .verify(&signed(fingerprint, user_id), &proof)
        .ok()?;
    Some(key)
}

/// The key a server first saw for each `UserId`: files in its data folder
/// (`player-keys/<UserId>.key`, hex), or only in memory without one.
#[derive(Default)]
pub struct KeyStore {
    folder: Option<PathBuf>,
    known: HashMap<u64, [u8; 32]>,
}

impl KeyStore {
    /// Keys kept in `data_folder` (a server's), or in memory.
    pub fn in_folder(data_folder: Option<&Path>) -> KeyStore {
        KeyStore {
            folder: data_folder.map(|folder| folder.join(KEYS_FOLDER)),
            known: HashMap::new(),
        }
    }

    fn get(&mut self, user_id: u64) -> Option<[u8; 32]> {
        if let Some(key) = self.known.get(&user_id) {
            return Some(*key);
        }
        let path = self.folder.as_ref()?.join(format!("{user_id}.key"));
        let key: [u8; 32] = from_hex(fs::read_to_string(path).ok()?.trim())?
            .try_into()
            .ok()?;
        self.known.insert(user_id, key);
        Some(key)
    }

    fn put(&mut self, user_id: u64, key: [u8; 32]) {
        self.known.insert(user_id, key);
        if let Some(folder) = &self.folder {
            let _ = fs::create_dir_all(folder)
                .and_then(|()| fs::write(folder.join(format!("{user_id}.key")), hex(&key) + "\n"));
        }
    }
}

/// Who a joining player is, as [`identify`] decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identified {
    pub user_id: u64,
    /// Proved with a key (or by Steam).
    pub verified: bool,
    /// Why they didn't get the `UserId` they asked for, for the host's log.
    pub moved: Option<String>,
}

/// The `UserId` a player who asked for `asked` gets, with the key that
/// proved it (`None` unverified), on a host on Steam or not. See the
/// module notes.
pub fn identify(
    store: &mut KeyStore,
    asked: u64,
    key: Option<[u8; 32]>,
    steam_host: bool,
) -> Identified {
    let moved = |user_id: u64, verified: bool, why: &str| Identified {
        user_id,
        verified,
        moved: Some(format!("asked for UserId {asked}, {why}; given {user_id}")),
    };
    if steam_host && asked < STEAM_IDS {
        return match key {
            Some(key) => moved(own_user_id(store, key), true, "a Steam account's"),
            None => moved(fresh_user_id(), false, "a Steam account's"),
        };
    }
    match (key, store.get(asked)) {
        (Some(key), Some(known)) if key == known => Identified {
            user_id: asked,
            verified: true,
            moved: None,
        },
        (Some(key), None) => {
            store.put(asked, key);
            Identified {
                user_id: asked,
                verified: true,
                moved: None,
            }
        }
        (Some(key), Some(_)) => moved(
            own_user_id(store, key),
            true,
            "which another player's key holds",
        ),
        (None, Some(_)) => moved(
            fresh_user_id(),
            false,
            "which a player's key holds, without that key",
        ),
        (None, None) => Identified {
            user_id: asked,
            verified: false,
            moved: None,
        },
    }
}

/// The `UserId` a key gets when it can't have the one it asked for: one
/// made from the key, so it's the same each time that player joins (and
/// their saved data stays theirs), or a new one if another key holds that.
fn own_user_id(store: &mut KeyStore, key: [u8; 32]) -> u64 {
    let digest = ring::digest::digest(&ring::digest::SHA256, &key);
    let bytes: [u8; 8] = digest.as_ref()[..8].try_into().expect("8 bytes");
    let user_id = in_range(u64::from_le_bytes(bytes));
    let user_id = match store.get(user_id) {
        Some(known) if known != key => fresh_user_id(),
        _ => user_id,
    };
    store.put(user_id, key);
    user_id
}

/// A number made a `UserId` above the Steam accounts' and within what Lua
/// holds.
fn in_range(number: u64) -> u64 {
    STEAM_IDS + number % (LARGEST_ID - STEAM_IDS)
}

/// A new `UserId`, above the Steam accounts' and within what Lua holds.
fn fresh_user_id() -> u64 {
    let mut bytes = [0u8; 8];
    let _ = SystemRandom::new().fill(&mut bytes);
    in_range(u64::from_le_bytes(bytes))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> PlayerKey {
        PlayerKey::load_or_create(None).unwrap()
    }

    #[test]
    fn a_proof_holds_only_for_its_server_and_user_id() {
        let me = key();
        let (public, proof) = me.prove("ab12", 77);
        assert_eq!(
            verify(&public, &proof, "AB12", 77).map(|k| k.to_vec()),
            Some(me.public().to_vec())
        );
        assert_eq!(verify(&public, &proof, "cd34", 77), None, "another server");
        assert_eq!(verify(&public, &proof, "ab12", 78), None, "another UserId");
        let (other, _) = key().prove("ab12", 77);
        assert_eq!(verify(&other, &proof, "ab12", 77), None, "another key");
    }

    #[test]
    fn an_install_keeps_its_key() {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-player-key-{}",
            axcenity_platform::process_id()
        ));
        let _ = fs::remove_dir_all(&folder);
        let first = PlayerKey::load_or_create(Some(&folder)).unwrap();
        let again = PlayerKey::load_or_create(Some(&folder)).unwrap();
        assert_eq!(first.public(), again.public());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_first_key_for_a_user_id_keeps_it() {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-player-keys-{}",
            axcenity_platform::process_id()
        ));
        let _ = fs::remove_dir_all(&folder);
        let mut store = KeyStore::in_folder(Some(&folder));
        let (a, b) = ([1u8; 32], [2u8; 32]);
        // The first join after the upgrade keeps its UserId (and saves).
        let first = identify(&mut store, 500, Some(a), false);
        assert_eq!((first.user_id, first.verified), (500, true));
        assert_eq!(identify(&mut store, 500, Some(a), false), first);
        // Another key asking for it gets another.
        let thief = identify(&mut store, 500, Some(b), false);
        assert_ne!(thief.user_id, 500);
        assert!(thief.verified && thief.moved.is_some());
        // Theirs each time they join, so their saved data stays theirs.
        assert_eq!(
            identify(&mut store, 500, Some(b), false).user_id,
            thief.user_id
        );
        assert_eq!(
            identify(&mut store, thief.user_id, Some(b), false).user_id,
            thief.user_id
        );
        // So does someone without a key; a UserId nobody holds is theirs,
        // unverified.
        let unproved = identify(&mut store, 500, None, false);
        assert_ne!(unproved.user_id, 500);
        assert!(!unproved.verified);
        assert_eq!(
            identify(&mut store, 600, None, false),
            Identified {
                user_id: 600,
                verified: false,
                moved: None
            }
        );
        // Kept on disk: a server that starts again knows it.
        let mut again = KeyStore::in_folder(Some(&folder));
        assert_eq!(identify(&mut again, 500, Some(a), false).user_id, 500);
        assert_ne!(identify(&mut again, 500, Some(b), false).user_id, 500);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn nobody_off_steam_gets_a_steam_accounts_user_id_on_a_steam_host() {
        let mut store = KeyStore::default();
        let claimed = identify(&mut store, 123_456, Some([3u8; 32]), true);
        assert!(claimed.user_id >= STEAM_IDS);
        assert!(claimed.user_id <= LARGEST_ID);
        assert_eq!(
            identify(&mut store, 123_456, Some([3u8; 32]), true),
            claimed
        );
        assert_eq!(
            identify(&mut store, 123_456, Some([3u8; 32]), false).user_id,
            123_456
        );
    }
}
