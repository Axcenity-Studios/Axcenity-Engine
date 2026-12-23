//! The Assistant panel against a provider that answers from a list: the
//! model's calls change the open world as undo steps, results go back to
//! it, a destructive call waits for the user's Allow, keys stay out of
//! the settings, and the panel draws.

use std::sync::{Arc, Mutex};

use axcenity_assistant::http::{Http, Request, Response};
use axcenity_assistant::{Connection, Preset, ToolSet};
use axcenity_mcp::Mode;
use axcenity_repo::credentials::MemoryCredentials;
use eframe::egui;
use serde_json::{Value, json};

use super::super::EditorApp;
use super::super::tests::copy_of_example;
use super::{MOST_ROUNDS, Shown};

/// Answers each request with the next answer, and keeps the bodies sent.
#[derive(Default)]
struct Provider {
    answers: Mutex<Vec<Value>>,
    sent: Mutex<Vec<(Request, Value)>>,
    /// Keeps answering this once the list is used up.
    forever: Option<Value>,
}

impl Http for Provider {
    fn send(&self, request: Request) -> Result<Response, String> {
        let body: Value = request
            .body
            .as_deref()
            .map_or(Value::Null, |body| serde_json::from_str(body).unwrap());
        let answer = {
            let mut answers = self.answers.lock().unwrap();
            if answers.is_empty() {
                self.forever.clone()
            } else {
                Some(answers.remove(0))
            }
        };
        self.sent.lock().unwrap().push((request, body));
        let answer = answer.ok_or("no more answers")?;
        Ok(Response {
            status: 200,
            body: answer.to_string(),
        })
    }
}

/// A Chat Completions answer calling `tool` with `args`.
fn calls(tool: &str, args: Value) -> Value {
    json!({"choices": [{"message": {"role": "assistant", "content": null, "tool_calls": [
        {"id": format!("call_{tool}"), "type": "function", "function": {"name": tool, "arguments": args.to_string()}}
    ]}, "finish_reason": "tool_calls"}], "usage": {"prompt_tokens": 100, "completion_tokens": 10}})
}

fn says(text: &str) -> Value {
    json!({"choices": [{"message": {"role": "assistant", "content": text}, "finish_reason": "stop"}]})
}

