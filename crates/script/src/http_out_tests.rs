//! Roblox parity RP-05: `HttpService:Request`, `Get` and `Post` as server
//! Scripts use them, over a stand-in backend (the real one, with the
//! allowlist and address checks, is `axcenity_fetch`, tested there and
//! in the server).

use std::sync::{Arc, Mutex};

use axcenity_core::{ClassName, World};

use super::*;

/// Answers each request at the next poll: 200 with what was asked, 404 for
/// `/missing`, and refuses hosts other than `api.example.com`.
#[derive(Clone, Default)]
struct Echo {
    asked: Arc<Mutex<Vec<HttpCall>>>,
    ready: Vec<(u64, Result<HttpReply, String>)>,
}

impl HttpBackend for Echo {
    fn submit(&mut self, id: u64, call: HttpCall) -> Result<(), String> {
        if !call.url.starts_with("https://api.example.com/") {
            return Err("that host isn't in the game's HTTP allowlist".to_owned());
        }
        self.asked.lock().unwrap().push(call.clone());
        let reply = if call.url.ends_with("/missing") {
            HttpReply {
                status: 404,
                reason: "Not Found".to_owned(),
                headers: vec![],
                body: b"no".to_vec(),
            }
        } else {
            HttpReply {
                status: 200,
                reason: "OK".to_owned(),
                headers: vec![("x-echo".to_owned(), call.method.clone())],
                body: [call.method.as_bytes(), b" ", &call.body].concat(),
            }
        };
        self.ready.push((id, Ok(reply)));
        Ok(())
    }

    fn poll(&mut self) -> Vec<(u64, Result<HttpReply, String>)> {
        std::mem::take(&mut self.ready)
    }
}

fn run(runtime: &mut ScriptRuntime, world: &mut World, class: ClassName, source: &str) {
    let parent = match class {
        ClassName::LocalScript => world.starter_player_scripts(),
        _ => world.server_script_service(),
    };
    let script = world.create(class).unwrap();
    world.set_parent(script, Some(parent)).unwrap();
    runtime.start_script(world, script, "scripts/main.server.lua", source);
}

fn settle(runtime: &mut ScriptRuntime, world: &mut World) -> Vec<String> {
    for _ in 0..10 {
        runtime.step(world, 1.0 / 60.0);
        if !runtime.http_busy() {
            break;
        }
    }
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text.replace('\t', " "),
            OutputKind::Error => format!("error: {}", line.text),
            OutputKind::Warning => format!("warning: {}", line.text),
        })
        .collect()
}

fn server(backend: Option<Echo>) -> (ScriptRuntime, World) {
    let mut runtime = ScriptRuntime::new();
    runtime.set_dedicated();
    runtime.set_http(backend.map(|b| Box::new(b) as Box<dyn HttpBackend>));
    (runtime, World::new())
}

#[test]
fn a_server_script_gets_posts_and_reads_whole_answers() {
    let echo = Echo::default();
    let asked = echo.asked.clone();
    let (mut runtime, mut world) = server(Some(echo));
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        local http = game:GetService("HttpService")
        print("get", http:Get("https://api.example.com/scores?key=secret"))
        print("post", http:Post("https://api.example.com/scores", http:JSONEncode({ score = 10 })))
        local answer = http:Request({
            Url = "https://api.example.com/missing",
            Method = "delete",
            Headers = { ["X-Game"] = "castle", ["X-Try"] = 2 },
        })
        print("request", answer.Success, answer.StatusCode, answer.StatusMessage, answer.Body)
        local ok = http:Request({ Url = "https://api.example.com/x", Method = "PUT", Body = "b" })
        print("headers", ok.Headers["x-echo"])
        print(pcall(http.Get, http, "https://api.example.com/missing"))
    "#,
    );
    let out = settle(&mut runtime, &mut world);
    assert_eq!(out[0], "get GET ");
    assert_eq!(out[1], r#"post POST {"score":10}"#);
    assert_eq!(out[2], "request false 404 Not Found no");
    assert_eq!(out[3], "headers PUT");
    assert!(
        out[4].starts_with("false") && out[4].contains("answered 404 Not Found"),
        "{out:?}"
    );
    let asked = asked.lock().unwrap();
    assert_eq!(
        asked[1].headers,
        [("Content-Type".to_owned(), "application/json".to_owned())]
    );
    assert_eq!(asked[2].method, "DELETE");
    assert_eq!(
        asked[2].headers,
        [
            ("X-Game".to_owned(), "castle".to_owned()),
            ("X-Try".to_owned(), "2".to_owned())
        ]
    );
    // Every request is in the log, without its query (keys travel there).
    let log = runtime.take_http_log();
    assert_eq!(log.len(), 5);
    assert_eq!(log[0].url, "https://api.example.com/scores");
    assert_eq!(log[0].outcome, "200 OK");
    assert!(log[0].sent);
    assert_eq!(log[2].outcome, "404 Not Found");
    assert!(runtime.take_http_log().is_empty());
}

#[test]
fn a_refused_request_is_an_error_and_is_logged() {
    let (mut runtime, mut world) = server(Some(Echo::default()));
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        local http = game:GetService("HttpService")
        print(pcall(http.Get, http, "https://169.254.169.254/latest/meta-data?token=x"))
        print(pcall(http.Request, http, "not a table"))
        print(pcall(http.Post, http, "https://api.example.com/", { score = 1 }))
        print(pcall(http.Request, http, { Url = "https://api.example.com/", Headers = "x" }))
        print(pcall(function() return http.Teleport end))
    "#,
    );
    let out = settle(&mut runtime, &mut world);
    assert!(
        out[0].starts_with("false") && out[0].contains("allowlist"),
        "{out:?}"
    );
    assert!(out[1].contains("takes a table"), "{out:?}");
    assert!(out[2].contains("JSONEncode a table first"), "{out:?}");
    assert!(out[3].contains("Headers must be a table"), "{out:?}");
    assert!(out[4].contains("HttpService has no Teleport"), "{out:?}");
    let log = runtime.take_http_log();
    assert_eq!(log.len(), 1);
    assert!(!log[0].sent);
    assert_eq!(log[0].url, "https://169.254.169.254/latest/meta-data");
    assert!(log[0].outcome.starts_with("refused:"));
}

#[test]
fn without_a_dedicated_server_or_in_a_client_script_there_are_no_requests() {
    let (mut runtime, mut world) = server(None);
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        local http = game:GetService("HttpService")
        print(pcall(http.Get, http, "https://api.example.com/"))
        print(http:JSONEncode({ 1, 2 }))
    "#,
    );
    let out = settle(&mut runtime, &mut world);
    assert!(out[0].contains("dedicated server"), "{out:?}");
    assert_eq!(out[1], "[1,2]");
    let mut client = ScriptRuntime::new();
    let mut world = World::new();
    run(
        &mut client,
        &mut world,
        ClassName::LocalScript,
        r#"
        local http = game:GetService("HttpService")
        print(http:GenerateGUID(false) ~= nil)
        print(pcall(function() return http.Get end))
    "#,
    );
    client.step(&mut world, 1.0 / 60.0);
    let out: Vec<String> = client.take_output().into_iter().map(|l| l.text).collect();
    assert_eq!(out[0], "true");
    assert!(out[1].contains("only works in a Script"), "{out:?}");
}
