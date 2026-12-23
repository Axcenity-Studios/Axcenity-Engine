//! The Assistant panel (`docs/editor/assistant.md`): chat with an AI model
//! the user connected (Settings ▸ AI assistant, `assistant_settings.rs`),
//! which works in the open project through the MCP toolkit's tools, as one
//! more session of this window (`mcp/assistant.rs`).
//!
//! Asking runs on a thread of its own and comes back as a [`Reply`] that
//! [`EditorApp::assistant_frame`] takes in; tool calls run here, one a
//! frame, so the scene changes as the user watches. A destructive call
//! waits for the user's Allow. Nothing it does is anything the editor's
//! own tools can't do: the panel is a shortcut, never the only way.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

use axcenity_assistant::chat::fit;
use axcenity_assistant::http::{Http, UreqHttp};
use axcenity_assistant::provider::key_host;
use axcenity_assistant::{
    Ask, AskError, Connection, Format, Reply, Stop, ToolCall, ToolResult, Turn, Usage,
};
use axcenity_locale::{tr, tr_args};
use axcenity_mcp::{Mode, ToolSpec};
use axcenity_repo::credentials::{CredentialStore, GitCredentials};

use super::mcp::{self, AssistantRunner, Ran};
use super::*;
use crate::theme::{self, icons, space, type_scale};
use crate::widgets::{self, Tip};

/// The most requests one message of the user's may make before the
/// assistant stops and asks: a model stuck in a loop costs money.
pub(crate) const MOST_ROUNDS: u32 = 30;
/// Room kept for the model's answer when fitting a small context.
const ANSWER_ROOM: usize = 4_096;

/// What the panel shows, in order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Shown {
    You(String),
    Model(String),
    Tool {
        title: String,
        args: String,
        result: String,
        failed: bool,
    },
    Note {
        text: String,
        problem: bool,
    },
}

/// Where the conversation is.
#[derive(Default)]
enum State {
    #[default]
    Idle,
    /// Waiting for the model.
    Asking {
        done: Receiver<Result<Reply, AskError>>,
        since: Instant,
    },
    /// Running the calls the model asked for.
    Calling {
        queue: VecDeque<ToolCall>,
        results: Vec<ToolResult>,
    },
    /// A destructive call waiting for the user's answer.
    Confirming {
        call: ToolCall,
        preview: String,
        token: String,
        queue: VecDeque<ToolCall>,
        results: Vec<ToolResult>,
    },
    /// A call's slow half (a download) running on its own thread.
    Working {
        call: ToolCall,
        queue: VecDeque<ToolCall>,
        results: Vec<ToolResult>,
    },
}

/// The Assistant panel, its connections and its chat.
pub(crate) struct AssistantUi {
    /// Saved with the editor's settings (`app.rs`), without keys.
    pub(crate) connections: Vec<Connection>,
    /// The connection chatting, by id (saved).
    pub(crate) active: String,
    /// What the assistant may do (saved; Edit at first: it asks before
    /// anything destructive).
    pub(crate) mode: Mode,
    chat: Vec<Turn>,
    pub(crate) shown: Vec<Shown>,
    pub(crate) input: String,
    state: State,
    /// The user answered a waiting call: Allow (true) or Don't (false).
    pub(crate) answer: Option<bool>,
    /// The panel's Stop was pressed.
    stop: bool,
    runner: Option<AssistantRunner>,
    /// The project the runner and chat belong to.
    project: Option<PathBuf>,
    rounds: u32,
    /// What this chat cost so far, as the providers counted it.
    pub(crate) usage: Usage,
    /// Where keys are kept (Git's credential store, as for the Axcenity
    /// account), made on first use.
    store: Option<Arc<dyn CredentialStore>>,
    pub(crate) http: Arc<dyn Http>,
    /// Settings ▸ AI assistant's state (`assistant_settings.rs`).
    pub(crate) settings: super::assistant_settings::SettingsState,
}

