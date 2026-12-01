//! Rewrites old names in Lua source to the names now, for Update Scripts.
//!
//! The old names keep working, so this only tidies a script. It changes a
//! name only where the code shows what the name means, and keeps it
//! wherever it might be the script's own:
//!
//! - globals (`workspace`, `CFrame`, `Color3`, `UDim2`), unless the script
//!   declares the old or new name itself;
//! - class and value type names in type annotations (`x: Frame`,
//!   `:: CFrame`);
//! - members (`.CFrame`, `.BackgroundColor3`), `RunService` events reached
//!   from `RunService`, and services reached from `game` (`game.Workspace`);
//! - the string that `GetService`, `Instance.new`, `IsA`, the
//!   `...OfClass`/`...WhichIsA` lookups, `GetPropertyChangedSignal` and
//!   `.ClassName ==`/`typeof(...) ==` comparisons take;
//! - the children the engine made with old names: `Humanoid` (now `Avatar`)
//!   and the `leaderstats` folder (now `scoreboard`).
//!
//! Comments and other strings are left as they are.

use std::collections::HashSet;
use std::ops::Range;

use super::{GLOBALS, MEMBERS, class, run_service, service_child, value_type};

/// What [`update_lua`] did to one script.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LuaUpdate {
    /// The script with the names now.
    pub source: String,
    /// Each name it changed, in source order.
    pub changes: Vec<NameChange>,
    /// Old names it kept because the script declares a variable by that
    /// name or by the name now, such as `"workspace"`. Each is listed once.
    pub kept: Vec<String>,
}

/// One name [`update_lua`] changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameChange {
    /// The line it is on, from 1.
    pub line: usize,
    pub old: String,
    pub new: String,
}

/// The child the engine used to name `old`, and the name it gives it now.
/// A child named after its class is found by either name
/// (`World::find_first_child`), and the leaderboard reads either folder.
pub const CHILDREN: &[(&str, &str)] = &[("Humanoid", "Avatar"), ("leaderstats", "scoreboard")];

/// Methods that take a class name.
const CLASS_METHODS: &[&str] = &[
    "IsA",
    "FindFirstChildOfClass",
    "FindFirstChildWhichIsA",
    "FindFirstAncestorOfClass",
    "FindFirstAncestorWhichIsA",
];

/// Methods that take a child's name.
const CHILD_METHODS: &[&str] = &["FindFirstChild", "WaitForChild"];

