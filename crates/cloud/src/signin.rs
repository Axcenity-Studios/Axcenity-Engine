//! Signing in: the editor asks the Hub for a code, the member approves it at
//! `axcenity.com/connect/` (after their password or two-factor), and the
//! editor polls until the Hub hands over an API token of its own, called
//! "Editor on <computer>" on the member's API tokens page. The shape of
//! OAuth's device flow (RFC 8628), like GitHub's sign-in in Collaborate.

use std::time::{Duration, Instant};

use axcenity_repo::Secret;
use serde::Deserialize;
use serde_json::json;

use crate::client::{Client, CloudError};
use crate::http::{Body, Request};

/// A sign-in waiting for the member.
#[derive(Clone, Debug)]
pub struct Pending {
    /// The secret the editor polls with; never shown.
    pub device_code: Secret,
    /// What the member checks on the page: `BCDF-GHJK`.
    pub user_code: String,
    /// The page with the code filled in.
    pub page: String,
    pub expires: Instant,
    pub interval: Duration,
}

/// A finished sign-in.
#[derive(Clone, Debug)]
pub struct SignedIn {
    pub username: String,
    pub token: Secret,
}

/// What a poll found.
#[derive(Clone, Debug)]
pub enum Poll {
    /// Not yet: ask again after `Pending::interval`.
    Waiting,
    SignedIn(SignedIn),
}

/// Starts a sign-in for the editor on `computer`.
pub fn start(client: &Client, computer: &str) -> Result<Pending, CloudError> {
    #[derive(Deserialize)]
    struct Started {
        device_code: String,
        user_code: String,
        verification_uri_complete: String,
        expires_in: u64,
        interval: u64,
    }
    let reply = send(client, "editor/sign-in/", json!({ "computer": computer }))?;
    if reply.status != 201 {
        return Err(refused(&reply.body));
    }
    let started: Started = serde_json::from_str(&reply.body).map_err(|e| {
        CloudError::Local(format!("axcenity.com answered something unexpected: {e}"))
    })?;
    Ok(Pending {
        device_code: Secret::new(started.device_code),
        user_code: started.user_code,
        page: started.verification_uri_complete,
        expires: Instant::now() + Duration::from_secs(started.expires_in),
        interval: Duration::from_secs(started.interval.max(1)),
    })
}

/// Asks once whether the member approved. `slow_down` widens
/// `pending.interval` by five seconds, as RFC 8628 says.
pub fn poll(client: &Client, pending: &mut Pending) -> Result<Poll, CloudError> {
    #[derive(Deserialize)]
    struct Token {
        token: String,
        username: String,
    }
    let body = json!({ "device_code": pending.device_code.expose() });
    let reply = send(client, "editor/sign-in/token/", body)?;
    if reply.status == 200 {
        let token: Token = serde_json::from_str(&reply.body).map_err(|e| {
            CloudError::Local(format!("axcenity.com answered something unexpected: {e}"))
        })?;
        return Ok(Poll::SignedIn(SignedIn {
            username: token.username,
            token: Secret::new(token.token),
        }));
    }
    let error: serde_json::Value = serde_json::from_str(&reply.body).unwrap_or_default();
    match error.get("error").and_then(|e| e.as_str()) {
        Some("authorization_pending") => Ok(Poll::Waiting),
        Some("slow_down") => {
            pending.interval += Duration::from_secs(5);
            Ok(Poll::Waiting)
        }
        _ => Err(refused(&reply.body)),
    }
}

fn send(
    client: &Client,
    path: &str,
    body: serde_json::Value,
) -> Result<crate::http::Reply, CloudError> {
    client
        .http()
        .send(Request {
            method: "POST",
            url: client.url(path),
            token: None,
            body: Body::Json(body.to_string()),
            save_to: None,
        })
        .map_err(CloudError::Offline)
}

fn refused(body: &str) -> CloudError {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let text = |key: &str| {
        value
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned()
    };
    let message = text("message");
    CloudError::Refused {
        code: text("error"),
        message: if message.is_empty() {
            "axcenity.com refused the sign-in. Try again.".into()
        } else {
            message
        },
    }
}