impl Default for AssistantUi {
    fn default() -> Self {
        AssistantUi {
            connections: Vec::new(),
            active: String::new(),
            mode: Mode::Edit,
            chat: Vec::new(),
            shown: Vec::new(),
            input: String::new(),
            state: State::Idle,
            answer: None,
            stop: false,
            runner: None,
            project: None,
            rounds: 0,
            usage: Usage::default(),
            store: None,
            http: Arc::new(UreqHttp::default()),
            settings: Default::default(),
        }
    }
}

impl AssistantUi {
    pub(crate) fn store(&mut self) -> Arc<dyn CredentialStore> {
        self.store
            .get_or_insert_with(|| Arc::new(GitCredentials::new(axcenity_repo::Git::system())))
            .clone()
    }

    /// Uses `store` for keys (tests).
    #[cfg(test)]
    pub(crate) fn set_store(&mut self, store: Arc<dyn CredentialStore>) {
        self.store = Some(store);
    }

    pub(crate) fn connection(&self) -> Option<&Connection> {
        self.connections
            .iter()
            .find(|connection| connection.id == self.active)
            .or_else(|| self.connections.first())
    }

    /// Whether it's busy with a message: asking, calling or waiting.
    pub(crate) fn busy(&self) -> bool {
        !matches!(self.state, State::Idle)
    }

    #[cfg(test)]
    pub(crate) fn waiting_for_user(&self) -> Option<&str> {
        match &self.state {
            State::Confirming { preview, .. } => Some(preview),
            _ => None,
        }
    }

    /// Starts again: an empty chat, a new session.
    pub(crate) fn new_chat(&mut self) {
        self.chat.clear();
        self.shown.clear();
        self.state = State::Idle;
        self.rounds = 0;
        self.usage = Usage::default();
        self.runner = None;
    }

    fn note(&mut self, text: impl Into<String>, problem: bool) {
        self.shown.push(Shown::Note {
            text: text.into(),
            problem,
        });
    }

    /// Answers every call left with `why`, so the conversation stays one a
    /// provider takes (each call must have its answer).
    fn abandon(&mut self, queue: VecDeque<ToolCall>, mut results: Vec<ToolResult>, why: &str) {
        for call in queue {
            results.push(ToolResult {
                id: call.id,
                name: call.name,
                text: format!("error not_allowed: {why}"),
                is_error: true,
                png: None,
            });
        }
        if !results.is_empty() {
            self.chat.push(Turn::Results(results));
        }
    }
}

/// The key for `connection`: the one saved for it, or its provider's
/// environment variable.
pub(crate) fn key_for(store: &dyn CredentialStore, connection: &Connection) -> Option<String> {
    store
        .get(&key_host(&connection.id))
        .map(|credential| credential.secret.expose().to_owned())
        .filter(|key| !key.trim().is_empty())
        .or_else(|| {
            connection
                .preset
                .key_variable()
                .and_then(|name| std::env::var(name).ok())
                .filter(|key| !key.trim().is_empty())
        })
}

/// `text` cut to `most` characters.
fn short(text: &str, most: usize) -> String {
    if text.chars().count() > most {
        format!("{}…", text.chars().take(most - 1).collect::<String>())
    } else {
        text.to_owned()
    }
}

/// A call's arguments, short, for its line in the chat.
fn short_args(call: &ToolCall) -> String {
    short(
        &serde_json::Value::Object(call.args.clone()).to_string(),
        90,
    )
}

fn title_of(name: &str) -> String {
    mcp::all_tools()
        .iter()
        .find(|tool| tool.name == name)
        .map_or_else(|| name.to_owned(), |tool| tool.title.to_owned())
}

impl EditorApp {
    /// Sends what the user typed.
    pub(crate) fn assistant_send(&mut self, ctx: &egui::Context) {
        let text = self.assistant.input.trim().to_owned();
        if text.is_empty() || self.assistant.busy() {
            return;
        }
        if self.assistant.connection().is_none() {
            self.assistant
                .note(tr("Add a model first: Settings ▸ AI assistant."), true);
            return;
        }
        self.assistant.input.clear();
        self.assistant.shown.push(Shown::You(text.clone()));
        let words = match mcp::selection_note(self) {
            Some(note) => format!("{text}\n\n{note}"),
            None => text,
        };
        self.assistant.chat.push(Turn::User(words));
        self.assistant.rounds = 0;
        self.assistant_ask(ctx);
    }

