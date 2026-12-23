//! Signed builds (Axcenity Shield Phase 7): a developer's key signs a
//! game's content hash (`axcenity_project::content_hash`) when Build Game
//! packs it, and whoever loads the game checks the signature.
//!
//! The key is an Ed25519 key pair kept outside every project
//! ([`DEVELOPER_KEY_FILE`] in the saves folder, readable only by its owner
//! on Linux and macOS), made the first time a build is signed. The
//! signature is [`SIGNATURE_FILE`] at the game's root: the hash, the public
//! key and the signature, in hex. It isn't covered by the hash itself (the
//! hash covers no file at the root but the game's own).
//!
//! What a signature shows: the game's scripts and data are the ones the
//! key's owner built. Anyone can make a key, so it means something only
//! when you know whose key to expect (`axcenity-server
//! --require-signed-by`). Removing the file makes a game unsigned, not
//! signed by someone else.

use axcenity_platform::fs;
use std::io;
use std::path::Path;

use ring::rand::SystemRandom;
use ring::signature::{self, Ed25519KeyPair, KeyPair};
use serde::{Deserialize, Serialize};

use crate::identity::{from_hex, hex, write_private};

/// The developer's key pair, in the saves folder.
pub const DEVELOPER_KEY_FILE: &str = "developer-key.p8";
/// A signed game's signature, at its root.
pub const SIGNATURE_FILE: &str = "content-signature.json";
/// The fewest hex digits of a key that name it (a key's fingerprint).
pub const FINGERPRINT_DIGITS: usize = 16;
/// What a signature signs, before the content hash.
const SIGNED_CONTEXT: &[u8] = b"axcenity-game-content-v1\0";
const SIGNATURE_VERSION: u32 = 1;
/// The most bytes a signature file may have: a real one is about 300.
const MOST_SIGNATURE_BYTES: u64 = 4096;

/// A developer's signing key.
pub struct DeveloperKey {
    pair: Ed25519KeyPair,
}

impl DeveloperKey {
    /// The key kept in `folder`, made and kept there the first time. A key
    /// that can't be kept is an error: builds signed with it could never
    /// be matched again.
    pub fn load_or_create(folder: &Path) -> io::Result<DeveloperKey> {
        let path = folder.join(DEVELOPER_KEY_FILE);
        match fs::read(&path) {
            Ok(bytes) => {
                let pair = Ed25519KeyPair::from_pkcs8(&bytes).map_err(|_| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("`{}` isn't a developer key", path.display()),
                    )
                })?;
                return Ok(DeveloperKey { pair });
            }
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            Err(_) => {}
        }
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new())
            .map_err(|_| io::Error::other("couldn't make a key"))?;
        fs::create_dir_all(folder)?;
        write_private(&path, pkcs8.as_ref())?;
        let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref())
            .map_err(|_| io::Error::other("couldn't read the key just made"))?;
        Ok(DeveloperKey { pair })
    }

    /// The public key, in hex: what a signature names.
    pub fn public(&self) -> String {
        hex(self.pair.public_key().as_ref())
    }

    /// The first [`FINGERPRINT_DIGITS`] digits of [`Self::public`].
    pub fn fingerprint(&self) -> String {
        fingerprint(&self.public()).to_owned()
    }

    /// The signature file's bytes for a game whose content hash is
    /// `content`.
    pub fn sign(&self, content: &str) -> Vec<u8> {
        let file = SignatureFile {
            format_version: SIGNATURE_VERSION,
            content: content.to_owned(),
            key: self.public(),
            signature: hex(self.pair.sign(&signed(content)).as_ref()),
        };
        let mut bytes = serde_json::to_vec_pretty(&file).expect("plain data");
        bytes.push(b'\n');
        bytes
    }
}

/// A key's fingerprint: the first digits of its hex.
pub fn fingerprint(key: &str) -> &str {
    &key[..key.len().min(FINGERPRINT_DIGITS)]
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SignatureFile {
    format_version: u32,
    content: String,
    key: String,
    signature: String,
}

/// What a game's signature says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signature {
    /// No signature file.
    Unsigned,
    /// Signed by the key `key` (hex), and the files are as signed.
    Signed { key: String },
    /// A signature that doesn't hold, and why.
    Broken(String),
}

impl Signature {
    /// Whether it was signed by the key `expected` names (its hex, or at
    /// least its fingerprint's digits).
    pub fn is_by(&self, expected: &str) -> bool {
        let expected = expected.trim().to_ascii_lowercase();
        matches!(self, Signature::Signed { key }
            if expected.len() >= FINGERPRINT_DIGITS && key.starts_with(&expected))
    }

    /// In words, for a log.
    pub fn describe(&self) -> String {
        match self {
            Signature::Unsigned => "not signed".to_owned(),
            Signature::Signed { key } => format!("signed by developer key {}", fingerprint(key)),
            Signature::Broken(why) => format!("its signature doesn't hold: {why}"),
        }
    }
}

