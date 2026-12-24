//! The Axcenity editor's built-in AI assistant, without the editor: who to
//! ask ([`provider`]), the conversation ([`chat`]), and asking ([`ask`]).
//! The model works through the editor's MCP tools (`axcenity_mcp`), the
//! same ones outside AI clients get, so a change is one undo step and a
//! destructive one asks first. The editor runs the tools and draws the
//! chat (`editor/src/app/assistant.rs`, `docs/editor/assistant.md`).
//!
//! Engine-free, and blocking: the editor asks on a thread of its own.

pub mod anthropic;
pub mod chat;
pub mod http;
pub mod openai;
pub mod provider;

use std::fmt;

use axcenity_mcp::ToolSpec;

pub use chat::{ToolCall, ToolResult, Turn};
pub use provider::{Connection, Format, Preset, ToolSet};

/// One request to a model: the whole conversation so far.
pub struct Ask<'a> {
    pub connection: &'a Connection,
    pub key: Option<&'a str>,
    pub system: &'a str,
    pub tools: &'a [&'static ToolSpec],
    pub turns: &'a [Turn],
}

/// Why a model stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// It answered.
    Done,
    /// It wants tool calls run.
    Tools,
    /// It ran out of room for its answer.
    Cut,
    /// A safety check declined the request, with why.
    Refused(String),
}

/// Tokens a request took, as the provider counted them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// Everything it read, cached or not.
    pub input: u64,
    /// The part of `input` read from the provider's cache (cheaper).
    pub cached: u64,
    pub output: u64,
}

/// What a model answered.
#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub text: String,
    pub calls: Vec<ToolCall>,
    pub raw: Option<chat::Raw>,
    pub stop: Stop,
    pub usage: Usage,
    /// The calls were written as text and read back out of it
    /// ([`chat::salvage_calls`]).
    pub salvaged: bool,
}

impl Reply {
    /// The turn to keep in the conversation.
    pub fn turn(&self) -> Turn {
        Turn::Assistant {
            text: self.text.clone(),
            calls: self.calls.clone(),
            raw: self.raw.clone(),
        }
    }
}

/// Why asking failed, in words for the chat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskError {
    /// No answer came at all (no network, nothing listening).
    NoAnswer { url: String, why: String },
    /// The provider answered with an error status.
    Status { status: u16, message: String },
    /// The answer couldn't be read.
    BadAnswer(String),
}

impl fmt::Display for AskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AskError::NoAnswer { url, why } => write!(
                f,
                "No answer from {url} ({why}). Check the address, your connection, and for a \
                 model on this computer that its server is running."
            ),
            AskError::Status { status, message } => {
                let hint = match status {
                    401 | 403 => {
                        "The provider didn't accept the key. Check it in Settings › AI assistant."
                    }
                    404 => {
                        "Not found. Check the address and the model's name (Get models lists them)."
                    }
                    408 | 504 => {
                        "The provider took too long. Try again, or ask for something smaller."
                    }
                    413 => {
                        "The conversation is too long for this model. Start a new chat, or pick a model with more room."
                    }
                    429 => {
                        "Too many requests, or no credit left on the account. Wait a moment, or check the account's billing."
                    }
                    500..=599 => "The provider is busy or down. Try again in a moment.",
                    _ => "The provider refused the request.",
                };
                if message.is_empty() {
                    write!(f, "{hint} (status {status})")
                } else {
                    write!(f, "{hint} (status {status}: {message})")
                }
            }
            AskError::BadAnswer(why) => write!(f, "The provider's answer couldn't be read: {why}."),
        }
    }
}

fn error_message(format: Format, body: &str) -> String {
    let message = match format {
        Format::Anthropic => anthropic::error_message(body),
        Format::OpenAi => openai::error_message(body),
    };
    message.unwrap_or_else(|| body.chars().take(200).collect())
}

/// Asks the model what to do next. Blocks until it answers.
pub fn ask(http: &dyn http::Http, ask: &Ask) -> Result<Reply, AskError> {
    let format = ask.connection.format();
    let request = match format {
        Format::Anthropic => anthropic::request(ask),
        Format::OpenAi => openai::request(ask),
    };
    let url = request.url.clone();
    let response = http
        .send(request)
        .map_err(|why| AskError::NoAnswer { url, why })?;
    if response.status != 200 {
        return Err(AskError::Status {
            status: response.status,
            message: error_message(format, &response.body),
        });
    }
    match format {
        Format::Anthropic => anthropic::reply(ask, &response.body),
        Format::OpenAi => openai::reply(ask, &response.body),
    }
}

/// The models the provider offers, sorted; also how the Settings page
/// checks a connection, since listing costs nothing.
pub fn list_models(
    http: &dyn http::Http,
    connection: &Connection,
    key: Option<&str>,
) -> Result<Vec<String>, AskError> {
    let format = connection.format();
    let request = match format {
        Format::Anthropic => anthropic::models_request(connection.base(), key),
        Format::OpenAi => openai::models_request(connection.base(), key),
    };
    let url = request.url.clone();
    let response = http
        .send(request)
        .map_err(|why| AskError::NoAnswer { url, why })?;
    if response.status != 200 {
        return Err(AskError::Status {
            status: response.status,
            message: error_message(format, &response.body),
        });
    }
    let value: serde_json::Value = serde_json::from_str(&response.body)
        .map_err(|_| AskError::BadAnswer("the model list wasn't JSON".to_owned()))?;
    // `{"data": [{"id"}]}` everywhere; Ollama's own list says `models`.
    let list = value["data"]
        .as_array()
        .or_else(|| value["models"].as_array())
        .cloned()
        .unwrap_or_default();
    let mut models: Vec<String> = list
        .iter()
        .filter_map(|model| {
            model["id"]
                .as_str()
                .or_else(|| model["name"].as_str())
                .map(|id| id.trim_start_matches("models/").to_owned())
        })
        .collect();
    models.sort();
    models.dedup();
    Ok(models)
}

/// The tools a connection gets: its profile's, less `view_capture` when it
/// doesn't read pictures (a picture it can't see only costs tokens).
pub fn tools_for(connection: &Connection, all: &[&'static ToolSpec]) -> Vec<&'static ToolSpec> {
    let profile = connection.profile();
    all.iter()
        .copied()
        .filter(|tool| profile.shows(tool.profile))
        .filter(|tool| connection.pictures || tool.name != "view_capture")
        .collect()
}

/// About what the tools cost each message, in tokens, as the provider
/// sees them.
pub fn tools_tokens(tools: &[&'static ToolSpec]) -> usize {
    tools
        .iter()
        .map(|tool| {
            axcenity_mcp::text::estimate_tokens(tool.name)
                + axcenity_mcp::text::estimate_tokens(tool.summary)
                + axcenity_mcp::text::estimate_tokens(
                    &serde_json::Value::Object(tool.input_schema()).to_string(),
                )
                + 12
        })
        .sum()
}

#[cfg(test)]
mod tests;