    /// Asks the model what to do next, on a thread of its own.
    fn assistant_ask(&mut self, ctx: &egui::Context) {
        let Some(connection) = self.assistant.connection().cloned() else {
            self.assistant.state = State::Idle;
            return;
        };
        if self.assistant.rounds >= MOST_ROUNDS {
            self.assistant.note(
                tr_args(
                    "Stopped after {count} steps, so a model going round in circles doesn't run up a bill. Say \"go on\" to let it carry on.",
                    &[("count", &MOST_ROUNDS)],
                ),
                false,
            );
            self.assistant.state = State::Idle;
            return;
        }
        self.assistant.rounds += 1;
        let tools: Vec<&'static ToolSpec> =
            axcenity_assistant::tools_for(&connection, &mcp::all_tools());
        let system = mcp::instructions(connection.profile());
        let turns = match connection.format() {
            // Claude checks its own history: sent whole.
            Format::Anthropic => self.assistant.chat.clone(),
            Format::OpenAi => {
                let room = (connection.context() as usize)
                    .saturating_sub(axcenity_assistant::tools_tokens(&tools))
                    .saturating_sub(axcenity_mcp::text::estimate_tokens(&system))
                    .saturating_sub(ANSWER_ROOM)
                    .max(2_000);
                fit(&self.assistant.chat, room)
            }
        };
        let store = self.assistant.store();
        let http = self.assistant.http.clone();
        let (sender, done) = channel();
        let ctx = ctx.clone();
        let started = std::thread::Builder::new()
            .name("assistant".into())
            .spawn(move || {
                let key = key_for(store.as_ref(), &connection);
                let ask = Ask {
                    connection: &connection,
                    key: key.as_deref(),
                    system: &system,
                    tools: &tools,
                    turns: &turns,
                };
                let _ = sender.send(axcenity_assistant::ask(http.as_ref(), &ask));
                ctx.request_repaint();
            });
        if let Err(error) = started {
            self.assistant.note(error.to_string(), true);
            self.assistant.state = State::Idle;
            return;
        }
        self.assistant.state = State::Asking {
            done,
            since: Instant::now(),
        };
    }

    /// Moves the conversation on: takes in the model's answer, runs the
    /// next call, finishes a download. Called each frame.
    pub(crate) fn assistant_frame(&mut self, ctx: &egui::Context) {
        let folder = self.project.as_ref().map(|project| project.folder.clone());
        if folder != self.assistant.project {
            // Another project: the chat was about the last one.
            let had_chat = !self.assistant.shown.is_empty();
            self.assistant.new_chat();
            self.assistant.project = folder;
            if had_chat {
                self.assistant.note(
                    tr("A new project opened, so the chat started again."),
                    false,
                );
            }
        }
        let stop = std::mem::take(&mut self.assistant.stop);
        let answer = self.assistant.answer.take();
        match std::mem::take(&mut self.assistant.state) {
            State::Idle => {}
            State::Asking { done, since } => {
                if stop {
                    self.assistant.note(tr("Stopped."), false);
                    return;
                }
                match done.try_recv() {
                    Ok(Ok(reply)) => self.assistant_took(reply),
                    Ok(Err(error)) => self.assistant.note(error.to_string(), true),
                    Err(TryRecvError::Empty) => {
                        self.assistant.state = State::Asking { done, since };
                        // The panel's seconds count goes on.
                        ctx.request_repaint_after(std::time::Duration::from_millis(500));
                    }
                    Err(TryRecvError::Disconnected) => {
                        self.assistant
                            .note(tr("The request stopped unexpectedly."), true);
                    }
                }
            }
            State::Calling { mut queue, results } => {
                if stop {
                    self.assistant
                        .abandon(queue, results, "the user stopped the assistant");
                    self.assistant.note(tr("Stopped."), false);
                    return;
                }
                match queue.pop_front() {
                    Some(call) => self.assistant_call(call, None, queue, results),
                    None => {
                        self.assistant.chat.push(Turn::Results(results));
                        self.assistant_ask(ctx);
                    }
                }
                ctx.request_repaint();
            }
            State::Confirming {
                call,
                preview,
                token,
                queue,
                mut results,
            } => match (answer, stop) {
                (Some(true), false) => {
                    self.assistant_call(call, Some(&token), queue, results);
                    ctx.request_repaint();
                }
                (Some(false), _) | (_, true) => {
                    let text = "error not_allowed: the user said no to this\n\
                                fix: don't do it another way; ask the user what they want instead"
                        .to_owned();
                    self.assistant.shown.push(Shown::Tool {
                        title: title_of(&call.name),
                        args: short_args(&call),
                        result: tr("You said no, so nothing changed.").to_owned(),
                        failed: true,
                    });
                    results.push(ToolResult {
                        id: call.id,
                        name: call.name,
                        text,
                        is_error: true,
                        png: None,
                    });
                    if stop {
                        self.assistant
                            .abandon(queue, results, "the user stopped the assistant");
                        self.assistant.note(tr("Stopped."), false);
                    } else {
                        self.assistant.state = State::Calling { queue, results };
                        ctx.request_repaint();
                    }
                }
                (None, false) => {
                    self.assistant.state = State::Confirming {
                        call,
                        preview,
                        token,
                        queue,
                        results,
                    };
                }
            },
            State::Working {
                call,
                queue,
                results,
            } => {
                let mut runner = self.assistant.runner.take();
                let ran = runner.as_mut().and_then(|runner| runner.poll(self));
                self.assistant.runner = runner;
                match ran {
                    Some(ran) => {
                        self.assistant_ran(call, ran, queue, results);
                        ctx.request_repaint();
                    }
                    None => {
                        self.assistant.state = State::Working {
                            call,
                            queue,
                            results,
                        };
                        ctx.request_repaint_after(std::time::Duration::from_millis(200));
                    }
                }
            }
        }
    }

