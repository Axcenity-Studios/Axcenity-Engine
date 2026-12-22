//! The editor's Axcenity sign-in, kept between runs.
//!
//! Like Collaborate's GitHub token ([`axcenity_repo::credentials`]), the
//! token lives in **Git's own credential store**, under the Hub's host
//! (`axcenity.com`): the operating system's keychain on a usual install,
//! never a file Axcenity writes. Where Git keeps nothing, it lasts this run.

use std::sync::Arc;

use axcenity_repo::Secret;
use axcenity_repo::credentials::{Credential, CredentialStore, Stored};

/// A signed-in account on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub username: String,
    pub token: Secret,
}

/// The host part of `base` (`https://axcenity.com:8443/x` → `axcenity.com:8443`).
pub fn host_of(base: &str) -> String {
    let rest = base.split_once("://").map_or(base, |(_, rest)| rest);
    rest.split('/').next().unwrap_or(rest).to_owned()
}

/// Where the account for one Hub is kept.
pub struct Accounts {
    host: String,
    store: Arc<dyn CredentialStore>,
}

impl Accounts {
    pub fn new(base: &str, store: Arc<dyn CredentialStore>) -> Accounts {
        Accounts {
            host: host_of(base),
            store,
        }
    }

    /// The account signed in on this computer, if any.
    pub fn load(&self) -> Option<Account> {
        let credential = self.store.get(&self.host)?;
        (!credential.secret.is_empty()).then_some(Account {
            username: credential.username,
            token: credential.secret,
        })
    }

    /// Keeps `account`; says whether it outlasts this run.
    pub fn save(&self, account: &Account) -> Stored {
        self.store.put(
            &self.host,
            &Credential {
                username: account.username.clone(),
                secret: account.token.clone(),
            },
        )
    }

    pub fn forget(&self) {
        self.store.remove(&self.host);
    }
}