struct Open {
    app: EditorApp,
    provider: Arc<Provider>,
    folder: std::path::PathBuf,
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn open(test: &str, answers: Vec<Value>) -> Open {
    open_with(
        test,
        Provider {
            answers: Mutex::new(answers),
            ..Default::default()
        },
    )
}

fn open_with(test: &str, provider: Provider) -> Open {
    let folder = copy_of_example("part", test);
    let mut app = EditorApp::new(Some(&folder));
    assert!(app.project.is_some());
    let provider = Arc::new(provider);
    app.assistant.http = provider.clone();
    app.assistant
        .set_store(Arc::new(MemoryCredentials::default()));
    let mut connection = Connection::new(Preset::Ollama, "test");
    connection.model = "qwen3:8b".into();
    app.assistant.connections.push(connection);
    // The editor runs a frame before anyone can type.
    app.assistant_frame(&egui::Context::default());
    Open {
        app,
        provider,
        folder,
    }
}

/// Sends `text` and runs frames until the assistant is done or waits for
/// the user.
fn chat(open: &mut Open, ctx: &egui::Context, text: &str) {
    open.app.assistant.input = text.into();
    open.app.assistant_send(ctx);
    settle(open, ctx);
}

fn settle(open: &mut Open, ctx: &egui::Context) {
    settle_within(&mut open.app, ctx, std::time::Duration::from_secs(5));
}

fn settle_within(app: &mut EditorApp, ctx: &egui::Context, most: std::time::Duration) {
    let start = std::time::Instant::now();
    while start.elapsed() < most {
        app.assistant_frame(ctx);
        if !app.assistant.busy() || app.assistant.waiting_for_user().is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("the assistant never finished");
}

#[test]
fn the_models_call_changes_the_world_as_an_undo_step_and_its_result_goes_back() {
    let mut open = open(
        "assistant-create",
        vec![
            calls(
                "object_create",
                json!({"kind": "Block", "name": "Crate", "color": [1, 0, 0]}),
            ),
            says("I made a red **Crate**."),
        ],
    );
    let ctx = egui::Context::default();
    chat(&mut open, &ctx, "add a red crate");
    let world = &open.app.world;
    assert!(
        world.find_first_child(world.workspace(), "Crate").is_some(),
        "{:?}",
        open.app.assistant.shown
    );
    let label = open.app.history.undo_label().unwrap_or_default();
    assert!(label.starts_with("AI (qwen3:8b)"), "{label}");
    let sent = open.provider.sent.lock().unwrap();
    assert_eq!(sent.len(), 2);
    // Small local models get the basic tools only.
    let tools: Vec<&str> = sent[0].1["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["function"]["name"].as_str().unwrap())
        .collect();
    assert!(
        tools.contains(&"object_create") && !tools.contains(&"batch"),
        "{tools:?}"
    );
    let messages = sent[1].1["messages"].as_array().unwrap();
    let result = messages.last().unwrap();
    assert_eq!(result["role"], "tool");
    assert!(
        result["content"].as_str().unwrap().contains("Crate"),
        "{result}"
    );
    drop(sent);
    assert!(
        matches!(open.app.assistant.shown.last(), Some(Shown::Model(text)) if text.contains("Crate"))
    );
    assert!(
        open.app
            .assistant
            .shown
            .iter()
            .any(|shown| matches!(shown, Shown::Tool { failed: false, .. }))
    );
}

#[test]
fn the_selection_goes_with_the_users_words() {
    let mut open = open("assistant-selection", vec![says("It's a Block.")]);
    let world = &open.app.world;
    let block = world.find_first_child(world.workspace(), "Block").unwrap();
    open.app.selection = vec![block];
    let ctx = egui::Context::default();
    chat(&mut open, &ctx, "what is this?");
    let sent = open.provider.sent.lock().unwrap();
    let user = sent[0].1["messages"][1]["content"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(user.starts_with("what is this?"), "{user}");
    assert!(
        user.contains("Selected in the editor:") && user.contains("\"Block\""),
        "{user}"
    );
}

#[test]
fn a_destructive_call_waits_for_the_user_and_no_changes_nothing() {
    let mut open = open(
        "assistant-confirm",
        vec![
            calls("object_create", json!({"kind": "Block", "name": "Extra"})),
            calls("project_save", json!({})),
            says("OK, I won't save."),
        ],
    );
    let ctx = egui::Context::default();
    let saved_before = std::fs::read_to_string(open.folder.join("world.json")).unwrap();
    chat(&mut open, &ctx, "add a part and save");
    let preview = open.app.assistant.waiting_for_user().map(str::to_owned);
    assert!(preview.is_some(), "{:?}", open.app.assistant.shown);
    // The model never saw the token: nothing was sent while it waits.
    assert_eq!(open.provider.sent.lock().unwrap().len(), 2);
    open.app.assistant.answer = Some(false);
    settle(&mut open, &ctx);
    assert_eq!(
        std::fs::read_to_string(open.folder.join("world.json")).unwrap(),
        saved_before
    );
    let sent = open.provider.sent.lock().unwrap();
    let declined = sent[2].1["messages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert!(
        declined["content"]
            .as_str()
            .unwrap()
            .contains("the user said no"),
        "{declined}"
    );
}

#[test]
fn allowing_a_destructive_call_runs_it_once() {
    let mut open = open(
        "assistant-allow",
        vec![
            calls("object_create", json!({"kind": "Block", "name": "Extra"})),
            calls("project_save", json!({})),
            says("Saved."),
        ],
    );
    let ctx = egui::Context::default();
    chat(&mut open, &ctx, "add a part and save");
    assert!(open.app.assistant.waiting_for_user().is_some());
    open.app.assistant.answer = Some(true);
    settle(&mut open, &ctx);
    let saved = std::fs::read_to_string(open.folder.join("world.json")).unwrap();
    assert!(saved.contains("Extra"), "the save ran");
    assert!(
        matches!(open.app.assistant.shown.last(), Some(Shown::Model(text)) if text == "Saved.")
    );
}

#[test]
fn look_only_refuses_changes_and_tells_the_model() {
    let mut open = open(
        "assistant-read",
        vec![
            calls("object_create", json!({"kind": "Block", "name": "Nope"})),
            says("I can't change things in this mode."),
        ],
    );
    open.app.assistant.mode = Mode::Read;
    let ctx = egui::Context::default();
    chat(&mut open, &ctx, "add a part");
    let world = &open.app.world;
    assert!(world.find_first_child(world.workspace(), "Nope").is_none());
    let sent = open.provider.sent.lock().unwrap();
    let refused = sent[1].1["messages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert!(
        refused["content"]
            .as_str()
            .unwrap()
            .starts_with("error not_allowed"),
        "{refused}"
    );
}

#[test]
fn a_model_going_round_in_circles_is_stopped() {
    let mut open = open_with(
        "assistant-rounds",
        Provider {
            forever: Some(calls("scene_inspect", json!({}))),
            ..Default::default()
        },
    );
    let ctx = egui::Context::default();
    chat(&mut open, &ctx, "look forever");
    assert_eq!(
        open.provider.sent.lock().unwrap().len(),
        MOST_ROUNDS as usize
    );
    assert!(
        matches!(open.app.assistant.shown.last(), Some(Shown::Note { text, .. }) if text.contains("go on"))
    );
}

#[test]
fn unknown_tools_and_bad_arguments_go_back_as_errors_the_model_can_fix() {
    let mut open = open(
        "assistant-errors",
        vec![
            calls("objects_create", json!({"kind": "Block"})),
            calls(
                "object_create",
                json!({"kind": "Block", "colour": [1, 0, 0]}),
            ),
            says("Sorry."),
        ],
    );
    let ctx = egui::Context::default();
    chat(&mut open, &ctx, "add a part");
    let sent = open.provider.sent.lock().unwrap();
    let first = sent[1].1["messages"].as_array().unwrap().last().unwrap()["content"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(first.contains("did you mean object_create"), "{first}");
    let second = sent[2].1["messages"].as_array().unwrap().last().unwrap()["content"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(second.starts_with("error bad_args"), "{second}");
}

#[test]
fn the_prompt_and_basic_tools_stay_small_enough_for_local_models() {
    let mut connection = Connection::new(Preset::Ollama, "x");
    connection.tools = ToolSet::Auto;
    let tools = axcenity_assistant::tools_for(&connection, &super::mcp::all_tools());
    let system = super::mcp::instructions(connection.profile());
    let cost =
        axcenity_assistant::tools_tokens(&tools) + axcenity_mcp::text::estimate_tokens(&system);
    // The MCP lite profile's budget is 2,100; the chat's own lines add a
    // little. A 8k-context model keeps most of its room for the work.
    eprintln!("basic cost {cost}");
    assert!(cost < 2_700, "basic tools and prompt cost {cost} tokens");
}

#[test]
fn keys_stay_in_the_credential_store_and_out_of_the_settings() {
    let mut open = open("assistant-keys", Vec::new());
    let store = Arc::new(MemoryCredentials::default());
    open.app.assistant.set_store(store.clone());
    let connection = Connection::new(Preset::Anthropic, "k1");
    open.app.assistant.settings.form = Some(super::super::assistant_settings::Form {
        connection,
        editing: None,
        key: "sk-ant-secret".into(),
    });
    open.app.save_form();
    let text = axcenity_assistant::provider::connections_to_text(&open.app.assistant.connections);
    assert!(!text.contains("sk-ant-secret"));
    use axcenity_repo::credentials::CredentialStore;
    let saved = store
        .get(&axcenity_assistant::provider::key_host("k1"))
        .unwrap();
    assert_eq!(saved.secret.expose(), "sk-ant-secret");
    assert_eq!(open.app.assistant.active, "k1");
    // Removing the model forgets its key.
    open.app.remove_connection("k1");
    assert!(
        store
            .get(&axcenity_assistant::provider::key_host("k1"))
            .is_none()
    );
}

#[test]
fn the_panel_draws_empty_chatting_and_asking() {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut open = open(
        "assistant-draw",
        vec![
            calls("object_create", json!({"kind": "Block", "name": "Extra"})),
            calls("project_save", json!({})),
        ],
    );
    let draw = |app: &mut EditorApp, name: &str| {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_width(300.0);
            app.assistant_pane(ui);
        });
        out.textures_delta.clear();
        let _ = name;
    };
    let connections = std::mem::take(&mut open.app.assistant.connections);
    draw(&mut open.app, "empty");
    open.app.assistant.connections = connections;
    draw(&mut open.app, "ready");
    chat(&mut open, &ctx, "add a part and save");
    open.app.assistant.shown.push(Shown::Model(
        "# Done\n- one\n- two\n```lua\nprint(1)\n```".into(),
    ));
    draw(&mut open.app, "asking");
    assert!(open.app.assistant.waiting_for_user().is_some());
}

/// A real model: `AXCENITY_LIVE_MODEL=qwen3:8b cargo test -p axcenity-editor
/// a_real_model -- --ignored --nocapture`, with Ollama (or set
/// `AXCENITY_LIVE_ADDRESS` to another OpenAI-compatible server).
/// `AXCENITY_LIVE_MODEL2` switches to a second model mid-chat. It costs
/// nothing on a local server; it isn't run by default.
#[test]
#[ignore = "needs a model server"]
fn a_real_model_places_and_edits_parts_and_undo_takes_them_back() {
    let Ok(model) = std::env::var("AXCENITY_LIVE_MODEL") else {
        panic!("set AXCENITY_LIVE_MODEL");
    };
    let folder = copy_of_example("part", "assistant-live");
    let mut app = EditorApp::new(Some(&folder));
    app.assistant
        .set_store(Arc::new(MemoryCredentials::default()));
    let mut first = Connection::new(Preset::Ollama, "first");
    if let Ok(address) = std::env::var("AXCENITY_LIVE_ADDRESS") {
        first.address = address;
    }
    first.model = model.clone();
    let mut second = first.clone();
    second.id = "second".into();
    second.model = std::env::var("AXCENITY_LIVE_MODEL2").unwrap_or(model);
    app.assistant.connections = vec![first, second];
    app.assistant.active = "first".into();
    let ctx = egui::Context::default();
    app.assistant_frame(&ctx);
    let steps_before = app.history.undo_labels().len();
    let say = |app: &mut EditorApp, text: &str| {
        let started = std::time::Instant::now();
        app.assistant.input = text.into();
        app.assistant_send(&ctx);
        settle_within(app, &ctx, std::time::Duration::from_secs(600));
        eprintln!("--- {text} ({:.0} s)", started.elapsed().as_secs_f32());
        for shown in &app.assistant.shown {
            eprintln!("{shown:?}");
        }
    };
    let crate_part = |app: &EditorApp| app.world.find_first_child(app.world.workspace(), "Crate");

    say(&mut app, "Add a part named Crate at position 0, 5, 0.");
    let id = crate_part(&app).expect("the model made Crate");

    say(&mut app, "Make Crate red.");
    match app.world.get(id).unwrap().property("Color") {
        Some(axcenity_core::Value::Color3(color)) => {
            assert!(color.r > 0.5 && color.g < 0.4 && color.b < 0.4, "{color:?}");
        }
        other => panic!("Crate's color is {other:?}"),
    }

    let size = |app: &EditorApp| match app.world.get(id).unwrap().property("Size") {
        Some(axcenity_core::Value::Vector3(size)) => *size,
        other => panic!("Crate's size is {other:?}"),
    };
    let before = size(&app);
    app.assistant.active = "second".into();
    say(&mut app, "Now make it twice as wide.");
    let after = size(&app);
    assert!(
        (after.x - 2.0 * before.x).abs() < 0.01
            && (after.y - before.y).abs() < 0.01
            && (after.z - before.z).abs() < 0.01,
        "twice as wide: {before:?} became {after:?}"
    );
    let labels = app.history.undo_labels();
    eprintln!("undo steps: {labels:?}");
    assert!(
        labels
            .iter()
            .skip(steps_before)
            .all(|label| label.starts_with("AI (")),
        "{labels:?}"
    );

    for _ in steps_before..labels.len() {
        app.undo();
    }
    assert!(crate_part(&app).is_none(), "Undo took Crate away");
    let _ = std::fs::remove_dir_all(&folder);
}
