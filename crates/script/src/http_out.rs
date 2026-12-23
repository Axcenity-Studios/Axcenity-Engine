//! `HttpService:Request`, `Get` and `Post` (Roblox parity RP-05): HTTP
//! requests from the game's server Scripts, to the hosts the game's
//! allowlist names. Scripts only: a player's device never makes them.
//!
//! The runtime doesn't reach the network itself: the host gives it an
//! [`HttpBackend`] (`ScriptRuntime::set_http`), which the dedicated server
//! makes from `axcenity_fetch` and the game's allowlist. Without one (the
//! player, editor Play) a request is an error saying where they run. Each
//! call pauses the script until the answer comes ([`CALLS`], resumed by
//! [`poll`]), and every request, made or refused, is noted for the host's
//! Shield log (`ScriptRuntime::take_http_log`).

use std::collections::BTreeMap;
use std::time::Duration;
use web_time::Instant;

use axcenity_core::InstanceId;
use mlua::{Function, IntoLua, Lua, MultiValue, Table, Thread, Value};

use crate::scheduler;
use crate::sides;

/// What scripts' requests are checked as, for the side-only message.
pub const HTTP_REQUESTS: &str = "HttpService:Request";

/// A request waits at most this long for its backend (which has its own,
/// shorter timeout) before it's an error.
pub const SCRIPT_TIMEOUT: Duration = Duration::from_secs(20);

/// A request as a script made it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpCall {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// What came back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpReply {
    pub status: u16,
    pub reason: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// What makes the requests: the host's, with its allowlist and caps.
pub trait HttpBackend {
    /// Starts `call`, answered under `id` in `poll`; an error says why it
    /// can't go.
    fn submit(&mut self, id: u64, call: HttpCall) -> Result<(), String>;
    /// The requests that finished since the last poll.
    fn poll(&mut self) -> Vec<(u64, Result<HttpReply, String>)>;
}

/// One request, for the host's Shield log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpLog {
    pub method: String,
    /// The URL without its query (which may carry keys).
    pub url: String,
    /// The status, or why it failed or was refused.
    pub outcome: String,
    /// Whether it went (false: refused before it went).
    pub sent: bool,
    pub millis: u64,
    pub bytes: usize,
}

#[derive(Default)]
pub(crate) struct HttpOut {
    backend: Option<Box<dyn HttpBackend>>,
    next: u64,
    waiting: BTreeMap<u64, Paused>,
    log: Vec<HttpLog>,
}

struct Paused {
    thread: Thread,
    script: Option<InstanceId>,
    method: String,
    url: String,
    since: Instant,
}

fn with_out<T>(lua: &Lua, f: impl FnOnce(&mut HttpOut) -> T) -> T {
    if lua.app_data_ref::<HttpOut>().is_none() {
        lua.set_app_data(HttpOut::default());
    }
    let mut out = lua.app_data_mut::<HttpOut>().expect("set just above");
    f(&mut out)
}

/// Uses `backend` for this side's requests from now on.
pub(crate) fn set_backend(lua: &Lua, backend: Option<Box<dyn HttpBackend>>) {
    with_out(lua, |out| out.backend = backend);
}

/// The URL as the log keeps it: no query or fragment, which may carry
/// keys and tokens.
fn loggable(url: &str) -> String {
    let end = url.find(['?', '#']).unwrap_or(url.len());
    url[..end].chars().take(300).collect()
}

/// The Lua that pauses a script in each call, and turns the answer into
/// what `Get`, `Post` and `Request` return.
const CALLS: &str = r#"
local running, yield, error, ask, type, tostring = ...

local function call(method, ...)
    local _, is_main = running()
    if is_main then
        error("HttpService:" .. method .. " can only pause a script", 3)
    end
    ask(...)
    local ok, answer = yield()
    if not ok then
        error("HttpService:" .. method .. ": " .. tostring(answer), 3)
    end
    return answer
end

local http = {}

function http.Request(_, options)
    if type(options) ~= "table" then
        error("HttpService:Request takes a table: { Url = ..., Method = \"GET\", Headers = {...}, Body = \"...\" }", 2)
    end
    return call("Request", options.Method or "GET", options.Url, options.Headers, options.Body)
end

