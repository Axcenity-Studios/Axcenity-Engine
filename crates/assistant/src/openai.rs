//! The Chat Completions shape (`POST /chat/completions`), which OpenAI,
//! Google's Gemini compatibility endpoint, the routers and hosts, and the
//! local servers (Ollama, LM Studio, llama.cpp, vLLM, Jan) all take.
//!
//! Only what they all accept is sent: no token limit (OpenAI's reasoning
//! models refuse `max_tokens`, older local servers don't know
//! `max_completion_tokens`, and every server has its own default), no
//! sampling settings. An answer goes back as it came ([`Raw`]), less any
//! reasoning text (some providers refuse their own reasoning sent back),
//! so fields such as Gemini's thought signatures survive.

use serde_json::{Map, Value, json};

use crate::chat::{Raw, ToolCall, Turn, salvage_calls};
use crate::http::Request;
use crate::provider::Format;
use crate::{Ask, AskError, Reply, Stop, Usage};

fn headers(key: Option<&str>) -> Vec<(&'static str, String)> {
    key.filter(|key| !key.is_empty())
        .map(|key| vec![("Authorization", format!("Bearer {key}"))])
        .unwrap_or_default()
}

pub fn request(ask: &Ask) -> Request {
    let connection = ask.connection;
    let tools: Vec<Value> = ask
        .tools
        .iter()
        .map(|tool| {
            json!({
                "type": "function",
                "function": {
                    "name": tool.name,
                    "description": tool.summary,
                    "parameters": Value::Object(tool.input_schema()),
                },
            })
        })
        .collect();
    let mut body = Map::new();
    body.insert("model".into(), connection.model.clone().into());
    body.insert("messages".into(), Value::Array(messages(ask)));
    if !tools.is_empty() {
        body.insert("tools".into(), Value::Array(tools));
    }
    Request {
        method: "POST",
        url: format!("{}/chat/completions", connection.base()),
        headers: headers(ask.key),
        body: Some(Value::Object(body).to_string()),
    }
}

fn messages(ask: &Ask) -> Vec<Value> {
    let mut out = vec![json!({"role": "system", "content": ask.system})];
    for turn in ask.turns {
        match turn {
            Turn::User(text) => out.push(json!({"role": "user", "content": text})),
            Turn::Assistant { text, calls, raw } => {
                let same = raw.as_ref().filter(|raw| {
                    raw.format == Format::OpenAi && raw.address == ask.connection.base()
                });
                if let Some(value) = same.map(|raw| &raw.value) {
                    out.push(value.clone());
                    continue;
                }
                let mut message = json!({
                    "role": "assistant",
                    "content": if text.is_empty() && !calls.is_empty() { Value::Null } else { text.as_str().into() },
                });
                if !calls.is_empty() {
                    message["tool_calls"] = calls
                        .iter()
                        .map(|call| {
                            json!({
                                "id": call.id,
                                "type": "function",
                                "function": {
                                    "name": call.name,
                                    "arguments": Value::Object(call.args.clone()).to_string(),
                                },
                            })
                        })
                        .collect();
                }
                out.push(message);
            }
            Turn::Results(results) => {
                let mut pictures = Vec::new();
                for result in results {
                    // The text says when it's an error (`error …`): Chat
                    // Completions has no flag for it.
                    let mut message = json!({
                        "role": "tool",
                        "tool_call_id": result.id,
                        "content": result.text,
                    });
                    // Mistral matches results to calls by name too.
                    if ask.connection.preset == crate::provider::Preset::Mistral {
                        message["name"] = result.name.clone().into();
                    }
                    out.push(message);
                    if let Some(png) = result.png.as_ref().filter(|_| ask.connection.pictures) {
                        pictures.push(json!({
                            "type": "image_url",
                            "image_url": {"url": format!("data:image/png;base64,{}", axcenity_mcp::text::base64(png))},
                        }));
                    }
                }
                // Tool messages can't hold pictures here: they follow as
                // the user's.
                if !pictures.is_empty() {
                    let mut content =
                        vec![json!({"type": "text", "text": "The picture view_capture made:"})];
                    content.extend(pictures);
                    out.push(json!({"role": "user", "content": content}));
                }
            }
        }
    }
    out
}

