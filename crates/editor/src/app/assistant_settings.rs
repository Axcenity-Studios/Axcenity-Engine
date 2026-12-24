//! Settings ▸ AI assistant: the models the Assistant panel can use. Each
//! is a [`Connection`] (a provider's address, a model, how many tools to
//! send) saved with the editor's settings; its key goes to the credential
//! store under the connection's own name, never into a project or the
//! settings file (`docs/editor/assistant.md`).

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use axcenity_assistant::provider::key_host;
use axcenity_assistant::{AskError, Connection, Preset, ToolSet};
use axcenity_locale::{tr, tr_args, tr_key};
use axcenity_repo::Secret;
use axcenity_repo::credentials::{Credential, Stored};

use super::assistant::{key_for, mode_choices};
use super::mcp;
use super::*;
use crate::theme::{self, icons, space, type_scale};
use crate::widgets::{self, Tip};

/// A connection being added or changed.
pub(crate) struct Form {
    pub connection: Connection,
    /// Which one it changes, or a new one.
    pub editing: Option<String>,
    /// A key typed in; empty keeps the saved one.
    pub key: String,
}

/// A model list on its way from the provider.
type Models = Receiver<Result<Vec<String>, AskError>>;

/// What the page is doing.
#[derive(Default)]
pub(crate) struct SettingsState {
    pub form: Option<Form>,
    /// A model list being fetched, for the connection with this id (or
    /// the form, `""`).
    fetching: Option<(String, Models)>,
    /// The last result, and whether it was a problem.
    pub note: Option<(String, bool)>,
    /// Whether a key is saved, per connection, read once.
    keys: HashMap<String, KeyState>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyState {
    Saved,
    FromEnvironment,
    None,
}

/// A fresh id for a connection: the time, so it's unlike any before.
fn new_id(taken: &[Connection]) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    let mut id = format!("{:x}", nanos as u64);
    while taken.iter().any(|connection| connection.id == id) {
        id.push('x');
    }
    id
}

impl EditorApp {
    fn key_state(&mut self, connection: &Connection) -> KeyState {
        if let Some(state) = self.assistant.settings.keys.get(&connection.id) {
            return *state;
        }
        let store = self.assistant.store();
        let saved = store.get(&key_host(&connection.id)).is_some();
        let state = if saved {
            KeyState::Saved
        } else if key_for(store.as_ref(), connection).is_some() {
            KeyState::FromEnvironment
        } else {
            KeyState::None
        };
        self.assistant
            .settings
            .keys
            .insert(connection.id.clone(), state);
        state
    }