/// `source` with old names changed to the names now (see the module docs).
/// Running it again on its own result changes nothing.
pub fn update_lua(source: &str) -> LuaUpdate {
    let tokens = tokens(source);
    let declared = declared_names(source, &tokens);
    let run_services = run_service_names(source, &tokens);
    let mut edits: Vec<(Range<usize>, &'static str)> = Vec::new();
    let mut kept: Vec<String> = Vec::new();

    for (i, token) in tokens.iter().enumerate() {
        let text = &source[token.span.clone()];
        let at = |back: usize| i.checked_sub(back).map(|j| &tokens[j]);
        let text_at = |back: usize| at(back).map_or("", |t| &source[t.span.clone()]);
        let new = match &token.kind {
            Kind::Name => {
                let before = text_at(1);
                let is_call = tokens
                    .get(i + 1)
                    .is_some_and(|next| starts_call(&source[next.span.clone()], &next.kind));
                if before == "." || (before == ":" && is_call) {
                    member_now(text, text_at(2), before, i, source, &tokens, &run_services)
                } else if is_type_position(before, is_call, text_at(3)) {
                    class(text)
                        .map(|class| class.as_str())
                        .or_else(|| value_type(text))
                } else if let Some(new) = lookup(GLOBALS, text) {
                    if declared.contains(text) || declared.contains(new) {
                        if !kept.iter().any(|name| name == text) {
                            kept.push(text.to_owned());
                        }
                        None
                    } else {
                        Some(new)
                    }
                } else {
                    None
                }
            }
            Kind::Text { content } => string_now(&source[content.clone()], i, source, &tokens),
            _ => None,
        };
        if let Some(new) = new {
            let span = match &token.kind {
                Kind::Text { content } => content.clone(),
                _ => token.span.clone(),
            };
            if source[span.clone()] != *new {
                edits.push((span, new));
            }
        }
    }

    let mut updated = String::with_capacity(source.len());
    let mut changes = Vec::with_capacity(edits.len());
    let mut copied = 0;
    for (span, new) in edits {
        updated.push_str(&source[copied..span.start]);
        updated.push_str(new);
        changes.push(NameChange {
            line: source[..span.start].matches('\n').count() + 1,
            old: source[span.clone()].to_owned(),
            new: new.to_owned(),
        });
        copied = span.end;
    }
    updated.push_str(&source[copied..]);
    LuaUpdate {
        source: updated,
        changes,
        kept,
    }
}

/// The name now of member `name`, reached with `dot` (`.` or `:`) from the
/// token `owner`.
fn member_now(
    name: &str,
    owner: &str,
    dot: &str,
    i: usize,
    source: &str,
    tokens: &[Token],
    run_services: &HashSet<&str>,
) -> Option<&'static str> {
    if owner == "game"
        && dot == "."
        && let Some(new) = service_child(name)
    {
        return Some(new);
    }
    let text = |back: usize| {
        i.checked_sub(back)
            .map_or("", |j| &source[tokens[j].span.clone()])
    };
    // `game:GetService("RunService").Heartbeat`.
    let got_run_service = owner == ")"
        && matches!(text(3), "\"RunService\"" | "'RunService'")
        && text(5) == "GetService";
    let from_run_service = run_services.contains(owner) || owner == "RunService" || got_run_service;
    if from_run_service && let Some(new) = run_service(name) {
        return Some(new);
    }
    if let Some(new) = any_member(name) {
        return Some(new);
    }
    if dot == "." {
        return lookup(CHILDREN, name);
    }
    None
}

/// The name now of the string `content` at token `i`, where the code shows
/// what it names.
fn string_now(content: &str, i: usize, source: &str, tokens: &[Token]) -> Option<&'static str> {
    let text = |back: usize| {
        i.checked_sub(back)
            .map_or("", |j| &source[tokens[j].span.clone()])
    };
    let closes = tokens
        .get(i + 1)
        .is_some_and(|next| matches!(&source[next.span.clone()], ")" | ","));
    // `method("X")` or `method "X"`.
    let (method, receiver) = if text(1) == "(" && closes {
        (text(2), (text(3), text(4)))
    } else if matches!(tokens.get(i.wrapping_sub(1)), Some(t) if t.kind == Kind::Name) {
        (text(1), (text(2), text(3)))
    } else {
        ("", ("", ""))
    };
    let (dot, owner) = receiver;
    if dot == ":" || dot == "." {
        match method {
            "GetService" | "FindService" => return service_child(content),
            "new" if owner == "Instance" && dot == "." => {
                return class(content).map(|class| class.as_str());
            }
            "GetPropertyChangedSignal" => return any_member(content),
            m if CLASS_METHODS.contains(&m) => return class(content).map(|class| class.as_str()),
            m if CHILD_METHODS.contains(&m) => {
                if owner == "game"
                    && let Some(new) = service_child(content)
                {
                    return Some(new);
                }
                return lookup(CHILDREN, content);
            }
            _ => {}
        }
    }
    if matches!(text(1), "==" | "~=") {
        if text(2) == "ClassName" && text(3) == "." {
            return class(content).map(|class| class.as_str());
        }
        if text(2) == ")" && called_typeof(i - 2, source, tokens) {
            return value_type(content);
        }
    }
    // `folder.Name = "leaderstats"`.
    if text(1) == "=" && text(2) == "Name" && text(3) == "." {
        return (content == "leaderstats").then_some("scoreboard");
    }
    None
}