local function body_of(method, answer)
    if answer.Success then
        return answer.Body
    end
    error("HttpService:" .. method .. ": the server answered " .. answer.StatusCode
        .. " " .. answer.StatusMessage, 3)
end

function http.Get(_, url, headers)
    return body_of("Get", call("Get", "GET", url, headers, nil))
end

function http.Post(_, url, body, contentType, headers)
    if type(body) ~= "string" then
        error("HttpService:Post sends text: JSONEncode a table first", 2)
    end
    local sent = {}
    if type(headers) == "table" then
        for name, value in headers do
            sent[name] = value
        end
    end
    local typed = false
    for name in sent do
        if type(name) == "string" and string.lower(name) == "content-type" then
            typed = true
        end
    end
    if not typed then
        sent["Content-Type"] = contentType or "application/json"
    end
    return body_of("Post", call("Post", "POST", url, sent, body))
end

return http
"#;

struct Calls(Table);

fn calls(lua: &Lua) -> mlua::Result<Table> {
    if let Some(calls) = lua.app_data_ref::<Calls>() {
        return Ok(calls.0.clone());
    }
    let coroutine: Table = lua.globals().raw_get("coroutine")?;
    let ask = lua.create_function(|lua, args: MultiValue| ask(lua, args))?;
    let http: Table = lua.load(CALLS).set_name("=[engine]").call((
        coroutine.raw_get::<Function>("running")?,
        coroutine.raw_get::<Function>("yield")?,
        lua.globals().raw_get::<Function>("error")?,
        ask,
        lua.globals().raw_get::<Function>("type")?,
        lua.globals().raw_get::<Function>("tostring")?,
    ))?;
    lua.set_app_data(Calls(http.clone()));
    Ok(http)
}

/// `HttpService.Request` and friends, for `HttpService`'s `__index`.
pub(crate) fn member(lua: &Lua, name: &str) -> mlua::Result<Option<Function>> {
    if !matches!(name, "Request" | "Get" | "Post") {
        return Ok(None);
    }
    sides::check(lua, HTTP_REQUESTS)?;
    Ok(Some(calls(lua)?.raw_get(name)?))
}

fn text(lua: &Lua, value: &Value, what: &str) -> mlua::Result<String> {
    match value {
        Value::String(text) => Ok(text.to_str()?.to_owned()),
        other => Err(mlua::Error::runtime(format!(
            "{what} must be text, not a {}",
            crate::types::type_name(lua, other)
        ))),
    }
}

/// Called from [`CALLS`]: hands the request to the backend and remembers
/// who waits for it.
fn ask(lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    let args: Vec<Value> = args.into_iter().collect();
    let arg = |n: usize| args.get(n).cloned().unwrap_or(Value::Nil);
    let method = text(lua, &arg(0), "Method")?.to_ascii_uppercase();
    let url = match arg(1) {
        Value::Nil => return Err(mlua::Error::runtime("give the URL")),
        url => text(lua, &url, "the URL")?,
    };
    let mut headers = Vec::new();
    match arg(2) {
        Value::Nil => {}
        Value::Table(table) => {
            for pair in table.pairs::<Value, Value>() {
                let (name, value) = pair?;
                headers.push((
                    text(lua, &name, "a header's name")?,
                    match value {
                        Value::Integer(n) => n.to_string(),
                        Value::Number(n) => n.to_string(),
                        other => text(lua, &other, "a header's value")?,
                    },
                ));
            }
            headers.sort();
        }
        other => {
            return Err(mlua::Error::runtime(format!(
                "Headers must be a table of names and values, not a {}",
                crate::types::type_name(lua, &other)
            )));
        }
    }
    let body = match arg(3) {
        Value::Nil => Vec::new(),
        Value::String(body) => body.as_bytes().to_vec(),
        other => {
            return Err(mlua::Error::runtime(format!(
                "Body must be text (JSONEncode a table first), not a {}",
                crate::types::type_name(lua, &other)
            )));
        }
    };
    let call = HttpCall {
        method: method.clone(),
        url: url.clone(),
        headers,
        body,
    };
    let thread = lua.current_thread();
    let script = scheduler::running_script(lua);
    with_out(lua, |out| {
        let refused = |out: &mut HttpOut, why: String| {
            out.log.push(HttpLog {
                method: method.clone(),
                url: loggable(&url),
                outcome: format!("refused: {why}"),
                sent: false,
                millis: 0,
                bytes: 0,
            });
            Err(mlua::Error::runtime(why))
        };
        let Some(backend) = out.backend.as_mut() else {
            return refused(
                out,
                "HTTP requests are made on a dedicated server (axcenity-server), to the hosts \
                 in the game's allowlist; this game isn't running on one"
                    .to_owned(),
            );
        };
        out.next += 1;
        let id = out.next;
        if let Err(why) = backend.submit(id, call) {
            return refused(out, why);
        }
        out.waiting.insert(
            id,
            Paused {
                thread,
                script,
                method,
                url: loggable(&url),
                since: Instant::now(),
            },
        );
        Ok(())
    })
}