/// Checks the signature of the game in `folder`, whose content hash is
/// `content`.
pub fn check_signature(folder: &Path, content: &str) -> Signature {
    let path = folder.join(SIGNATURE_FILE);
    let bytes = match fs::metadata(&path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Signature::Unsigned,
        Ok(meta) if meta.len() > MOST_SIGNATURE_BYTES => {
            return Signature::Broken("the signature file is too big".to_owned());
        }
        _ => match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => return Signature::Broken(format!("it can't be read: {error}")),
        },
    };
    let Ok(file) = serde_json::from_slice::<SignatureFile>(&bytes) else {
        return Signature::Broken("the signature file isn't one".to_owned());
    };
    if file.format_version != SIGNATURE_VERSION {
        return Signature::Broken(format!(
            "its format_version is {}, and this engine reads {SIGNATURE_VERSION}",
            file.format_version
        ));
    }
    let key = file.key.to_ascii_lowercase();
    let (Some(public), Some(proof)) = (from_hex(&key), from_hex(&file.signature)) else {
        return Signature::Broken("its key or signature isn't hex".to_owned());
    };
    if signature::UnparsedPublicKey::new(&signature::ED25519, public)
        .verify(&signed(&file.content), &proof)
        .is_err()
    {
        return Signature::Broken(format!("the signature isn't key {}'s", fingerprint(&key)));
    }
    if file.content != content {
        return Signature::Broken(format!(
            "key {} signed other files: the game's scripts or data changed since it was signed",
            fingerprint(&key)
        ));
    }
    Signature::Signed { key }
}

fn signed(content: &str) -> Vec<u8> {
    let mut bytes = SIGNED_CONTEXT.to_vec();
    bytes.extend(content.to_ascii_lowercase().as_bytes());
    bytes
}

#[cfg(test)]
mod tests {
    //! Written before the code: a signature holds for the files signed,
    //! and not for edited files, another key's claim, or a damaged file.

    use std::path::PathBuf;

    use super::*;

    const CONTENT: &str = "1111111111111111111111111111111111111111111111111111111111111111";
    const EDITED: &str = "2222222222222222222222222222222222222222222222222222222222222222";

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-signing-{name}-{}",
            axcenity_platform::process_id()
        ));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_developer_key_is_kept_and_signs_the_files_it_was_given() {
        let keys = scratch("keys");
        let key = DeveloperKey::load_or_create(&keys).unwrap();
        let again = DeveloperKey::load_or_create(&keys).unwrap();
        assert_eq!(key.public(), again.public(), "kept, not made again");
        assert_eq!(key.public().len(), 64);
        assert_eq!(key.fingerprint().len(), FINGERPRINT_DIGITS);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(keys.join(DEVELOPER_KEY_FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o077, 0, "only its owner reads it");
        }
        let game = scratch("game");
        assert_eq!(check_signature(&game, CONTENT), Signature::Unsigned);
        fs::write(game.join(SIGNATURE_FILE), key.sign(CONTENT)).unwrap();
        let signature = check_signature(&game, CONTENT);
        assert_eq!(signature, Signature::Signed { key: key.public() });
        assert!(signature.is_by(&key.fingerprint()));
        assert!(signature.is_by(&key.public().to_ascii_uppercase()));
        assert!(
            !signature.is_by(&key.fingerprint()[..8]),
            "too short to name a key"
        );
        assert!(signature.describe().contains(&key.fingerprint()));
        // Files changed since: broken, and it says so.
        let edited = check_signature(&game, EDITED);
        assert!(
            matches!(&edited, Signature::Broken(why) if why.contains("changed since")),
            "{edited:?}"
        );
        assert!(!edited.is_by(&key.public()));
        let _ = fs::remove_dir_all(keys);
        let _ = fs::remove_dir_all(game);
    }

    #[test]
    fn a_signature_that_claims_another_key_or_other_content_doesnt_hold() {
        let ours = DeveloperKey::load_or_create(&scratch("ours")).unwrap();
        let theirs = DeveloperKey::load_or_create(&scratch("theirs")).unwrap();
        let game = scratch("forged");
        // Their signature with our key's name on it.
        let mut file: serde_json::Value = serde_json::from_slice(&theirs.sign(CONTENT)).unwrap();
        file["key"] = serde_json::Value::String(ours.public());
        fs::write(
            game.join(SIGNATURE_FILE),
            serde_json::to_vec(&file).unwrap(),
        )
        .unwrap();
        assert!(matches!(
            check_signature(&game, CONTENT),
            Signature::Broken(_)
        ));
        // Our signature, with the content changed to match edited files.
        let mut file: serde_json::Value = serde_json::from_slice(&ours.sign(CONTENT)).unwrap();
        file["content"] = serde_json::Value::String(EDITED.to_owned());
        fs::write(
            game.join(SIGNATURE_FILE),
            serde_json::to_vec(&file).unwrap(),
        )
        .unwrap();
        assert!(matches!(
            check_signature(&game, EDITED),
            Signature::Broken(_)
        ));
        // A damaged file, and a huge one.
        fs::write(game.join(SIGNATURE_FILE), b"{ damaged").unwrap();
        assert!(matches!(
            check_signature(&game, CONTENT),
            Signature::Broken(_)
        ));
        fs::write(game.join(SIGNATURE_FILE), vec![b' '; 10_000]).unwrap();
        assert!(matches!(
            check_signature(&game, CONTENT),
            Signature::Broken(why) if why.contains("too big")
        ));
        // A key file that isn't one is an error, not a new key.
        let bad = scratch("bad-key");
        fs::write(bad.join(DEVELOPER_KEY_FILE), b"not a key").unwrap();
        assert!(DeveloperKey::load_or_create(&bad).is_err());
    }
}
