use std::sync::Mutex;

use axcenity_mcp::{Class, Kind, Param, Profile, ToolSpec};
use serde_json::{Value, json};

use crate::chat::{LEFT_OUT, Raw, ToolResult, fit, salvage_calls};
use crate::http::{Http, Request, Response, allowed};
use crate::provider::{
    Connection, Preset, ToolSet, connections_from_text, connections_to_text, key_host,
};
use crate::{Ask, AskError, Format, Stop, Turn, ask, list_models, tools_for};

const CREATE: ToolSpec = ToolSpec {
    name: "object_create",
    title: "Create",
    summary: "Make one object.",
    profile: Profile::Lite,
    class: Class::Add,
    idempotent: false,
    params: &[
        Param::required("kind", Kind::String, "what to make"),
        Param::optional("name", Kind::String, "its name"),
    ],
};

const CAPTURE: ToolSpec = ToolSpec {
    name: "view_capture",
    title: "Capture",
    summary: "A picture of the scene.",
    profile: Profile::Standard,
    class: Class::Read,
    idempotent: true,
    params: &[],
};

const LEVEL: ToolSpec = ToolSpec {
    name: "level",
    title: "Level",
    summary: "Levels.",
    profile: Profile::Full,
    class: Class::Modify,
    idempotent: false,
    params: &[],
};

const ALL: &[&ToolSpec] = &[&CREATE, &CAPTURE, &LEVEL];

/// A request as sent: its address, headers and body.
type Sent = (String, Vec<(String, String)>, Option<Value>);

/// Answers from a list, and keeps what was sent.
#[derive(Default)]
struct Fake {
    answers: Mutex<Vec<Response>>,
    sent: Mutex<Vec<Sent>>,
}

impl Fake {
    fn answering(answers: Vec<(u16, Value)>) -> Fake {
        let fake = Fake::default();
        *fake.answers.lock().unwrap() = answers
            .into_iter()
            .rev()
            .map(|(status, body)| Response {
                status,
                body: body.to_string(),
            })
            .collect();
        fake
    }

    fn body(&self, index: usize) -> Value {
        self.sent.lock().unwrap()[index].2.clone().unwrap()
    }

    fn header(&self, index: usize, name: &str) -> Option<String> {
        self.sent.lock().unwrap()[index]
            .1
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.clone())
    }

    fn url(&self, index: usize) -> String {
        self.sent.lock().unwrap()[index].0.clone()
    }
}

impl Http for Fake {
    fn send(&self, request: Request) -> Result<Response, String> {
        self.sent.lock().unwrap().push((
            request.url.clone(),
            request
                .headers
                .iter()
                .map(|(n, v)| ((*n).to_owned(), v.clone()))
                .collect(),
            request
                .body
                .as_deref()
                .map(|b| serde_json::from_str(b).unwrap()),
        ));
        self.answers
            .lock()
            .unwrap()
            .pop()
            .ok_or_else(|| "connection refused".to_owned())
    }
}

fn claude(model: &str) -> Connection {
    let mut connection = Connection::new(Preset::Anthropic, "a1");
    connection.model = model.to_owned();
    connection
}

fn ollama() -> Connection {
    let mut connection = Connection::new(Preset::Ollama, "o1");
    connection.model = "qwen3:8b".to_owned();
    connection
}

fn asking<'a>(connection: &'a Connection, key: Option<&'a str>, turns: &'a [Turn]) -> Ask<'a> {
    Ask {
        connection,
        key,
        system: "Be brief.",
        tools: ALL,
        turns,
    }
}

fn claude_tool_answer() -> Value {
    json!({
        "content": [
            {"type": "thinking", "thinking": "", "signature": "sig-1"},
            {"type": "text", "text": "Making it."},
            {"type": "tool_use", "id": "toolu_1", "name": "object_create", "input": {"kind": "Block"}},
        ],
        "stop_reason": "tool_use",
        "usage": {"input_tokens": 10, "cache_read_input_tokens": 90, "output_tokens": 5},
    })
}