    /// Takes in what the model answered.
    fn assistant_took(&mut self, reply: Reply) {
        let usage = &mut self.assistant.usage;
        usage.input += reply.usage.input;
        usage.cached += reply.usage.cached;
        usage.output += reply.usage.output;
        self.assistant.chat.push(reply.turn());
        if !reply.text.trim().is_empty() {
            self.assistant
                .shown
                .push(Shown::Model(reply.text.trim().to_owned()));
        }
        match reply.stop {
            Stop::Tools => {
                if reply.salvaged {
                    self.assistant.note(
                        tr("The model wrote its tool call as text; it was read and run anyway. A model with tool calling turned on works better."),
                        false,
                    );
                }
                self.assistant.state = State::Calling {
                    queue: reply.calls.into(),
                    results: Vec::new(),
                };
            }
            Stop::Done => {}
            Stop::Cut => self.assistant.note(
                tr("The answer was cut off: it ran out of room. Ask it to go on, or for less at once."),
                true,
            ),
            Stop::Refused(why) => self.assistant.note(
                tr_args("The model declined this: {why}", &[("why", &why)]),
                true,
            ),
        }
    }

    /// Runs one call (with the user's `confirm` token when they allowed
    /// it).
    fn assistant_call(
        &mut self,
        call: ToolCall,
        confirm: Option<&str>,
        queue: VecDeque<ToolCall>,
        results: Vec<ToolResult>,
    ) {
        let client = self.assistant.connection().map_or_else(
            || "assistant".to_owned(),
            |connection| connection.model.clone(),
        );
        let mode = self.assistant.mode;
        let mut runner = self
            .assistant
            .runner
            .take()
            .unwrap_or_else(|| AssistantRunner::new(mode));
        runner.set_mode(mode);
        let ran = runner.run(self, &client, &call.name, call.args.clone(), confirm);
        self.assistant.runner = Some(runner);
        self.assistant_ran(call, ran, queue, results);
    }