/// Whether the `)` at token `close` ends a `typeof(...)` call.
fn called_typeof(close: usize, source: &str, tokens: &[Token]) -> bool {
    let mut depth = 0usize;
    for j in (0..=close).rev() {
        match &source[tokens[j].span.clone()] {
            ")" => depth += 1,
            "(" => {
                depth -= 1;
                if depth == 0 {
                    return j > 0 && &source[tokens[j - 1].span.clone()] == "typeof";
                }
            }
            _ => {}
        }
    }
    false
}

/// Whether a name after `before` is a type: `x: T`, `v :: T`, `-> T`,
/// `A | T`, `A & T` or `type N = T`. `is_call` tells a method call
/// (`a:b()`) from an annotation (`a: b`).
fn is_type_position(before: &str, is_call: bool, three_back: &str) -> bool {
    match before {
        ":" => !is_call,
        "::" | "->" | "|" | "&" => true,
        "=" => three_back == "type",
        _ => false,
    }
}

/// Whether a token can start a call's arguments: `(`, a string or `{`.
fn starts_call(text: &str, kind: &Kind) -> bool {
    matches!(kind, Kind::Text { .. }) || text == "(" || text == "{"
}

/// The name now of member `old`, when every class that renamed it gave it
/// the same name.
pub fn any_member(old: &str) -> Option<&'static str> {
    let mut names = MEMBERS
        .iter()
        .filter(|(_, name, _)| *name == old)
        .map(|&(_, _, new)| new);
    let first = names.next()?;
    names.all(|new| new == first).then_some(first)
}

fn lookup(table: &[(&'static str, &'static str)], old: &str) -> Option<&'static str> {
    table
        .iter()
        .find(|(name, _)| *name == old)
        .map(|&(_, new)| new)
}

/// Names the script declares as variables: after `local`, `local function`,
/// `function` (a plain name), `for`, and in a function's parameters.
fn declared_names<'a>(source: &'a str, tokens: &[Token]) -> HashSet<&'a str> {
    let text = |j: usize| tokens.get(j).map_or("", |t| &source[t.span.clone()]);
    let is_name = |j: usize| tokens.get(j).is_some_and(|t| t.kind == Kind::Name);
    let mut names = HashSet::new();
    for i in 0..tokens.len() {
        match text(i) {
            "local" | "for" => {
                let mut j = i + 1;
                if text(j) == "function" {
                    j += 1;
                }
                // `local a: T, b = ...`: a name, maybe a simple annotation,
                // then `,` and the next.
                while is_name(j) {
                    names.insert(text(j));
                    j += 1;
                    if text(j) == ":" {
                        j += 2;
                    }
                    if text(j) != "," {
                        break;
                    }
                    j += 1;
                }
            }
            "function" => {
                let mut j = i + 1;
                if is_name(j) && !matches!(text(j + 1), "." | ":") {
                    names.insert(text(j));
                }
                while j < tokens.len() && text(j) != "(" {
                    j += 1;
                }
                // Parameters: names at depth 1 up to the matching `)`.
                let mut depth = 0usize;
                while j < tokens.len() {
                    match text(j) {
                        "(" => depth += 1,
                        ")" => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ if depth == 1
                            && is_name(j)
                            && matches!(text(j - 1), "(" | ",")
                            && matches!(text(j + 1), "," | ")" | ":") =>
                        {
                            names.insert(text(j));
                        }
                        _ => {}
                    }
                    j += 1;
                }
            }
            _ => {}
        }
    }
    names
}