#[test]
fn claude_gets_its_version_key_tools_caching_and_fallback() {
    let fake = Fake::answering(vec![(200, claude_tool_answer())]);
    let connection = claude("claude-opus-5-6");
    let turns = [Turn::User("make a block".into())];
    let reply = ask(&fake, &asking(&connection, Some("sk-test"), &turns)).unwrap();
    assert_eq!(fake.url(0), "https://api.anthropic.com/v1/messages");
    assert_eq!(
        fake.header(0, "anthropic-version").as_deref(),
        Some("2026-10-21")
    );
    assert_eq!(fake.header(0, "x-api-key").as_deref(), Some("sk-test"));
    assert_eq!(
        fake.header(0, "anthropic-beta").as_deref(),
        Some("server-side-fallback-2026-07-01")
    );
    let body = fake.body(0);
    assert_eq!(body["fallbacks"], "default");
    assert_eq!(body["cache_control"]["type"], "ephemeral");
    assert_eq!(body["system"], "Be brief.");
    assert_eq!(body["tools"][0]["name"], "object_create");
    assert_eq!(body["tools"][0]["input_schema"]["required"][0], "kind");
    assert!(body.get("temperature").is_none());
    assert_eq!(body["messages"][0]["role"], "user");

    assert_eq!(reply.stop, Stop::Tools);
    assert_eq!(reply.text, "Making it.");
    assert_eq!(reply.calls[0].name, "object_create");
    assert_eq!(reply.calls[0].args["kind"], "Block");
    assert_eq!(reply.usage.input, 100);
    assert_eq!(reply.usage.cached, 90);
}

#[test]
fn haiku_gets_no_fallback() {
    let fake = Fake::answering(vec![(
        200,
        json!({"content": [], "stop_reason": "end_turn"}),
    )]);
    let connection = claude("claude-haiku-5-5");
    let turns = [Turn::User("hi".into())];
    ask(&fake, &asking(&connection, Some("k"), &turns)).unwrap();
    assert!(fake.header(0, "anthropic-beta").is_none());
    assert!(fake.body(0).get("fallbacks").is_none());
}

#[test]
fn claude_gets_its_own_answer_back_unchanged_and_results_in_one_message() {
    let fake = Fake::answering(vec![
        (200, claude_tool_answer()),
        (
            200,
            json!({"content": [{"type": "text", "text": "Done."}], "stop_reason": "end_turn"}),
        ),
    ]);
    let connection = claude("claude-opus-5-6");
    let mut turns = vec![Turn::User("make a block".into())];
    let reply = ask(&fake, &asking(&connection, Some("k"), &turns)).unwrap();
    turns.push(reply.turn());
    turns.push(Turn::Results(vec![ToolResult {
        id: "toolu_1".into(),
        name: "object_create".into(),
        text: "made 20 Part \"Block\"".into(),
        is_error: false,
        png: None,
    }]));
    turns.push(Turn::User("thanks".into()));
    let done = ask(&fake, &asking(&connection, Some("k"), &turns)).unwrap();
    assert_eq!(done.stop, Stop::Done);
    let messages = fake.body(1)["messages"].clone();
    // The thinking block and its signature went back as they came.
    assert_eq!(messages[1]["content"][0]["signature"], "sig-1");
    assert_eq!(messages[1]["content"].as_array().unwrap().len(), 3);
    // The result and the next words share one user message.
    assert_eq!(messages.as_array().unwrap().len(), 3);
    assert_eq!(messages[2]["content"][0]["type"], "tool_result");
    assert_eq!(messages[2]["content"][0]["tool_use_id"], "toolu_1");
    assert_eq!(messages[2]["content"][1]["text"], "thanks");
}

#[test]
fn a_declined_turn_answered_by_the_fallback_keeps_only_the_fallback_part() {
    let fake = Fake::answering(vec![(
        200,
        json!({
            "content": [
                {"type": "tool_use", "id": "bad", "name": "object_create", "input": {}},
                {"type": "fallback", "model": "claude-opus-4-8"},
                {"type": "text", "text": "Here you go."},
            ],
            "stop_reason": "end_turn",
        }),
    )]);
    let connection = claude("claude-opus-5-6");
    let turns = [Turn::User("hi".into())];
    let reply = ask(&fake, &asking(&connection, Some("k"), &turns)).unwrap();
    assert!(reply.calls.is_empty());
    assert_eq!(reply.text, "Here you go.");
    let raw = reply.raw.unwrap().value;
    assert_eq!(raw[0]["type"], "fallback");
    assert_eq!(raw.as_array().unwrap().len(), 2);
}