    fn assistant_ran(
        &mut self,
        call: ToolCall,
        ran: Ran,
        queue: VecDeque<ToolCall>,
        mut results: Vec<ToolResult>,
    ) {
        match ran {
            Ran::Done {
                text,
                is_error,
                png,
            } => {
                self.assistant.shown.push(Shown::Tool {
                    title: title_of(&call.name),
                    args: short_args(&call),
                    result: text.clone(),
                    failed: is_error,
                });
                results.push(ToolResult {
                    id: call.id,
                    name: call.name,
                    text,
                    is_error,
                    png,
                });
                self.assistant.state = State::Calling { queue, results };
            }
            Ran::NeedsConfirm { preview, token } => {
                self.assistant.state = State::Confirming {
                    call,
                    preview,
                    token,
                    queue,
                    results,
                };
            }
            Ran::Working => {
                self.assistant.state = State::Working {
                    call,
                    queue,
                    results,
                };
            }
        }
    }

    /// The Assistant panel.
    pub(in crate::app) fn assistant_pane(&mut self, ui: &mut egui::Ui) {
        let palette = theme::palette(ui.ctx());
        if self.assistant.connections.is_empty() {
            if widgets::empty_state(
                ui,
                icons::CHAT_CIRCLE_DOTS,
                tr("Build by chatting with an AI model"),
                tr(
                    "Connect Claude, GPT, Gemini, a model on this computer (Ollama, LM Studio) or any OpenAI-compatible server. It uses the same tools you do, and each change it makes is a step in Undo.",
                ),
                Some((icons::PLUS, tr("Add a model…"))),
            ) {
                self.open_assistant_settings();
            }
            return;
        }
        // The picker, what it may do, and a new chat.
        ui.horizontal(|ui| {
            let current = self
                .assistant
                .connection()
                .map(Connection::title)
                .unwrap_or_default();
            let busy = self.assistant.busy();
            ui.add_enabled_ui(!busy, |ui| {
                egui::ComboBox::from_id_salt("assistant model")
                    .selected_text(short(&current, 28))
                    .width(170.0)
                    .show_ui(ui, |ui| {
                        for connection in self.assistant.connections.clone() {
                            let picked =
                                Some(&connection.id) == self.assistant.connection().map(|c| &c.id);
                            if ui
                                .selectable_label(picked, connection.title())
                                .on_hover_text(connection.preset.label())
                                .clicked()
                            {
                                self.assistant.active = connection.id.clone();
                            }
                        }
                        ui.separator();
                        if ui
                            .button(theme::with_icon(icons::PLUS, tr("Add or change models…")))
                            .clicked()
                        {
                            self.open_assistant_settings();
                        }
                    })
                    .response
                    .tip(tr(
                        "Which model answers. You can switch in the middle of a chat.",
                    ));
            });
            let mode_label = match self.assistant.mode {
                Mode::Read => tr("Look only"),
                Mode::Edit => tr("Ask first"),
                Mode::Full => tr("Don't ask"),
            };
            ui.add_enabled_ui(!busy, |ui| {
                egui::ComboBox::from_id_salt("assistant mode")
                    .selected_text(mode_label)
                    .show_ui(ui, |ui| {
                        for (mode, label, tip) in mode_choices() {
                            ui.selectable_value(&mut self.assistant.mode, mode, label)
                                .on_hover_text(tip);
                        }
                    })
                    .response
                    .tip(tr("What the assistant may do without asking you."));
            });
            if ui
                .add_enabled(
                    !busy,
                    egui::Button::new(theme::with_icon(icons::PLUS, tr("New chat"))),
                )
                .tip(tr("Start a new conversation. Your project stays as it is."))
                .clicked()
            {
                self.assistant.new_chat();
            }
        });
        ui.add_space(space::XXS);

        let input_height = 92.0;
        let list_height = (ui.available_height() - input_height).max(60.0);
        egui::ScrollArea::vertical()
            .id_salt("assistant chat")
            .max_height(list_height)
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                if self.assistant.shown.is_empty() {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(tr(
                                "Ask for something, such as \"add a red cube on the table\" or \"why does my door script fail?\". It looks at the scene first, then works step by step.",
                            ))
                            .color(palette.text_weak),
                        )
                        .wrap(),
                    );
                }
                for (index, shown) in self.assistant.shown.iter().enumerate() {
                    draw_shown(ui, index, shown);
                    ui.add_space(space::XS);
                }
                match &self.assistant.state {
                    State::Asking { since, .. } => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                egui::RichText::new(tr_args(
                                    "Thinking… {seconds} s",
                                    &[("seconds", &since.elapsed().as_secs())],
                                ))
                                .color(palette.text_weak),
                            );
                        });
                    }
                    State::Working { call, .. } => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                egui::RichText::new(tr_args(
                                    "{tool}: working in the background…",
                                    &[("tool", &title_of(&call.name))],
                                ))
                                .color(palette.text_weak),
                            );
                        });
                    }
                    State::Confirming { call, preview, .. } => {
                        let title = title_of(&call.name);
                        let preview = preview.clone();
                        egui::Frame::new()
                            .fill(palette.surface)
                            .stroke(egui::Stroke::new(1.0, palette.warning))
                            .corner_radius(theme::radius::CARD)
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(theme::with_icon(
                                        icons::WARNING,
                                        &tr_args(
                                            "The assistant wants to use {tool}:",
                                            &[("tool", &title)],
                                        ),
                                    ))
                                    .color(palette.warning),
                                );
                                ui.add(egui::Label::new(preview).wrap());
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(widgets::button(
                                            widgets::Role::Primary,
                                            Some(icons::CHECK),
                                            tr("Allow"),
                                            &palette,
                                        ))
                                        .tip(tr("Let it go ahead. You can still undo it."))
                                        .clicked()
                                    {
                                        self.assistant.answer = Some(true);
                                    }
                                    if ui
                                        .add(widgets::button(
                                            widgets::Role::Secondary,
                                            Some(icons::X),
                                            tr("Don't allow"),
                                            &palette,
                                        ))
                                        .clicked()
                                    {
                                        self.assistant.answer = Some(false);
                                    }
                                });
                            });
                    }
                    State::Idle | State::Calling { .. } => {}
                }
            });

        // The message box.
        ui.add_space(space::XXS);
        let busy = self.assistant.busy();
        let mut send = false;
        let response = ui.add_sized(
            [ui.available_width(), 52.0],
            egui::TextEdit::multiline(&mut self.assistant.input)
                .hint_text(tr(
                    "Message the assistant (Enter sends, Shift+Enter for a new line)",
                ))
                .desired_rows(2),
        );
        if response.has_focus()
            && ui.input(|input| input.key_pressed(egui::Key::Enter) && !input.modifiers.shift)
        {
            // The Enter that sent it isn't kept.
            let trimmed = self
                .assistant
                .input
                .trim_end_matches(['\n', '\r'])
                .to_owned();
            self.assistant.input = trimmed;
            send = true;
        }
        ui.horizontal(|ui| {
            if busy {
                let working = matches!(self.assistant.state, State::Working { .. });
                if ui
                    .add_enabled(
                        !working,
                        widgets::button(widgets::Role::Secondary, Some(icons::STOP), tr("Stop"), &palette),
                    )
                    .tip(tr("Stop after the step it's on. What it already did stays (and can be undone)."))
                    .on_disabled_hover_text(tr("A download is finishing; Stop comes back when it's done."))
                    .clicked()
                {
                    self.assistant.stop = true;
                }
            } else if ui
                .add_enabled(
                    !self.assistant.input.trim().is_empty(),
                    widgets::button(
                        widgets::Role::Primary,
                        Some(icons::PAPER_PLANE_RIGHT),
                        tr("Send"),
                        &palette,
                    ),
                )
                .clicked()
            {
                send = true;
            }
            let usage = self.assistant.usage;
            if usage.input + usage.output > 0 {
                ui.label(
                    egui::RichText::new(tr_args(
                        "This chat: {input} tokens read, {output} written",
                        &[
                            ("input", &axcenity_mcp::text::number(usage.input as f64)),
                            ("output", &axcenity_mcp::text::number(usage.output as f64)),
                        ],
                    ))
                    .size(type_scale::SMALL)
                    .color(palette.text_weak),
                )
                .on_hover_text(tr_args(
                    "{cached} of the tokens read came from the provider's cache, which costs less.",
                    &[("cached", &axcenity_mcp::text::number(usage.cached as f64))],
                ));
            }
        });
        if send && !busy {
            self.assistant_send(ui.ctx());
        }
    }

    /// Settings ▸ AI assistant.
    pub(crate) fn open_assistant_settings(&mut self) {
        self.settings.open = true;
        self.settings.page = super::settings::SettingsPage::Assistant;
    }
}

