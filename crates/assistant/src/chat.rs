//! The conversation, kept in one shape whatever the provider, so the user
//! can switch models in the middle of a chat: what they wrote, what the
//! model answered and asked for, and what each tool answered. Each wire
//! format ([`crate::anthropic`], [`crate::openai`]) turns it into its own
//! request.

use serde_json::{Map, Value};

use crate::provider::Format;

/// A tool call the model asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    /// The provider's id for it, which its result must name.
    pub id: String,
    pub name: String,
    pub args: Map<String, Value>,
}

/// What one tool call answered.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolResult {
    pub id: String,
    pub name: String,
    pub text: String,
    pub is_error: bool,
    /// A picture the tool made (`view_capture`), for models that read them.
    pub png: Option<Vec<u8>>,
}

/// An answer exactly as its provider sent it, to send back unchanged the
/// next time the same provider is asked: Claude's thinking blocks and
/// Gemini's thought signatures must come back as they were, and only the
/// provider that wrote them can read them.
#[derive(Clone, Debug, PartialEq)]
pub struct Raw {
    pub format: Format,
    /// The connection's address: another server gets the neutral form.
    pub address: String,
    pub value: Value,
}

/// One step of the conversation.
#[derive(Clone, Debug, PartialEq)]
pub enum Turn {
    User(String),
    Assistant {
        text: String,
        calls: Vec<ToolCall>,
        raw: Option<Raw>,
    },
    /// The answers to the previous turn's calls, all together.
    Results(Vec<ToolResult>),
}

impl Turn {
    /// About what the turn costs a model each time it's sent.
    pub fn tokens(&self) -> usize {
        let estimate = axcenity_mcp::text::estimate_tokens;
        match self {
            Turn::User(text) => estimate(text) + 4,
            Turn::Assistant { text, calls, .. } => {
                estimate(text)
                    + calls
                        .iter()
                        .map(|call| {
                            estimate(&call.name)
                                + estimate(&Value::Object(call.args.clone()).to_string())
                                + 8
                        })
                        .sum::<usize>()
                    + 4
            }
            Turn::Results(results) => results
                .iter()
                .map(|result| {
                    estimate(&result.text) + 8 + if result.png.is_some() { 800 } else { 0 }
                })
                .sum(),
        }
    }
}

/// Said in place of an old tool result that was left out to make room.
pub const LEFT_OUT: &str =
    "(an older result, left out to save room; call the tool again if it's needed)";

/// The turns to send so the conversation fits in `budget` tokens: the
/// oldest tool results are shortened first (the model's own words about
/// them stay), then the oldest exchanges are left out whole, from one
/// message of the user's to the next. The newest exchange always goes.
///
/// Only for providers that don't keep their own thinking in the history:
/// Claude checks that the history it wrote comes back unchanged, so its
/// conversations are sent whole (its contexts are large).
pub fn fit(turns: &[Turn], budget: usize) -> Vec<Turn> {
    let mut kept: Vec<Turn> = turns.to_vec();
    let total = |turns: &[Turn]| turns.iter().map(Turn::tokens).sum::<usize>();
    if total(&kept) <= budget {
        return kept;
    }
    // Where the newest exchange starts: nothing from there on is touched.
    let newest = kept
        .iter()
        .rposition(|turn| matches!(turn, Turn::User(_)))
        .unwrap_or(0);
    for index in 0..newest {
        if total(&kept) <= budget {
            return kept;
        }
        if let Turn::Results(results) = &mut kept[index] {
            for result in results {
                if result.text.len() > LEFT_OUT.len() || result.png.is_some() {
                    result.text = LEFT_OUT.to_owned();
                    result.png = None;
                }
            }
        }
    }
    // Then whole exchanges, oldest first.
    while total(&kept) > budget {
        let Some(next) = kept
            .iter()
            .skip(1)
            .position(|turn| matches!(turn, Turn::User(_)))
            .map(|at| at + 1)
        else {
            break;
        };
        kept.drain(..next);
    }
    kept
}

/// Tool calls a model wrote as text instead of calling (small local models
/// do it often, when their server doesn't parse their calls): a
/// `<tool_call>{…}</tool_call>` block, a ```` ```json ```` block or the
/// whole answer being `{"name": …, "arguments": {…}}` with the name of one
/// of `tools`. Ids are made up, since the text had none.
pub fn salvage_calls(text: &str, tools: &[&str]) -> Vec<ToolCall> {
    let mut found = Vec::new();
    let mut candidates: Vec<&str> = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("<tool_call>") {
        let after = &rest[start + "<tool_call>".len()..];
        let end = after.find("</tool_call>").unwrap_or(after.len());
        candidates.push(&after[..end]);
        rest = &after[end..];
    }
    if candidates.is_empty() {
        let mut rest = text;
        while let Some(start) = rest.find("```") {
            let after = &rest[start + 3..];
            let body_start = after.find('\n').map_or(after.len(), |line| line + 1);
            let body = &after[body_start..];
            let end = body.find("```").unwrap_or(body.len());
            candidates.push(&body[..end]);
            rest = &body[(end + 3).min(body.len())..];
        }
    }
    if candidates.is_empty() {
        candidates.push(text);
    }
    for candidate in candidates {
        let candidate = candidate.trim();
        let values: Vec<Value> = match serde_json::from_str::<Value>(candidate) {
            Ok(Value::Array(list)) => list,
            Ok(value) => vec![value],
            Err(_) => continue,
        };
        for value in values {
            let Some(object) = value.as_object() else {
                continue;
            };
            let Some(name) = object.get("name").and_then(Value::as_str) else {
                continue;
            };
            if !tools.contains(&name) {
                continue;
            }
            let args = ["arguments", "parameters", "args", "input"]
                .iter()
                .find_map(|key| object.get(*key))
                .cloned()
                .unwrap_or(Value::Object(Map::new()));
            let args = match args {
                Value::Object(map) => map,
                // Some write the arguments as JSON text.
                Value::String(text) => match serde_json::from_str(&text) {
                    Ok(Value::Object(map)) => map,
                    _ => continue,
                },
                _ => continue,
            };
            found.push(ToolCall {
                id: format!("text_call_{}", found.len() + 1),
                name: name.to_owned(),
                args,
            });
        }
    }
    found
}