pub fn reply(ask: &Ask, body: &str) -> Result<Reply, AskError> {
    let value: Value = serde_json::from_str(body)
        .map_err(|_| AskError::BadAnswer("the answer wasn't JSON".to_owned()))?;
    let choice = &value["choices"][0];
    let message = &choice["message"];
    if !message.is_object() {
        return Err(AskError::BadAnswer(
            "the answer had no message (is this a Chat Completions address?)".to_owned(),
        ));
    }
    let text = message["content"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .to_owned();
    let mut calls = Vec::new();
    for (index, call) in message["tool_calls"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let function = &call["function"];
        let Some(name) = function["name"].as_str() else {
            continue;
        };
        // Arguments come as JSON text; some local servers send an object.
        let args = match &function["arguments"] {
            Value::Object(map) => map.clone(),
            Value::String(text) if text.trim().is_empty() => Map::new(),
            Value::String(text) => match serde_json::from_str::<Value>(text) {
                Ok(Value::Object(map)) => map,
                _ => {
                    // Broken JSON: the tool says what's wrong, so the
                    // model can try again.
                    let mut map = Map::new();
                    map.insert("_unreadable_arguments".into(), text.clone().into());
                    map
                }
            },
            _ => Map::new(),
        };
        let id = call["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .map_or_else(|| format!("call_{}", index + 1), str::to_owned);
        calls.push(ToolCall {
            id,
            name: name.to_owned(),
            args,
        });
    }
    let mut raw = message.clone();
    if let Some(object) = raw.as_object_mut() {
        object.remove("reasoning_content");
        object.remove("reasoning");
        object.remove("reasoning_details");
        object.remove("refusal");
        // Ids made up above must be the ones sent back.
        if let Some(list) = object.get_mut("tool_calls").and_then(Value::as_array_mut) {
            for (call, made) in list.iter_mut().zip(&calls) {
                call["id"] = made.id.clone().into();
                call["type"] = "function".into();
                if let Some(function) = call.get_mut("function")
                    && !function["arguments"].is_string()
                {
                    function["arguments"] = Value::Object(made.args.clone()).to_string().into();
                }
            }
        }
        if object.get("content").is_none() {
            object.insert("content".into(), Value::Null);
        }
    }
    let mut salvaged = false;
    let names: Vec<&str> = ask.tools.iter().map(|tool| tool.name).collect();
    if calls.is_empty() && !text.is_empty() {
        calls = salvage_calls(&text, &names);
        salvaged = !calls.is_empty();
    }
    let stop = if !calls.is_empty() {
        Stop::Tools
    } else if let Some(refusal) = message["refusal"].as_str().filter(|text| !text.is_empty()) {
        Stop::Refused(refusal.to_owned())
    } else if choice["finish_reason"] == "length" {
        Stop::Cut
    } else {
        Stop::Done
    };
    let usage = &value["usage"];
    Ok(Reply {
        // A salvaged call's text was the call itself.
        text: if salvaged { String::new() } else { text },
        calls: calls.clone(),
        raw: if salvaged {
            // Sent back as a real call, which the server understands.
            None
        } else {
            Some(Raw {
                format: Format::OpenAi,
                address: ask.connection.base().to_owned(),
                value: raw,
            })
        },
        stop,
        usage: Usage {
            input: usage["prompt_tokens"].as_u64().unwrap_or(0),
            cached: usage["prompt_tokens_details"]["cached_tokens"]
                .as_u64()
                .unwrap_or(0),
            output: usage["completion_tokens"].as_u64().unwrap_or(0),
        },
        salvaged,
    })
}

/// The error's own message, from an error answer: `{"error": {"message"}}`
/// from most, `{"error": "…"}` from some local servers.
pub fn error_message(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    let error = &value["error"];
    error["message"]
        .as_str()
        .or_else(|| error.as_str())
        .or_else(|| value["message"].as_str())
        .or_else(|| value[0]["error"]["message"].as_str())
        .map(str::to_owned)
}

pub fn models_request(base: &str, key: Option<&str>) -> Request {
    Request {
        method: "GET",
        url: format!("{base}/models"),
        headers: headers(key),
        body: None,
    }
}
