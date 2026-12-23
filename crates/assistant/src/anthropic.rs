//! Claude's Messages API (`POST /messages`), sent as raw HTTP like the
//! other providers so one code path serves them all.
//!
//! - API version `2026-10-21`, so no sampling settings are sent.
//! - Thinking is left to the model (adaptive on current models), and each
//!   answer's content goes back unchanged on the next request ([`Raw`]):
//!   Claude checks its own history, so these conversations are never
//!   trimmed.
//! - Tools and the system prompt come first and don't change, and the
//!   request asks for automatic prompt caching, so a long tool loop pays
//!   for its growing history once.
//! - Opus, Sonnet and Fable 5 models get the server-side refusal fallback:
//!   a turn a safety check declines is answered by another model instead
//!   of ending the task. What came before the `fallback` block was the
//!   declining model's, and is dropped.

use serde_json::{Map, Value, json};

use crate::chat::{Raw, ToolCall, Turn};
use crate::http::Request;
use crate::provider::Format;
use crate::{Ask, AskError, Reply, Stop, Usage};

pub const VERSION: &str = "2026-10-21";
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
/// A whole answer without streaming stays well inside HTTP timeouts.
const MAX_TOKENS: u32 = 16_000;

/// Whether `model` takes the server-side refusal fallback.
fn takes_fallback(model: &str) -> bool {
    [
        "claude-opus-5",
        "claude-sonnet-5",
        "claude-fable-5",
        "claude-mythos-5",
    ]
    .iter()
    .any(|family| model.starts_with(family))
}

fn headers(ask_key: Option<&str>) -> Vec<(&'static str, String)> {
    let mut headers = vec![("anthropic-version", VERSION.to_owned())];
    if let Some(key) = ask_key {
        headers.push(("x-api-key", key.to_owned()));
    }
    headers
}

pub fn request(ask: &Ask) -> Request {
    let connection = ask.connection;
    let tools: Vec<Value> = ask
        .tools
        .iter()
        .map(|tool| {
            json!({
                "name": tool.name,
                "description": tool.summary,
                "input_schema": Value::Object(tool.input_schema()),
            })
        })
        .collect();
    let mut body = Map::new();
    body.insert("model".into(), connection.model.clone().into());
    body.insert("max_tokens".into(), MAX_TOKENS.into());
    body.insert("system".into(), ask.system.into());
    if !tools.is_empty() {
        body.insert("tools".into(), Value::Array(tools));
    }
    body.insert("messages".into(), Value::Array(messages(ask)));
    body.insert("cache_control".into(), json!({"type": "ephemeral"}));
    let mut headers = headers(ask.key);
    if takes_fallback(&connection.model) {
        body.insert("fallbacks".into(), "default".into());
        headers.push(("anthropic-beta", FALLBACK_BETA.to_owned()));
    }
    Request {
        method: "POST",
        url: format!("{}/messages", connection.base()),
        headers,
        body: Some(Value::Object(body).to_string()),
    }
}

/// The transcript as Messages API turns. Consecutive user content (tool
/// results, then the user's next words) goes in one message.
fn messages(ask: &Ask) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut push = |role: &str, content: Vec<Value>| {
        if let Some(last) = out.last_mut()
            && last["role"] == role
            && let Some(list) = last["content"].as_array_mut()
        {
            list.extend(content);
            return;
        }
        out.push(json!({"role": role, "content": content}));
    };
    for turn in ask.turns {
        match turn {
            Turn::User(text) => push("user", vec![json!({"type": "text", "text": text})]),
            Turn::Assistant { text, calls, raw } => {
                let same = raw.as_ref().filter(|raw| {
                    raw.format == Format::Anthropic && raw.address == ask.connection.base()
                });
                if let Some(Value::Array(content)) = same.map(|raw| &raw.value) {
                    push("assistant", content.clone());
                    continue;
                }
                let mut content = Vec::new();
                if !text.is_empty() {
                    content.push(json!({"type": "text", "text": text}));
                }
                for call in calls {
                    content.push(json!({
                        "type": "tool_use",
                        "id": call.id,
                        "name": call.name,
                        "input": Value::Object(call.args.clone()),
                    }));
                }
                if content.is_empty() {
                    content.push(json!({"type": "text", "text": "(no answer)"}));
                }
                push("assistant", content);
            }
            Turn::Results(results) => {
                let content = results
                    .iter()
                    .map(|result| {
                        let mut parts = vec![json!({"type": "text", "text": result.text})];
                        if let Some(png) = result.png.as_ref().filter(|_| ask.connection.pictures) {
                            parts.push(json!({
                                "type": "image",
                                "source": {
                                    "type": "base64",
                                    "media_type": "image/png",
                                    "data": axcenity_mcp::text::base64(png),
                                },
                            }));
                        }
                        let mut block = json!({
                            "type": "tool_result",
                            "tool_use_id": result.id,
                            "content": parts,
                        });
                        if result.is_error {
                            block["is_error"] = true.into();
                        }
                        block
                    })
                    .collect();
                push("user", content);
            }
        }
    }
    out
}

pub fn reply(ask: &Ask, body: &str) -> Result<Reply, AskError> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| AskError::BadAnswer("the answer wasn't JSON".to_owned()))?;
    let mut content: Vec<Value> = value["content"].as_array().cloned().unwrap_or_default();
    // The declining model's part goes; the fallback block stays, as the
    // API wants it back.
    if let Some(at) = content
        .iter()
        .rposition(|block| block["type"] == "fallback")
    {
        content.drain(..at);
    }
    let mut text = String::new();
    let mut calls = Vec::new();
    for block in &content {
        match block["type"].as_str() {
            Some("text") => {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(block["text"].as_str().unwrap_or_default());
            }
            Some("tool_use") => calls.push(ToolCall {
                id: block["id"].as_str().unwrap_or_default().to_owned(),
                name: block["name"].as_str().unwrap_or_default().to_owned(),
                args: block["input"].as_object().cloned().unwrap_or_default(),
            }),
            _ => {}
        }
    }
    let stop = match value["stop_reason"].as_str() {
        Some("tool_use") => Stop::Tools,
        Some("max_tokens") => Stop::Cut,
        Some("refusal") => Stop::Refused(
            value["stop_details"]["explanation"]
                .as_str()
                .unwrap_or("the model declined this request")
                .to_owned(),
        ),
        _ => Stop::Done,
    };
    // Calls run only when the model stopped to call them.
    if stop != Stop::Tools {
        calls.clear();
    }
    let usage = &value["usage"];
    Ok(Reply {
        text,
        calls,
        raw: Some(Raw {
            format: Format::Anthropic,
            address: ask.connection.base().to_owned(),
            value: Value::Array(content),
        }),
        stop,
        usage: Usage {
            input: usage["input_tokens"].as_u64().unwrap_or(0)
                + usage["cache_read_input_tokens"].as_u64().unwrap_or(0)
                + usage["cache_creation_input_tokens"].as_u64().unwrap_or(0),
            cached: usage["cache_read_input_tokens"].as_u64().unwrap_or(0),
            output: usage["output_tokens"].as_u64().unwrap_or(0),
        },
        salvaged: false,
    })
}

/// The error's own message, from an error answer.
pub fn error_message(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    value["error"]["message"].as_str().map(str::to_owned)
}

pub fn models_request(base: &str, key: Option<&str>) -> Request {
    Request {
        method: "GET",
        url: format!("{base}/models?limit=100"),
        headers: headers(key),
        body: None,
    }
}