/// What the assistant may do, as the panel and Settings offer it.
pub(crate) fn mode_choices() -> [(Mode, &'static str, &'static str); 3] {
    [
        (
            Mode::Read,
            tr("Look only"),
            tr("It can look at the scene, scripts and settings, and change nothing."),
        ),
        (
            Mode::Edit,
            tr("Ask first"),
            tr(
                "It makes changes, and asks you before deleting many things, saving or replacing terrain.",
            ),
        ),
        (
            Mode::Full,
            tr("Don't ask"),
            tr("It makes every change without asking. Each is still a step in Undo."),
        ),
    ]
}

fn draw_shown(ui: &mut egui::Ui, index: usize, shown: &Shown) {
    let palette = theme::palette(ui.ctx());
    match shown {
        Shown::You(text) => {
            egui::Frame::new()
                .fill(palette.accent_soft)
                .corner_radius(theme::radius::CARD)
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(text).color(palette.text_strong))
                            .wrap(),
                    );
                });
        }
        Shown::Model(text) => draw_text(ui, text),
        Shown::Tool {
            title,
            args,
            result,
            failed,
        } => {
            let (icon, color) = if *failed {
                (icons::X_CIRCLE, palette.error)
            } else {
                (icons::CHECK_CIRCLE, palette.success)
            };
            let first = result.lines().next().unwrap_or_default();
            egui::CollapsingHeader::new(
                egui::RichText::new(format!("{icon} {title} · {first}"))
                    .size(type_scale::SMALL)
                    .color(if *failed {
                        color
                    } else {
                        palette.text_secondary
                    }),
            )
            .id_salt(("assistant step", index))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(args)
                        .monospace()
                        .size(type_scale::SMALL)
                        .color(palette.text_weak),
                );
                let shown: String = result.chars().take(4_000).collect();
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(shown)
                            .monospace()
                            .size(type_scale::SMALL),
                    )
                    .wrap(),
                );
            });
        }
        Shown::Note { text, problem } => {
            let color = if *problem {
                palette.error
            } else {
                palette.text_weak
            };
            let icon = if *problem {
                icons::WARNING
            } else {
                icons::INFO
            };
            ui.add(
                egui::Label::new(
                    egui::RichText::new(theme::with_icon(icon, text))
                        .size(type_scale::SMALL)
                        .color(color),
                )
                .wrap(),
            );
        }
    }
}

