//! Signed rule bundles (Phase 10): data a server takes in over its game's
//! `shield.json` (rule settings, known-bad builds, revoked developer
//! keys and bans), believed only when the minisign key the server's
//! operator names signed it, and only when it tightens.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::bans::Ban;
use crate::policy::{Policy, RuleSetting};

/// The newest bundle this engine reads.
pub const BUNDLE_FORMAT_VERSION: u32 = 1;
/// How a bundle file's name ends; its signature is beside it, with
/// `.minisig` added.
pub const BUNDLE_EXTENSION: &str = ".shield-rules.json";

/// A rule bundle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleBundle {
    pub format_version: u32,
    pub name: String,
    /// Its publisher's number for this version of it.
    pub version: u32,
    #[serde(default)]
    pub issued_unix_ms: u64,
    /// Settings for rules by name, over the game's.
    #[serde(default)]
    pub rules: BTreeMap<String, RuleSetting>,
    /// Content hashes of known-bad builds, and why.
    #[serde(default)]
    pub blocked_content: BTreeMap<String, String>,
    /// Developer keys (at least their first 16 hex digits) whose
    /// signatures mean nothing now, and why.
    #[serde(default)]
    pub revoked_keys: BTreeMap<String, String>,
    #[serde(default)]
    pub bans: Vec<Ban>,
}

/// Why a bundle isn't taken.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum BundleError {
    #[error("the rule bundle's signature doesn't hold: {0}")]
    Signature(String),
    #[error("the rule bundle doesn't read: {0}")]
    Invalid(String),
    #[error(
        "the rule bundle has format_version {0}, which is newer than this engine reads; update Axcenity"
    )]
    TooNew(u32),
    #[error("the rule bundle \"{name}\" would loosen the game's policy, and a bundle may only tighten it: {}", what.join("; "))]
    Loosens { name: String, what: Vec<String> },
}

/// The most bytes a bundle file may have.
pub const MOST_BUNDLE_BYTES: u64 = 16 * 1024 * 1024;
/// The most characters of a bundle's name.
const MOST_NAME: usize = 100;

impl RuleBundle {
    /// The bundle in `json`, once `signature` (a `.minisig` file's text)
    /// shows that `public_key` (a minisign public key, or its file's
    /// text) signed exactly these bytes.
    pub fn verify(
        json: &[u8],
        signature: &str,
        public_key: &str,
    ) -> Result<RuleBundle, BundleError> {
        let key = public_key.trim();
        let key = minisign_verify::PublicKey::decode(key)
            .or_else(|_| minisign_verify::PublicKey::from_base64(key))
            .map_err(|_| {
                BundleError::Signature(
                    "the key it's checked with isn't a minisign public key".to_owned(),
                )
            })?;
        let signature = minisign_verify::Signature::decode(signature.trim()).map_err(|_| {
            BundleError::Signature("its .minisig file isn't a minisign signature".to_owned())
        })?;
        key.verify(json, &signature, false).map_err(|_| {
            BundleError::Signature(
                "it wasn't signed by that key, or it changed after it was signed".to_owned(),
            )
        })?;
        RuleBundle::parse(json)
    }

    /// Reads a bundle's bytes, after its signature was checked.
    fn parse(json: &[u8]) -> Result<RuleBundle, BundleError> {
        let invalid = |message: String| BundleError::Invalid(message);
        let value: serde_json::Value =
            serde_json::from_slice(json).map_err(|error| invalid(error.to_string()))?;
        let version = value
            .get("format_version")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        if version == 0 {
            return Err(invalid("it has no format_version".to_owned()));
        }
        if version > u64::from(BUNDLE_FORMAT_VERSION) {
            return Err(BundleError::TooNew(
                u32::try_from(version).unwrap_or(u32::MAX),
            ));
        }
        let mut bundle: RuleBundle =
            serde_json::from_value(value).map_err(|error| invalid(error.to_string()))?;
        let name = bundle.name.trim();
        if name.is_empty() || name.chars().count() > MOST_NAME || name.chars().any(char::is_control)
        {
            return Err(invalid(format!(
                "its name must be 1 to {MOST_NAME} characters"
            )));
        }
        bundle.name = name.to_owned();
        let reason_ok = |why: &str| {
            why.chars().count() <= crate::bans::MOST_REASON && !why.chars().any(char::is_control)
        };
        let hex = |text: &str| text.chars().all(|c| c.is_ascii_hexdigit());
        let mut blocked = BTreeMap::new();
        for (content, why) in &bundle.blocked_content {
            if content.len() != 64 || !hex(content) || !reason_ok(why) {
                return Err(invalid(format!(
                    "blocked_content: `{content}` must be a game's content hash (64 hex digits), with a short reason"
                )));
            }
            blocked.insert(content.to_ascii_lowercase(), why.clone());
        }
        bundle.blocked_content = blocked;
        let mut revoked = BTreeMap::new();
        for (key, why) in &bundle.revoked_keys {
            if !(crate::bundle::LEAST_KEY_DIGITS..=64).contains(&key.len())
                || !hex(key)
                || !reason_ok(why)
            {
                return Err(invalid(format!(
                    "revoked_keys: `{key}` must be a developer key, at least its first {LEAST_KEY_DIGITS} hex digits, with a short reason"
                )));
            }
            revoked.insert(key.to_ascii_lowercase(), why.clone());
        }
        bundle.revoked_keys = revoked;
        if bundle.bans.len() > crate::bans::MOST_BANS {
            return Err(invalid(format!(
                "bans: at most {} bans",
                crate::bans::MOST_BANS
            )));
        }
        Ok(bundle)
    }

