//! An Axcenity account in the editor: signing in to axcenity.com, and
//! syncing a project folder with the account's private cloud projects.
//!
//! - [`signin`]: the editor shows a short code and opens
//!   `axcenity.com/connect/`; the member approves it there (after their
//!   password or two-factor) and the editor gets an API token of its own.
//! - [`account`]: that token kept between runs in Git's credential store
//!   (the operating system's keychain on a usual install), as GitHub's is.
//! - [`client`]: the Hub's API (`/api/v1/me/`, `/api/v1/cloud/…`) over
//!   [`http::Http`].
//! - [`sync`]: one pass that brings a project folder and its cloud project
//!   together: files changed here go up, files changed on another computer
//!   come down, and a file changed on both keeps this computer's version with
//!   the other beside it. The Hub keeps each file once by its SHA-256, so
//!   only files it doesn't have from this account are uploaded.
//!
//! The Hub's side: its `docs/architecture/cloud.md`.

pub mod account;
pub mod client;
pub mod http;
pub mod scan;
pub mod signin;
pub mod state;
pub mod sync;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

#[cfg(test)]
mod tests;

pub use account::Account;
pub use client::{Client, CloudError, CloudProject, Me, Summary};
pub use sync::{Outcome, Progress, Stage};

/// The Hub the editor signs in to.
pub const HUB_URL: &str = "https://axcenity.com";
/// An environment variable naming another Hub (a development server:
/// `http://127.0.0.1:8000`).
pub const HUB_URL_VAR: &str = "AXCENITY_HUB_URL";

/// The Hub this run uses: [`HUB_URL_VAR`] when set, else [`HUB_URL`].
pub fn hub_url() -> String {
    std::env::var(HUB_URL_VAR)
        .ok()
        .map(|url| url.trim().trim_end_matches('/').to_owned())
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| HUB_URL.to_owned())
}

/// This computer's name, for the Hub to show ("Editor on Paul's PC").
pub fn computer_name() -> String {
    let from_env = ["COMPUTERNAME", "HOSTNAME"]
        .iter()
        .find_map(|name| std::env::var(name).ok());
    let name = from_env
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .or_else(|| {
            std::process::Command::new("hostname")
                .output()
                .ok()
                .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        })
        .unwrap_or_default();
    let name = name.trim();
    if name.is_empty() {
        "this computer".to_owned()
    } else {
        name.chars().take(40).collect()
    }
}
