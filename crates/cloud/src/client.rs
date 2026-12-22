//! The Hub's API for an editor signed in to an account: who's signed in,
//! the cloud space, cloud projects, their saved states and files.

use std::path::Path;
use std::sync::Arc;

use axcenity_repo::Secret;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::http::{Body, Http, Reply, Request};

/// Why a cloud step failed, in words for the person.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CloudError {
    #[error("couldn't reach axcenity.com: {0}")]
    Offline(String),
    #[error(
        "you're signed out of your Axcenity account, or the editor's sign-in was revoked. Sign in again."
    )]
    SignedOut,
    #[error("that cloud project isn't in your account any more")]
    NotFound,
    #[error("another computer saved this project meanwhile (now at {head})")]
    Conflict { head: u32 },
    #[error("your cloud space is full: {} of {} used. Delete a cloud project on axcenity.com to make room.", size(*used), size(*quota))]
    Full { used: u64, quota: u64 },
    #[error("{message}")]
    Refused { code: String, message: String },
    #[error("{0}")]
    Local(String),
}

/// Bytes in words: "1.5 GB".
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} bytes")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Who's signed in.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Me {
    pub username: String,
    pub name: String,
    #[serde(default)]
    pub profile_url: String,
    pub cloud: Space,
}

/// Space used and allowed, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Space {
    pub used: u64,
    pub quota: u64,
}

/// The account's cloud space and limits.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Summary {
    pub used: u64,
    pub quota: u64,
    pub max_file: u64,
    pub project_count: u32,
    pub project_limit: u32,
    /// Where files go up and down (`…/api/v1/cloud/files/`).
    pub transfer_url: String,
}

/// A cloud project.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct CloudProject {
    pub uid: String,
    pub name: String,
    pub head: u32,
    pub file_count: u64,
    pub size: u64,
    #[serde(default)]
    pub computer: String,
    pub updated: String,
}

/// A file a saved state lists.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, serde::Serialize)]
pub struct RemoteFile {
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

/// The Hub, as one signed-in editor sees it.
#[derive(Clone)]
pub struct Client {
    base: String,
    http: Arc<dyn Http>,
    token: Option<Secret>,
}

impl Client {
    /// The Hub at `base` (`https://axcenity.com`), signed out.
    pub fn new(base: impl Into<String>, http: Arc<dyn Http>) -> Client {
        Client {
            base: base.into().trim_end_matches('/').to_owned(),
            http,
            token: None,
        }
    }