    /// `policy` with the bundle's rule settings over it, refused when
    /// that would loosen anything.
    pub fn apply(&self, policy: &Policy) -> Result<Policy, BundleError> {
        let mut after = policy.clone();
        for (name, setting) in &self.rules {
            after.rules.insert(name.clone(), *setting);
        }
        after.validate().map_err(|error| {
            BundleError::Invalid(error.to_string().replace("`shield.json`'s", "its"))
        })?;
        let what = crate::editing::weakened(policy, &after);
        if !what.is_empty() {
            return Err(BundleError::Loosens {
                name: self.name.clone(),
                what,
            });
        }
        Ok(after)
    }

    /// Whether it lists `content` as a known-bad build.
    pub fn blocks_content(&self, content: &str) -> bool {
        self.blocked_content
            .contains_key(&content.trim().to_ascii_lowercase())
    }

    /// Why it revokes developer key `key` (hex), if it does.
    pub fn revokes_key(&self, key: &str) -> Option<&str> {
        let key = key.trim().to_ascii_lowercase();
        self.revoked_keys
            .iter()
            .find(|(revoked, _)| key.starts_with(revoked.as_str()))
            .map(|(_, why)| why.as_str())
    }

    /// What it changes over `policy`, in words.
    pub fn changes(&self, policy: &Policy) -> Vec<String> {
        let mut lines = Vec::new();
        for (name, setting) in &self.rules {
            let was_on = policy.rules.get(name).is_none_or(|rule| rule.enabled);
            if setting.enabled != was_on {
                lines.push(format!(
                    "turns {name} {}",
                    if setting.enabled { "on" } else { "off" }
                ));
            }
            let was = policy.flag_every_seconds(name);
            let every = setting
                .flag_every_seconds
                .unwrap_or(crate::policy::DEFAULT_FLAG_EVERY_SECONDS);
            if every != was {
                lines.push(format!(
                    "makes {name} flag at most every {every} s (the game's policy says {was} s)"
                ));
            }
        }
        let count = |n: usize, one: &str, many: &str| {
            if n == 1 {
                format!("1 {one}")
            } else {
                format!("{n} {many}")
            }
        };
        if !self.blocked_content.is_empty() {
            lines.push(format!(
                "refuses {} of the game",
                count(
                    self.blocked_content.len(),
                    "known-bad build",
                    "known-bad builds"
                )
            ));
        }
        if !self.revoked_keys.is_empty() {
            lines.push(format!(
                "won't serve a game signed by {}",
                count(
                    self.revoked_keys.len(),
                    "revoked developer key",
                    "revoked developer keys"
                )
            ));
        }
        if !self.bans.is_empty() {
            lines.push(format!(
                "brings {} (only Steam players' bans in force are taken)",
                count(self.bans.len(), "ban", "bans")
            ));
        }
        lines
    }

    /// Where its bans say they came from.
    pub fn source(&self) -> String {
        format!("rule bundle {} version {}", self.name, self.version)
    }

    /// The bundle at `path` and its signature beside it (`path` with
    /// `.minisig` added), checked with `public_key`. Reads files, so a
    /// host does it when it starts.
    pub fn load(path: &std::path::Path, public_key: &str) -> Result<RuleBundle, BundleError> {
        let unreadable = |what: &std::path::Path, error: std::io::Error| {
            BundleError::Invalid(format!("couldn't read `{}`: {error}", what.display()))
        };
        let size = axcenity_platform::fs::metadata(path)
            .map_err(|e| unreadable(path, e))?
            .len();
        if size > MOST_BUNDLE_BYTES {
            return Err(BundleError::Invalid(format!(
                "`{}` is {size} bytes; a bundle is at most {MOST_BUNDLE_BYTES}",
                path.display()
            )));
        }
        let json = axcenity_platform::fs::read(path).map_err(|e| unreadable(path, e))?;
        let mut signature_path = path.as_os_str().to_owned();
        signature_path.push(".minisig");
        let signature_path = std::path::PathBuf::from(signature_path);
        let signature = axcenity_platform::fs::read_to_string(&signature_path).map_err(|e| {
            BundleError::Signature(format!(
                "its signature `{}` doesn't read: {e}",
                signature_path.display()
            ))
        })?;
        RuleBundle::verify(&json, &signature, public_key)
    }
}

/// The fewest hex digits that name a revoked developer key (a key's
/// fingerprint).
pub const LEAST_KEY_DIGITS: usize = 16;