#[test]
fn a_refusal_says_why_and_runs_nothing() {
    let fake = Fake::answering(vec![(
        200,
        json!({
            "content": [{"type": "tool_use", "id": "t", "name": "object_create", "input": {}}],
            "stop_reason": "refusal",
            "stop_details": {"type": "refusal", "explanation": "not this"},
        }),
    )]);
    let connection = claude("claude-haiku-5-5");
    let turns = [Turn::User("hi".into())];
    let reply = ask(&fake, &asking(&connection, Some("k"), &turns)).unwrap();
    assert_eq!(reply.stop, Stop::Refused("not this".into()));
    assert!(reply.calls.is_empty());
}

#[test]
fn chat_completions_take_tools_as_functions_and_results_as_tool_messages() {
    let fake = Fake::answering(vec![
        (
            200,
            json!({"choices": [{"message": {
                "role": "assistant",
                "content": null,
                "reasoning_content": "thinking out loud",
                "tool_calls": [{"id": "c1", "type": "function", "function": {"name": "object_create", "arguments": "{\"kind\":\"Block\"}"}, "extra_content": {"google": {"thought_signature": "ts"}}}],
            }, "finish_reason": "tool_calls"}], "usage": {"prompt_tokens": 50, "completion_tokens": 7}}),
        ),
        (
            200,
            json!({"choices": [{"message": {"role": "assistant", "content": "Done."}, "finish_reason": "stop"}]}),
        ),
    ]);
    let connection = ollama();
    let mut turns = vec![Turn::User("make a block".into())];
    let reply = ask(&fake, &asking(&connection, None, &turns)).unwrap();
    assert_eq!(fake.url(0), "http://localhost:11434/v1/chat/completions");
    // No key: no Authorization header at all.
    assert!(fake.header(0, "authorization").is_none());
    let body = fake.body(0);
    assert_eq!(body["messages"][0]["role"], "system");
    assert_eq!(body["tools"][0]["type"], "function");
    assert_eq!(body["tools"][0]["function"]["parameters"]["type"], "object");
    assert!(body.get("max_tokens").is_none() && body.get("temperature").is_none());
    assert_eq!(reply.stop, Stop::Tools);
    assert_eq!(reply.calls[0].args["kind"], "Block");
    assert_eq!(reply.usage.input, 50);

    turns.push(reply.turn());
    turns.push(Turn::Results(vec![ToolResult {
        id: "c1".into(),
        name: "object_create".into(),
        text: "made it".into(),
        is_error: false,
        png: None,
    }]));
    ask(&fake, &asking(&connection, None, &turns)).unwrap();
    let messages = fake.body(1)["messages"].clone();
    let sent_back = &messages[2];
    // Its own fields survive (Gemini's thought signature); its reasoning
    // text doesn't go back.
    assert_eq!(
        sent_back["tool_calls"][0]["extra_content"]["google"]["thought_signature"],
        "ts"
    );
    assert!(sent_back.get("reasoning_content").is_none());
    assert_eq!(messages[3]["role"], "tool");
    assert_eq!(messages[3]["tool_call_id"], "c1");
}

#[test]
fn switching_providers_sends_the_neutral_form() {
    let fake = Fake::answering(vec![(
        200,
        json!({"content": [], "stop_reason": "end_turn"}),
    )]);
    let turns = vec![
        Turn::User("make a block".into()),
        Turn::Assistant {
            text: String::new(),
            calls: vec![crate::ToolCall {
                id: "c1".into(),
                name: "object_create".into(),
                args: json!({"kind": "Block"}).as_object().unwrap().clone(),
            }],
            raw: Some(Raw {
                format: Format::OpenAi,
                address: "http://localhost:11434/v1".into(),
                value: json!({"role": "assistant", "weird": true}),
            }),
        },
        Turn::Results(vec![ToolResult {
            id: "c1".into(),
            name: "object_create".into(),
            text: "error bad_value: no".into(),
            is_error: true,
            png: Some(vec![1, 2, 3]),
        }]),
    ];
    let connection = claude("claude-sonnet-5-6");
    ask(&fake, &asking(&connection, Some("k"), &turns)).unwrap();
    let messages = fake.body(0)["messages"].clone();
    assert_eq!(messages[1]["content"][0]["type"], "tool_use");
    assert_eq!(messages[1]["content"][0]["input"]["kind"], "Block");
    assert_eq!(messages[2]["content"][0]["is_error"], true);
    // Claude reads the picture.
    assert_eq!(messages[2]["content"][0]["content"][1]["type"], "image");
}