    pub fn with_token(mut self, token: Secret) -> Client {
        self.token = Some(token);
        self
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub fn signed_in(&self) -> bool {
        self.token.is_some()
    }

    pub(crate) fn http(&self) -> &dyn Http {
        self.http.as_ref()
    }

    pub(crate) fn url(&self, path: &str) -> String {
        format!("{}/api/v1/{path}", self.base)
    }

    fn call(&self, method: &str, path: &str, body: Option<Value>) -> Result<Reply, CloudError> {
        let body = body.map_or(Body::Empty, |value| Body::Json(value.to_string()));
        self.http
            .send(Request {
                method,
                url: self.url(path),
                token: self.token.as_ref(),
                body,
                save_to: None,
            })
            .map_err(CloudError::Offline)
    }

    fn json<T: for<'de> Deserialize<'de>>(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
    ) -> Result<T, CloudError> {
        let reply = self.call(method, path, body)?;
        check(&reply)?;
        serde_json::from_str(&reply.body).map_err(|e| {
            CloudError::Local(format!("axcenity.com answered something unexpected: {e}"))
        })
    }

    /// Who's signed in, and their space.
    pub fn me(&self) -> Result<Me, CloudError> {
        self.json("GET", "me/", None)
    }

    /// Signs this editor out: its token is revoked on the Hub.
    pub fn sign_out(&self) -> Result<(), CloudError> {
        let reply = self.call("DELETE", "me/", None)?;
        match reply.status {
            204 | 401 => Ok(()),
            _ => check(&reply),
        }
    }

    pub fn summary(&self) -> Result<Summary, CloudError> {
        self.json("GET", "cloud/", None)
    }

    pub fn projects(&self) -> Result<Vec<CloudProject>, CloudError> {
        #[derive(Deserialize)]
        struct List {
            results: Vec<CloudProject>,
        }
        Ok(self.json::<List>("GET", "cloud/projects/", None)?.results)
    }

    pub fn project(&self, uid: &str) -> Result<CloudProject, CloudError> {
        self.json("GET", &format!("cloud/projects/{uid}/"), None)
    }

    pub fn create_project(&self, name: &str) -> Result<CloudProject, CloudError> {
        self.json("POST", "cloud/projects/", Some(json!({ "name": name })))
    }

    pub fn delete_project(&self, uid: &str) -> Result<(), CloudError> {
        let reply = self.call("DELETE", &format!("cloud/projects/{uid}/"), None)?;
        if reply.status == 204 {
            return Ok(());
        }
        check(&reply)
    }

    /// The files saved state `number` lists (none for 0, the empty start).
    pub fn files(&self, uid: &str, number: u32) -> Result<Vec<RemoteFile>, CloudError> {
        if number == 0 {
            return Ok(Vec::new());
        }
        #[derive(Deserialize)]
        struct State {
            files: Vec<RemoteFile>,
        }
        let path = format!("cloud/projects/{uid}/revisions/{number}/");
        Ok(self.json::<State>("GET", &path, None)?.files)
    }

    /// Which of `hashes` this account must upload.
    pub fn missing(&self, hashes: &[String]) -> Result<Vec<String>, CloudError> {
        #[derive(Deserialize)]
        struct Missing {
            missing: Vec<String>,
        }
        let mut all = Vec::new();
        for chunk in hashes.chunks(1000) {
            let body = json!({ "sha256": chunk });
            all.extend(
                self.json::<Missing>("POST", "cloud/files/missing/", Some(body))?
                    .missing,
            );
        }
        Ok(all)
    }

    /// Uploads the file at `path`, which hashes to `sha256`, to `transfer`
    /// (`Summary::transfer_url`).
    pub fn upload(&self, transfer: &str, sha256: &str, path: &Path) -> Result<(), CloudError> {
        let reply = self
            .http
            .send(Request {
                method: "PUT",
                url: format!("{}{sha256}/", files_url(transfer)),
                token: self.token.as_ref(),
                body: Body::File(path.to_owned()),
                save_to: None,
            })
            .map_err(CloudError::Offline)?;
        check(&reply)
    }

    /// Downloads the file `sha256` from `transfer` to `dest`.
    pub fn download(&self, transfer: &str, sha256: &str, dest: &Path) -> Result<(), CloudError> {
        let reply = self
            .http
            .send(Request {
                method: "GET",
                url: format!("{}{sha256}/", files_url(transfer)),
                token: self.token.as_ref(),
                body: Body::Empty,
                save_to: Some(dest),
            })
            .map_err(CloudError::Offline)?;
        check(&reply)
    }

    /// Saves a new state of project `uid` from `parent`; returns its number.
    pub fn commit(
        &self,
        uid: &str,
        parent: u32,
        files: &[RemoteFile],
        computer: &str,
    ) -> Result<u32, CloudError> {
        #[derive(Deserialize)]
        struct Saved {
            number: u32,
        }
        let body = json!({ "parent": parent, "computer": computer, "files": files });
        let path = format!("cloud/projects/{uid}/revisions/");
        Ok(self.json::<Saved>("POST", &path, Some(body))?.number)
    }
}

/// `transfer` with exactly one trailing slash.
fn files_url(transfer: &str) -> String {
    format!("{}/", transfer.trim_end_matches('/'))
}

/// An answer as a `CloudError` when it isn't a success.
fn check(reply: &Reply) -> Result<(), CloudError> {
    if (200..300).contains(&reply.status) {
        return Ok(());
    }
    let body: Value = serde_json::from_str(&reply.body).unwrap_or(Value::Null);
    let text = |key: &str| {
        body.get(key)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    let number = |key: &str| body.get(key).and_then(Value::as_u64).unwrap_or(0);
    Err(match reply.status {
        401 => CloudError::SignedOut,
        404 => CloudError::NotFound,
        409 => CloudError::Conflict {
            head: number("head") as u32,
        },
        507 => CloudError::Full {
            used: number("used"),
            quota: number("quota"),
        },
        429 => CloudError::Refused {
            code: "throttled".into(),
            message: "axcenity.com asked to slow down. Try again in a minute.".into(),
        },
        status => {
            let message = text("message");
            CloudError::Refused {
                code: text("error"),
                message: if message.is_empty() {
                    format!("axcenity.com refused that ({status})")
                } else {
                    message
                },
            }
        }
    })
}