fn reply_table(lua: &Lua, reply: HttpReply) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    table.raw_set("Success", (200..300).contains(&reply.status))?;
    table.raw_set("StatusCode", reply.status)?;
    table.raw_set("StatusMessage", reply.reason)?;
    let headers = lua.create_table()?;
    for (name, value) in reply.headers {
        headers.raw_set(name, value)?;
    }
    table.raw_set("Headers", headers)?;
    table.raw_set("Body", lua.create_string(&reply.body)?)?;
    Ok(table)
}

/// Resumes every script whose request finished (and those that waited too
/// long), and notes each for the log.
pub(crate) fn poll(lua: &Lua) {
    let done = with_out(lua, |out| match out.backend.as_mut() {
        Some(backend) if !out.waiting.is_empty() => backend.poll(),
        _ => Vec::new(),
    });
    let now = Instant::now();
    let mut finished: Vec<(Paused, Result<HttpReply, String>)> = with_out(lua, |out| {
        let mut finished = Vec::new();
        for (id, result) in done {
            if let Some(paused) = out.waiting.remove(&id) {
                finished.push((paused, result));
            }
        }
        let late: Vec<u64> = out
            .waiting
            .iter()
            .filter(|(_, paused)| now - paused.since >= SCRIPT_TIMEOUT)
            .map(|(id, _)| *id)
            .collect();
        for id in late {
            if let Some(paused) = out.waiting.remove(&id) {
                finished.push((paused, Err("no answer in time".to_owned())));
            }
        }
        finished
    });
    for (paused, result) in finished.drain(..) {
        let millis = paused.since.elapsed().as_millis() as u64;
        let (outcome, bytes) = match &result {
            Ok(reply) => (
                format!("{} {}", reply.status, reply.reason)
                    .trim()
                    .to_owned(),
                reply.body.len(),
            ),
            Err(why) => (format!("failed: {why}"), 0),
        };
        with_out(lua, |out| {
            out.log.push(HttpLog {
                method: paused.method.clone(),
                url: paused.url.clone(),
                outcome,
                sent: true,
                millis,
                bytes,
            });
        });
        let answer = match result.map(|reply| reply_table(lua, reply)) {
            Ok(Ok(table)) => vec![Value::Boolean(true), Value::Table(table)],
            Ok(Err(err)) => vec![
                Value::Boolean(false),
                err.to_string().into_lua(lua).unwrap_or(Value::Nil),
            ],
            Err(why) => vec![
                Value::Boolean(false),
                why.into_lua(lua).unwrap_or(Value::Nil),
            ],
        };
        scheduler::resume_as(
            lua,
            &paused.thread,
            MultiValue::from_vec(answer),
            paused.script,
        );
    }
}

/// The requests made or refused since the last take, for the Shield log.
pub(crate) fn take_log(lua: &Lua) -> Vec<HttpLog> {
    with_out(lua, |out| std::mem::take(&mut out.log))
}

/// Forgets the requests `script` waits on (it stopped).
pub(crate) fn forget_script(lua: &Lua, script: InstanceId) {
    if let Some(mut out) = lua.app_data_mut::<HttpOut>() {
        out.waiting
            .retain(|_, paused| paused.script != Some(script));
    }
}

/// Whether a script waits on a request (tests).
pub(crate) fn busy(lua: &Lua) -> bool {
    lua.app_data_ref::<HttpOut>()
        .is_some_and(|out| !out.waiting.is_empty())
}