#[test]
fn odd_tool_calls_from_local_servers_still_run() {
    let fake = Fake::answering(vec![(
        200,
        json!({"choices": [{"message": {"role": "assistant", "content": "",
            "tool_calls": [{"function": {"name": "object_create", "arguments": {"kind": "Sphere"}}}]}}]}),
    )]);
    let connection = ollama();
    let turns = [Turn::User("ball".into())];
    let reply = ask(&fake, &asking(&connection, None, &turns)).unwrap();
    assert_eq!(reply.calls[0].id, "call_1");
    assert_eq!(reply.calls[0].args["kind"], "Sphere");
    let raw = reply.raw.unwrap().value;
    assert_eq!(raw["tool_calls"][0]["id"], "call_1");
    assert!(raw["tool_calls"][0]["function"]["arguments"].is_string());
}

#[test]
fn a_tool_call_written_as_text_is_read_back_out() {
    let fake = Fake::answering(vec![(
        200,
        json!({"choices": [{"message": {"role": "assistant", "content":
            "<tool_call>\n{\"name\": \"object_create\", \"arguments\": {\"kind\": \"Block\"}}\n</tool_call>"}}]}),
    )]);
    let connection = ollama();
    let turns = [Turn::User("block".into())];
    let reply = ask(&fake, &asking(&connection, None, &turns)).unwrap();
    assert!(reply.salvaged);
    assert_eq!(reply.stop, Stop::Tools);
    assert_eq!(reply.calls[0].name, "object_create");
    assert!(reply.text.is_empty());
    // Text that only mentions a tool isn't a call.
    assert!(salvage_calls("use object_create to make it", &["object_create"]).is_empty());
    assert!(
        salvage_calls(
            "{\"name\": \"rm_rf\", \"arguments\": {}}",
            &["object_create"]
        )
        .is_empty()
    );
    let fenced = "```json\n{\"name\": \"object_create\", \"parameters\": \"{\\\"kind\\\":\\\"Wedge\\\"}\"}\n```";
    assert_eq!(
        salvage_calls(fenced, &["object_create"])[0].args["kind"],
        "Wedge"
    );
}

#[test]
fn errors_say_what_to_do() {
    let fake = Fake::answering(vec![
        (
            401,
            json!({"type": "error", "error": {"type": "authentication_error", "message": "invalid x-api-key"}}),
        ),
        (404, json!({"error": "model \"qwen9\" not found"})),
    ]);
    let connection = claude("claude-opus-5-6");
    let turns = [Turn::User("hi".into())];
    let error = ask(&fake, &asking(&connection, Some("bad"), &turns)).unwrap_err();
    let text = error.to_string();
    assert!(
        text.contains("key") && text.contains("invalid x-api-key"),
        "{text}"
    );
    let error = ask(&fake, &asking(&ollama(), None, &turns)).unwrap_err();
    assert!(error.to_string().contains("qwen9"), "{error}");
    let error = ask(&fake, &asking(&ollama(), None, &turns)).unwrap_err();
    assert!(matches!(error, AskError::NoAnswer { .. }));
    assert!(error.to_string().contains("server is running"));
}

#[test]
fn model_lists_come_sorted_from_either_shape() {
    let fake = Fake::answering(vec![
        (
            200,
            json!({"data": [{"id": "claude-sonnet-5-6"}, {"id": "claude-haiku-5-5"}]}),
        ),
        (
            200,
            json!({"object": "list", "data": [{"id": "models/gemini-x"}, {"id": "llama3.2"}]}),
        ),
    ]);
    let models = list_models(&fake, &claude(""), Some("k")).unwrap();
    assert_eq!(models, ["claude-haiku-5-5", "claude-sonnet-5-6"]);
    assert_eq!(fake.url(0), "https://api.anthropic.com/v1/models?limit=100");
    let models = list_models(&fake, &ollama(), None).unwrap();
    assert_eq!(models, ["gemini-x", "llama3.2"]);
    assert_eq!(fake.url(1), "http://localhost:11434/v1/models");
}