    /// Fetches the provider's models for `connection` on a thread. The
    /// form's own connection is `""`.
    fn fetch_models(
        &mut self,
        ctx: &egui::Context,
        which: &str,
        connection: Connection,
        typed: Option<String>,
    ) {
        let store = self.assistant.store();
        let http = self.assistant.http.clone();
        let (sender, done) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let key = typed
                .filter(|key| !key.trim().is_empty())
                .or_else(|| key_for(store.as_ref(), &connection));
            let _ = sender.send(axcenity_assistant::list_models(
                http.as_ref(),
                &connection,
                key.as_deref(),
            ));
            ctx.request_repaint();
        });
        self.assistant.settings.fetching = Some((which.to_owned(), done));
    }

    /// Takes in a fetched list of models.
    fn fetched(&mut self) {
        let Some((which, done)) = self.assistant.settings.fetching.take() else {
            return;
        };
        let models = match done.try_recv() {
            Ok(models) => models,
            Err(TryRecvError::Empty) => {
                self.assistant.settings.fetching = Some((which, done));
                return;
            }
            Err(TryRecvError::Disconnected) => return,
        };
        let models = match models {
            Ok(models) => models,
            Err(error) => {
                self.assistant.settings.note = Some((error.to_string(), true));
                return;
            }
        };
        self.assistant.settings.note = Some((
            tr_args(
                "Connected: {count} models offered.",
                &[("count", &models.len())],
            ),
            false,
        ));
        let target = if which.is_empty() {
            self.assistant
                .settings
                .form
                .as_mut()
                .map(|form| &mut form.connection)
        } else {
            self.assistant
                .connections
                .iter_mut()
                .find(|connection| connection.id == which)
        };
        if let Some(connection) = target {
            if connection.model.is_empty()
                && let Some(first) = models.first()
            {
                connection.model.clone_from(first);
            }
            connection.models = models;
        }
    }

    /// Saves the form: the connection, and its key in the credential store.
    pub(super) fn save_form(&mut self) {
        let Some(form) = self.assistant.settings.form.take() else {
            return;
        };
        let Form {
            mut connection,
            editing,
            key,
        } = form;
        connection.address = connection.address.trim().to_owned();
        connection.model = connection.model.trim().to_owned();
        let key = key.trim().to_owned();
        if !key.is_empty() {
            let stored = self.assistant.store().put(
                &key_host(&connection.id),
                &Credential {
                    username: "api-key".to_owned(),
                    secret: Secret::new(key),
                },
            );
            self.assistant.settings.note = Some(match stored {
                Stored::Kept => (
                    tr("Saved. The key is in your system's credential store, not in any project.")
                        .to_owned(),
                    false,
                ),
                Stored::MemoryOnly => (
                    tr("Saved, but this computer's Git has no credential helper, so the key is kept only until the editor closes. Set the provider's environment variable to keep it.")
                        .to_owned(),
                    true,
                ),
            });
            self.assistant.settings.keys.remove(&connection.id);
        } else {
            self.assistant.settings.note = Some((tr("Saved.").to_owned(), false));
        }
        match editing.and_then(|id| {
            self.assistant
                .connections
                .iter()
                .position(|connection| connection.id == id)
        }) {
            Some(index) => self.assistant.connections[index] = connection,
            None => {
                self.assistant.active.clone_from(&connection.id);
                self.assistant.connections.push(connection);
            }
        }
    }

    pub(super) fn remove_connection(&mut self, id: &str) {
        self.assistant.store().remove(&key_host(id));
        self.assistant.settings.keys.remove(id);
        self.assistant
            .connections
            .retain(|connection| connection.id != id);
        if self.assistant.active == id {
            self.assistant.active = self
                .assistant
                .connections
                .first()
                .map(|connection| connection.id.clone())
                .unwrap_or_default();
        }
    }

    /// Settings ▸ AI assistant.
    pub(crate) fn assistant_settings_page(&mut self, ui: &mut egui::Ui) {
        self.fetched();
        settings::page_title(
            ui,
            tr("AI assistant"),
            tr(
                "Models the Assistant panel can chat with. It works through the same tools as outside AI apps, and each change it makes is a step in Undo. Keys are kept in your system's credential store, never in a project.",
            ),
        );
        let palette = theme::palette(ui.ctx());
        if self.assistant.settings.fetching.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr("Asking the provider for its models…"));
            });
        } else if let Some((note, problem)) = &self.assistant.settings.note {
            let color = if *problem {
                palette.error
            } else {
                palette.success
            };
            ui.add(egui::Label::new(egui::RichText::new(note).color(color)).wrap());
        }
        ui.add_space(space::XS);

        if self.assistant.settings.form.is_some() {
            self.connection_form(ui);
            return;
        }

        settings::section(ui, tr_key("Your models"));
        if self.assistant.connections.is_empty() {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(tr("None yet. Add one: a provider's model with your key, or a model on this computer through Ollama or LM Studio (no key needed)."))
                        .color(palette.text_weak),
                )
                .wrap(),
            );
        }
        let mut edit = None;
        let mut remove = None;
        let mut fetch = None;
        for connection in self.assistant.connections.clone() {
            let key = self.key_state(&connection);
            let active = self.assistant.connection().map(|c| &c.id) == Some(&connection.id);
            egui::Frame::new()
                .fill(palette.surface)
                .stroke(egui::Stroke::new(1.0, if active { palette.accent } else { palette.border }))
                .corner_radius(theme::radius::CARD)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(connection.title()).family(theme::medium_family()));
                        if active {
                            ui.label(egui::RichText::new(tr("In use")).size(type_scale::SMALL).color(palette.accent_text));
                        }
                    });
                    let key_text = match key {
                        KeyState::Saved => tr("key saved"),
                        KeyState::FromEnvironment => tr("key from the environment"),
                        KeyState::None if connection.preset.needs_key() => tr("no key yet"),
                        KeyState::None => tr("no key needed"),
                    };
                    let tools = axcenity_assistant::tools_for(&connection, &mcp::all_tools());
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · {} · {}",
                            connection.preset.label(),
                            key_text,
                            tr_args(
                                "{count} tools, about {tokens} tokens a message",
                                &[
                                    ("count", &tools.len()),
                                    ("tokens", &axcenity_mcp::text::number(axcenity_assistant::tools_tokens(&tools) as f64)),
                                ],
                            ),
                        ))
                        .size(type_scale::SMALL)
                        .color(if key == KeyState::None && connection.preset.needs_key() { palette.warning } else { palette.text_weak }),
                    );
                    ui.horizontal(|ui| {
                        if !active && ui.button(tr("Use")).tip(tr("Chat with this model in the Assistant panel.")).clicked() {
                            self.assistant.active = connection.id.clone();
                        }
                        if ui.button(theme::with_icon(icons::PENCIL_SIMPLE, tr("Change…"))).clicked() {
                            edit = Some(connection.clone());
                        }
                        if ui
                            .button(theme::with_icon(icons::ARROWS_CLOCKWISE, tr("Get models")))
                            .tip(tr("Ask the provider which models it offers. This also checks the address and key, and costs nothing."))
                            .clicked()
                        {
                            fetch = Some(connection.clone());
                        }
                        if ui
                            .button(theme::with_icon(icons::TRASH, tr("Remove")))
                            .tip(tr("Remove this model and forget its key."))
                            .clicked()
                        {
                            remove = Some(connection.id.clone());
                        }
                    });
                });
            ui.add_space(space::XXS);
        }
        if let Some(connection) = edit {
            self.assistant.settings.note = None;
            self.assistant.settings.form = Some(Form {
                editing: Some(connection.id.clone()),
                connection,
                key: String::new(),
            });
        }
        if let Some(id) = remove {
            self.remove_connection(&id);
        }
        if let Some(connection) = fetch {
            let id = connection.id.clone();
            self.fetch_models(ui.ctx(), &id, connection, None);
        }
        let add = ui
            .add(widgets::button(
                widgets::Role::Primary,
                Some(icons::PLUS),
                tr("Add a model…"),
                &palette,
            ))
            .tip(tr("Connect a provider's model or one on this computer."));
        settings::found(ui, &add, "Add a model");
        if add.clicked() {
            let id = new_id(&self.assistant.connections);
            self.assistant.settings.note = None;
            self.assistant.settings.form = Some(Form {
                connection: Connection::new(Preset::Anthropic, id),
                editing: None,
                key: String::new(),
            });
        }

        ui.add_space(space::L);
        settings::section(ui, tr_key("What the assistant may do"));
        for (mode, label, tip) in mode_choices() {
            let row = ui
                .radio_value(&mut self.assistant.mode, mode, label)
                .on_hover_text(tip);
            if mode == axcenity_mcp::Mode::Edit {
                settings::found(ui, &row, "What the assistant may do");
            }
            ui.label(
                egui::RichText::new(tip)
                    .size(type_scale::SMALL)
                    .color(palette.text_weak),
            );
        }
        ui.add_space(space::S);
        ui.add(
            egui::Label::new(
                egui::RichText::new(tr("Before its first change in a chat, the project is kept as a version (File › Version History), so a whole chat can be rolled back. For outside AI apps such as Claude Code or Cursor, see AI connections."))
                    .size(type_scale::SMALL)
                    .color(palette.text_weak),
            )
            .wrap(),
        );
    }

    fn connection_form(&mut self, ui: &mut egui::Ui) {
        let palette = theme::palette(ui.ctx());
        let Some(form) = self.assistant.settings.form.as_mut() else {
            return;
        };
        let new = form.editing.is_none();
        settings::section(
            ui,
            if new {
                tr_key("Add a model")
            } else {
                tr_key("Change a model")
            },
        );
        let mut fetch = false;
        let mut save = false;
        let mut cancel = false;
        egui::Grid::new("assistant form")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label(tr("Provider"));
                let before = form.connection.preset;
                egui::ComboBox::from_id_salt("assistant preset")
                    .selected_text(form.connection.preset.label())
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        for preset in Preset::ALL {
                            ui.selectable_value(&mut form.connection.preset, preset, preset.label());
                        }
                    });
                if form.connection.preset != before {
                    // A new provider starts from its own address and model.
                    let preset = form.connection.preset;
                    form.connection.address = preset.address().to_owned();
                    form.connection.model = preset.first_model().to_owned();
                    form.connection.models.clear();
                    form.connection.pictures = !preset.local();
                    form.connection.context = 0;
                }
                ui.end_row();

                ui.label(tr("Address"));
                ui.add(egui::TextEdit::singleline(&mut form.connection.address).desired_width(260.0))
                    .on_hover_text(tr("The API's base address. The usual one is filled in; change it for a server on another computer or a company proxy."));
                ui.end_row();

                let preset = form.connection.preset;
                ui.label(tr("Key"));
                ui.vertical(|ui| {
                    let hint = if form.editing.is_some() {
                        tr("Leave empty to keep the saved key")
                    } else if preset.needs_key() {
                        tr("Paste your API key")
                    } else {
                        tr("Usually none for a model on this computer")
                    };
                    ui.add(
                        egui::TextEdit::singleline(&mut form.key)
                            .password(true)
                            .hint_text(hint)
                            .desired_width(260.0),
                    );
                    ui.horizontal_wrapped(|ui| {
                        if !preset.key_page().is_empty() {
                            let label = if preset.needs_key() { tr("Get a key") } else { tr("Get the program") };
                            ui.hyperlink_to(theme::with_icon(icons::ARROW_SQUARE_OUT, label), preset.key_page());
                        }
                        if let Some(variable) = preset.key_variable() {
                            ui.label(
                                egui::RichText::new(tr_args(
                                    "or set {variable} before starting the editor",
                                    &[("variable", &variable)],
                                ))
                                .size(type_scale::SMALL)
                                .color(palette.text_weak),
                            );
                        }
                    });
                });
                ui.end_row();

                ui.label(tr("Model"));
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut form.connection.model)
                            .hint_text(tr("Pick from Get models, or type its name"))
                            .desired_width(190.0),
                    );
                    let mut offered: Vec<String> = form.connection.models.clone();
                    if offered.is_empty() {
                        offered = preset.known_models().iter().map(|m| (*m).to_owned()).collect();
                    }
                    if !offered.is_empty() {
                        egui::ComboBox::from_id_salt("assistant model list")
                            .selected_text("")
                            .width(24.0)
                            .show_ui(ui, |ui| {
                                for model in offered {
                                    let picked = form.connection.model == model;
                                    if ui.selectable_label(picked, &model).clicked() {
                                        form.connection.model = model;
                                    }
                                }
                            });
                    }
                    if ui
                        .button(theme::with_icon(icons::ARROWS_CLOCKWISE, tr("Get models")))
                        .tip(tr("Ask the provider which models it offers. This also checks the address and key, and costs nothing."))
                        .clicked()
                    {
                        fetch = true;
                    }
                });
                ui.end_row();

                ui.label(tr("Name"));
                ui.add(
                    egui::TextEdit::singleline(&mut form.connection.name)
                        .hint_text(tr("Optional, such as Work account"))
                        .desired_width(260.0),
                );
                ui.end_row();

                ui.label(tr("Tools"));
                ui.vertical(|ui| {
                    let choices: Vec<(ToolSet, Option<&str>, &str)> = ToolSet::ALL
                        .iter()
                        .map(|set| (*set, None, tr(set.label())))
                        .collect();
                    widgets::segmented_tips(
                        ui,
                        &mut form.connection.tools,
                        &choices,
                        &[
                            tr("Basic for a model on this computer, Standard for the others."),
                            tr("Look, make, change, delete, scripts, checks, Play, undo and save. For small local models."),
                            tr("Adds batches, copies, materials, lighting, assets, terrain, animation and a picture of the view."),
                            tr("Adds levels, prefabs, solid modeling, stylesheets, project settings and the Depot's online assets."),
                        ],
                    );
                    let tools = axcenity_assistant::tools_for(&form.connection, &mcp::all_tools());
                    ui.label(
                        egui::RichText::new(tr_args(
                            "{count} tools, about {tokens} tokens a message. Fewer leave a small model more room to think.",
                            &[
                                ("count", &tools.len()),
                                ("tokens", &axcenity_mcp::text::number(axcenity_assistant::tools_tokens(&tools) as f64)),
                            ],
                        ))
                        .size(type_scale::SMALL)
                        .color(palette.text_weak),
                    );
                });
                ui.end_row();

                ui.label(tr("Pictures"));
                ui.checkbox(&mut form.connection.pictures, tr("The model can see pictures"))
                    .on_hover_text(tr("Then it can take a picture of the view to check its work. Turn it off for models that only read text."));
                ui.end_row();

                ui.label(tr("Context"));
                // The hint goes under the number and wraps there: beside it,
                // it stretched the window past its top bar.
                ui.vertical(|ui| {
                    let mut context = form.connection.context();
                    if ui
                        .add(egui::DragValue::new(&mut context).range(4_096..=2_000_000).speed(256.0))
                        .changed()
                    {
                        form.connection.context = context;
                    }
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(tr("tokens the model holds; older tool results are left out to stay inside it (not for Claude, whose history goes whole)."))
                                .size(type_scale::SMALL)
                                .color(palette.text_weak),
                        )
                        .wrap(),
                    );
                });
                ui.end_row();
            });
        if !axcenity_assistant::http::allowed(form.connection.base()) {
            ui.colored_label(
                palette.error,
                theme::with_icon(
                    icons::WARNING,
                    tr("Use https://, or http:// only for this computer or your own network."),
                ),
            );
        }
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            let ready = !form.connection.model.trim().is_empty()
                && axcenity_assistant::http::allowed(form.connection.base());
            if ui
                .add_enabled(
                    ready,
                    widgets::button(
                        widgets::Role::Primary,
                        Some(icons::CHECK),
                        tr("Save"),
                        &palette,
                    ),
                )
                .on_disabled_hover_text(tr("Choose a model first (Get models lists them)."))
                .clicked()
            {
                save = true;
            }
            if ui
                .add(widgets::button(
                    widgets::Role::Secondary,
                    None,
                    tr("Cancel"),
                    &palette,
                ))
                .clicked()
            {
                cancel = true;
            }
        });
        if fetch {
            let connection = form.connection.clone();
            let typed = Some(form.key.clone());
            self.fetch_models(ui.ctx(), "", connection, typed);
        }
        if save {
            self.save_form();
        } else if cancel {
            self.assistant.settings.form = None;
            self.assistant.settings.note = None;
        }
    }
}