/// A model's answer, with the few Markdown marks models use most drawn
/// plainly: code blocks, bullets, headings and bold.
fn draw_text(ui: &mut egui::Ui, text: &str) {
    let palette = theme::palette(ui.ctx());
    let mut code: Option<String> = None;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            match code.take() {
                Some(block) => {
                    egui::Frame::new()
                        .fill(palette.inset)
                        .corner_radius(theme::radius::CONTROL)
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            ui.add(egui::Label::new(egui::RichText::new(block).monospace()).wrap());
                        });
                }
                None => code = Some(String::new()),
            }
            continue;
        }
        if let Some(block) = &mut code {
            if !block.is_empty() {
                block.push('\n');
            }
            block.push_str(line);
            continue;
        }
        let trimmed = line.trim_start();
        let (text, strong) = if let Some(heading) = trimmed.strip_prefix('#') {
            (heading.trim_start_matches('#').trim().to_owned(), true)
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            (format!("• {item}"), false)
        } else {
            (line.to_owned(), false)
        };
        let text = text.replace("**", "").replace('`', "");
        let mut rich = egui::RichText::new(text).color(palette.text);
        if strong {
            rich = rich
                .family(theme::medium_family())
                .color(palette.text_strong);
        }
        ui.add(egui::Label::new(rich).wrap());
    }
    if let Some(block) = code {
        ui.add(egui::Label::new(egui::RichText::new(block).monospace()).wrap());
    }
}

#[cfg(test)]
mod tests;