#[test]
fn small_contexts_lose_old_results_first_then_old_exchanges() {
    let long = "x".repeat(3500);
    let result = |text: &str| {
        Turn::Results(vec![ToolResult {
            id: "1".into(),
            name: "scene_inspect".into(),
            text: text.into(),
            is_error: false,
            png: None,
        }])
    };
    let assistant = |text: &str| Turn::Assistant {
        text: text.into(),
        calls: Vec::new(),
        raw: None,
    };
    let turns = vec![
        Turn::User("first".into()),
        assistant("looking"),
        result(&long),
        assistant("found it"),
        Turn::User("second".into()),
        assistant("looking again"),
        result(&long),
    ];
    // Everything fits: unchanged.
    assert_eq!(fit(&turns, 100_000), turns);
    // The old result goes, the newest exchange stays whole.
    let fitted = fit(&turns, 1_300);
    assert_eq!(fitted.len(), turns.len());
    let Turn::Results(old) = &fitted[2] else {
        panic!()
    };
    assert_eq!(old[0].text, LEFT_OUT);
    let Turn::Results(new) = &fitted[6] else {
        panic!()
    };
    assert_eq!(new[0].text, long);
    // Smaller still: the first exchange is left out whole.
    let fitted = fit(&turns, 1_020);
    assert_eq!(fitted[0], Turn::User("second".into()));
    assert_eq!(fitted.len(), 3);
}

#[test]
fn plain_http_only_goes_to_this_computer_or_the_local_network() {
    for url in [
        "https://api.openai.com/v1",
        "http://localhost:11434/v1",
        "http://127.0.0.1:1234/v1",
        "http://192.168.1.20:11434/v1",
        "http://10.0.0.5/v1",
        "http://[::1]:8080/v1",
        "http://gpu-box.local:8000/v1",
    ] {
        assert!(allowed(url), "{url}");
    }
    for url in [
        "http://api.example.com/v1",
        "http://8.8.8.8/v1",
        "http://localhost.example.com/v1",
        "http://user@evil.com/v1",
        "ftp://localhost/",
    ] {
        assert!(!allowed(url), "{url}");
    }
}

#[test]
fn local_models_get_the_basic_tools_and_no_pictures_by_default() {
    let tools: Vec<&str> = tools_for(&ollama(), ALL).iter().map(|t| t.name).collect();
    assert_eq!(tools, ["object_create"]);
    let tools: Vec<&str> = tools_for(&claude("x"), ALL)
        .iter()
        .map(|t| t.name)
        .collect();
    assert_eq!(tools, ["object_create", "view_capture"]);
    let mut everything = claude("x");
    everything.tools = ToolSet::Full;
    everything.pictures = false;
    let tools: Vec<&str> = tools_for(&everything, ALL).iter().map(|t| t.name).collect();
    assert_eq!(tools, ["object_create", "level"]);
}

#[test]
fn connections_round_trip_without_keys() {
    let mut connection = claude("claude-opus-5-6");
    connection.name = "Work".into();
    let text = connections_to_text(&[connection.clone(), ollama()]);
    assert!(!text.contains("key"));
    assert_eq!(connections_from_text(&text), vec![connection, ollama()]);
    assert!(connections_from_text("not json").is_empty());
    assert_eq!(key_host("a1\nhost=evil"), "assistant-a1hostevil.axcenity");
    assert_eq!(claude("m").title(), "m · Anthropic");
    assert_eq!(Preset::ALL.len(), 12);
    for preset in Preset::ALL {
        assert!(allowed(preset.address()), "{preset:?}");
    }
}

#[test]
fn a_request_never_prints_its_key() {
    let connection = claude("m");
    let turns = [Turn::User("hi".into())];
    let request = crate::anthropic::request(&asking(&connection, Some("sk-secret"), &turns));
    assert!(!format!("{request:?}").contains("sk-secret"));
}