/// Variables the script sets to `RunService`: `local r = game:GetService(
/// "RunService")` or `local r = game.RunService`.
fn run_service_names<'a>(source: &'a str, tokens: &[Token]) -> HashSet<&'a str> {
    let text = |j: usize| tokens.get(j).map_or("", |t| &source[t.span.clone()]);
    let mut names = HashSet::new();
    for i in 0..tokens.len() {
        if text(i) == "local" && text(i + 2) == "=" && text(i + 3) == "game" {
            let by_service = text(i + 4) == ":"
                && text(i + 5) == "GetService"
                && text(i + 6) == "("
                && matches!(text(i + 7), "\"RunService\"" | "'RunService'");
            let by_child = text(i + 4) == "." && text(i + 5) == "RunService";
            if by_service || by_child {
                names.insert(text(i + 1));
            }
        }
    }
    names
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    Name,
    /// A string; `content` is the part inside its quotes or brackets.
    Text {
        content: Range<usize>,
    },
    Number,
    Symbol,
}

#[derive(Clone, Debug)]
struct Token {
    kind: Kind,
    span: Range<usize>,
}

/// Lua's tokens, without spaces and comments. Interpolated strings are
/// one token, so names inside their `{}` are left alone.
fn tokens(source: &str) -> Vec<Token> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let byte = bytes[i];
        if byte.is_ascii_whitespace() {
            i += 1;
        } else if source[i..].starts_with("--") {
            i += 2;
            if let Some(level) = long_bracket(&bytes[i..]) {
                i = long_end(source, i, level);
            } else {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
        } else if byte == b'"' || byte == b'\'' || byte == b'`' {
            i += 1;
            while i < bytes.len() && bytes[i] != byte {
                if bytes[i] == b'\\' {
                    i += 1;
                } else if bytes[i] == b'\n' && byte != b'`' {
                    break;
                }
                i += 1;
            }
            let end = i.min(bytes.len());
            i = (i + 1).min(bytes.len());
            tokens.push(Token {
                kind: if byte == b'`' {
                    Kind::Symbol
                } else {
                    Kind::Text {
                        content: start + 1..end,
                    }
                },
                span: start..i,
            });
        } else if let Some(level) = long_bracket(&bytes[i..]) {
            let open = i + level + 2;
            i = long_end(source, open, level);
            let close = i.saturating_sub(level + 2).max(open);
            tokens.push(Token {
                kind: Kind::Text {
                    content: open..close,
                },
                span: start..i,
            });
        } else if byte.is_ascii_alphabetic() || byte == b'_' {
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            tokens.push(Token {
                kind: Kind::Name,
                span: start..i,
            });
        } else if byte.is_ascii_digit()
            || (byte == b'.' && bytes.get(i + 1).is_some_and(u8::is_ascii_digit))
        {
            while i < bytes.len() {
                let b = bytes[i];
                let exponent_sign = (b == b'+' || b == b'-')
                    && matches!(bytes[i - 1], b'e' | b'E' | b'p' | b'P')
                    && !source[start..i].starts_with("0x");
                if b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || exponent_sign {
                    i += 1;
                } else {
                    break;
                }
            }
            tokens.push(Token {
                kind: Kind::Number,
                span: start..i,
            });
        } else {
            let rest = &source[i..];
            let length = ["...", "::", "->", "==", "~=", "<=", ">=", ".."]
                .iter()
                .find(|symbol| rest.starts_with(**symbol))
                .map_or_else(
                    || rest.chars().next().map_or(1, char::len_utf8),
                    |s| s.len(),
                );
            i += length;
            tokens.push(Token {
                kind: Kind::Symbol,
                span: start..i,
            });
        }
    }
    tokens
}

/// The level of a long bracket (`[[` is 0, `[==[` is 2) starting `bytes`.
fn long_bracket(bytes: &[u8]) -> Option<usize> {
    if bytes.first() != Some(&b'[') {
        return None;
    }
    let level = bytes[1..].iter().take_while(|&&b| b == b'=').count();
    (bytes.get(level + 1) == Some(&b'[')).then_some(level)
}

/// Where the long bracket of `level` opened before `from` closes (just past
/// it), or the end of `source`.
fn long_end(source: &str, from: usize, level: usize) -> usize {
    let close = format!("]{}]", "=".repeat(level));
    source[from..]
        .find(&close)
        .map_or(source.len(), |at| from + at + close.len())
}

#[cfg(test)]
mod tests;
