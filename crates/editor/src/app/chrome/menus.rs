use super::*;
use crate::widgets::Tip;
use axcenity_locale::{tr, tr_args};

impl EditorApp {
    /// The header, which is also the window's title bar, like VS Code's (see
    /// `window_frame.rs`): the logo and menus, the search box in the middle
    /// reading the window title until it's clicked (like VS Code's command
    /// centre), then Play's badge, Settings and the window buttons. With no
    /// search box (no project) the title is in the middle on its own. Its
    /// empty space drags the window.
    pub(in crate::app) fn title_bar(&mut self, ui: &mut egui::Ui) {
        let bar = ui.max_rect();
        // First, so the menus and buttons added after it sit on top.
        window_frame::drag_region(ui, bar);
        if window_frame::buttons(ui, bar) {
            self.request_and_go_ahead(ui.ctx(), Discard::Quit);
        }
        let row_height = ui.spacing().interact_size.y;
        let row = egui::Rect::from_x_y_ranges(
            bar.left() + 10.0 + window_frame::left_inset(ui.ctx())
                ..=bar.right() - window_frame::buttons_width() - 6.0,
            bar.center().y - row_height * 0.5..=bar.center().y + row_height * 0.5,
        );
        let free = ui
            .scope_builder(
                egui::UiBuilder::new()
                    .max_rect(row)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    // The menus act on the open project, so not while another loads.
                    if self.loading.is_some() {
                        ui.disable();
                    }
                    self.menu_bar(ui)
                },
            )
            .inner;

        if self.header_search(ui, free, bar.center().x) {
            return;
        }
        // Centred on the window, but kept clear of the menus and the
        // buttons.
        let span = free.shrink2(egui::vec2(16.0, 0.0));
        if span.width() > 48.0 {
            let palette = theme::palette(ui.ctx());
            let title = widgets::elided(
                ui,
                self.title(),
                egui::FontId::new(crate::theme::type_scale::BODY, theme::medium_family()),
                palette.text_secondary,
                span.width(),
                1,
            );
            let size = title.size();
            let x = (bar.center().x - size.x * 0.5).clamp(span.left(), span.right() - size.x);
            ui.painter().galley(
                egui::pos2(x, bar.center().y - size.y * 0.5),
                title,
                palette.text_secondary,
            );
        }
    }

    /// Universal search's box, with a project open: centred on the window
    /// (at `center_x`) as far as `free` (the room between the menus and the
    /// chips at the right) allows, reading the window title until it's
    /// clicked; or, in a narrow window, a magnifying glass that opens search
    /// in the middle. Returns whether it drew anything, so the title isn't
    /// drawn again beside it.
    fn header_search(&mut self, ui: &mut egui::Ui, free: egui::Rect, center_x: f32) -> bool {
        // The start screen and Character Studio have searches of their own;
        // with no project, Ctrl+K still opens search in the middle.
        if self.project.is_none() || self.character_workspace.is_some() {
            return false;
        }
        const GAP: f32 = 8.0;
        const MIN_BOX: f32 = 200.0;
        const MAX_BOX: f32 = 460.0;
        let room = free.width() - 2.0 * GAP;
        let shortcut = crate::shortcuts::Action::Search.menu_text(ui.ctx());
        let middle = free.center().y;
        let (width, icon_only) = if room >= MIN_BOX {
            (room.min(MAX_BOX), false)
        } else if room >= 28.0 {
            (26.0, true)
        } else {
            return false;
        };
        let height = if icon_only {
            26.0
        } else {
            crate::command_palette::HEADER_BOX_HEIGHT
        };
        // In the window's middle, slid aside when the menus or the chips
        // reach into it.
        let left = (center_x - width / 2.0).clamp(free.left() + GAP, free.right() - GAP - width);
        let rect = egui::Rect::from_min_size(
            egui::pos2(left, middle - height / 2.0),
            egui::vec2(width, height),
        );
        let title = self.title();
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                if self.loading.is_some() {
                    ui.disable();
                }
                if icon_only {
                    let tip = format!("{title}\nSearch ({shortcut})");
                    if widgets::icon_button(ui, icons::MAGNIFYING_GLASS, &tip, self.palette.open)
                        .clicked()
                    {
                        self.palette.toggle();
                    }
                } else {
                    self.palette.header_box(ui, width, &shortcut, &title);
                }
            },
        );
        true
    }

    /// The logo and the menus, then Play's badge and Settings at the right.
    /// Returns the space left between them, for the window title.
    pub(in crate::app) fn menu_bar(&mut self, ui: &mut egui::Ui) -> egui::Rect {
        let palette = theme::palette(ui.ctx());
        egui::MenuBar::new()
            .ui(ui, |ui| {
                let (mark, _) =
                    ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                if let Some(brand) = &self.brand {
                    widgets::paint_mark(
                        ui.painter(),
                        mark.shrink(1.0),
                        brand.mark(),
                        palette.text_strong,
                    );
                }
                ui.add_space(4.0);
                // On macOS they're in the system menu bar instead (`native_menu.rs`).
                // Character Studio is a workspace of its own: the Game
                // Editor's menus aren't shown over it.
                if !window_frame::NATIVE_MENU && self.character_workspace.is_none() {
                    self.header_menus(ui);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if widgets::icon_button(ui, icons::GEAR_SIX, tr("Settings"), self.settings.open)
                        .clicked()
                    {
                        self.settings.open = !self.settings.open;
                    }
                    if self.project.is_some()
                        && self.character_workspace.is_none()
                        && widgets::named_icon_button(
                            ui,
                            icons::CHAT_CIRCLE_DOTS,
                            tr("Assistant"),
                            tr("Assistant: ask an AI model to build or fix things in this project. Each change it makes is a step in Undo."),
                            self.layout.is_open(Pane::Assistant),
                        )
                        .clicked()
                    {
                        self.layout.toggle(Pane::Assistant);
                    }
                    self.update_chip(ui);
                    self.team_chip(ui);
                    self.undo_chip(ui);
                    self.repo_chip(ui);
                    if self.playing() {
                        playing_badge(ui, self.paused(), self.running());
                    }
                    ui.available_rect_before_wrap()
                })
                .inner
            })
            .inner
    }

    /// File, Edit, View, Viewport, Debug and Help, drawn in the header on
    /// Windows and Linux. macOS shows the same items in its menu bar
    /// (`app/native_menu.rs`); a change here needs one there too.
    fn header_menus(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(tr("File"), |ui| {
            let editing = self.project.is_some() && !self.playing();
            let not_editing = if self.playing() {
                "Press Stop to edit."
            } else {
                "Open a project first."
            };
            widgets::section_label(ui, tr("Project"));
            if ui
                .button(item(ui, icons::FILE_PLUS, tr("New Project…")))
                .tip(tr("Close this project and make a new one."))
                .clicked()
            {
                self.request_and_go_ahead(ui.ctx(), Discard::NewProject);
            }
            if ui
                .button(item(ui, icons::FOLDER_OPEN, tr("Open Project…")))
                .clicked()
            {
                self.request_and_go_ahead(ui.ctx(), Discard::OpenAnother);
            }
            let save = egui::Button::new(item(ui, icons::FLOPPY_DISK, tr("Save")))
                .shortcut_text(crate::shortcuts::Action::Save.menu_text(ui.ctx()));
            if ui.add_enabled(self.project.is_some(), save).clicked() {
                self.save();
            }
            if ui
                .add_enabled(
                    editing,
                    egui::Button::new(item(
                        ui,
                        icons::CLOCK_COUNTER_CLOCKWISE,
                        tr("Version History…"),
                    )),
                )
                .clicked()
            {
                self.version_history.open = true;
            }
            if ui
                .add_enabled(
                    editing,
                    egui::Button::new(item(ui, icons::PUSH_PIN, tr("Save Checkpoint…"))),
                )
                .tip(tr(
                    "Save with a message, and keep that version however many saves follow.",
                ))
                .clicked()
            {
                self.version_history.open_for_checkpoint();
            }
            if ui
                .add_enabled(
                    editing,
                    egui::Button::new(item(ui, icons::ARCHIVE, tr("Back Up Project"))),
                )
                .tip(tr(
                    "Write a .zip of the project to its backup folder (asked the first time).",
                ))
                .clicked()
            {
                self.back_up_project(false);
            }
            if ui
                .add_enabled(
                    editing,
                    egui::Button::new(item(ui, icons::COPY_SIMPLE, tr("Save as Template…"))),
                )
                .tip(tr(
                    "Keep this project as a starting point that New Project offers under \
                     Your templates.",
                ))
                .clicked()
            {
                self.open_save_template();
            }
            if ui
                .add_enabled(
                    self.project.is_some(),
                    egui::Button::new(item(ui, icons::GAME_CONTROLLER, tr("Input…"))),
                )
                .tip(tr(
                    "The game's actions (Move, Jump, Interact…) and the keys, mouse \
                         buttons and controller buttons bound to each.",
                ))
                .on_disabled_hover_text(tr("Open a project first."))
                .clicked()
            {
                self.input_settings.open = true;
            }
            if ui
                .add_enabled(
                    editing,
                    egui::Button::new(item(ui, icons::HOUSE, tr("Close Project"))),
                )
                .clicked()
            {
                self.request_and_go_ahead(ui.ctx(), Discard::CloseProject);
            }

            ui.separator();
            widgets::section_label(ui, tr("Import"));
            let import = egui::Button::new(item(ui, icons::FILE_ARROW_DOWN, tr("Import…")));
            if ui
                .add_enabled(editing, import)
                .tip(IMPORT_HOVER)
                .on_disabled_hover_text(not_editing)
                .clicked()
            {
                self.import_with_dialog(axcenity_assets::PROJECT_TEXTURES_FOLDER);
            }
            let photo = egui::Button::new(item(ui, icons::CAMERA, tr("Match Photo…")));
            if ui
                .add_enabled(editing, photo)
                .tip(tr(
                    "Line up the Scene View with a photo of the site: draw its edges over it and a Camera is put where the photo was taken.",
                ))
                .on_disabled_hover_text(not_editing)
                .clicked()
            {
                self.open_photo_match(ui.ctx());
            }

            ui.separator();
            widgets::section_label(ui, tr("Export"));
            let model = egui::Button::new(item(ui, icons::CUBE, tr("Export as Model…")));
            if ui
                .add_enabled(editing, model)
                .tip(tr(
                    "The selection, a building or the whole world as a .glb or .obj file for Blender, SketchUp and other programs, at its real size.",
                ))
                .on_disabled_hover_text(not_editing)
                .clicked()
            {
                self.export_model_with_dialog();
            }
            for (format, label, icon) in [
                (
                    super::super::quantities::QuantitiesFormat::Csv,
                    tr("Export Quantities as CSV…"),
                    icons::FILE_CSV,
                ),
                (
                    super::super::quantities::QuantitiesFormat::Json,
                    tr("Export Quantities as JSON…"),
                    icons::BRACKETS_CURLY,
                ),
            ] {
                if ui
                    .add_enabled(
                        self.project.is_some(),
                        egui::Button::new(item(ui, icon, label)),
                    )
                    .tip(tr(
                        "Wall areas, room areas, the door and window schedule, stairs and parts, as the Quantities panel counts them, in the unit lengths are shown in.",
                    ))
                    .on_disabled_hover_text(tr("Open a project first."))
                    .clicked()
                {
                    self.export_quantities(format);
                }
            }
            if ui
                .add_enabled(
                    self.project.is_some(),
                    egui::Button::new(item(ui, icons::PRINTER, tr("Print Floor Plan…"))),
                )
                .tip(tr(
                    "Lay the building's floor plans out on paper at a drawing scale, with a title block, north arrow, room areas and the door and window schedule, and save them as PDF or SVG.",
                ))
                .on_disabled_hover_text(tr("Open a project first."))
                .clicked()
            {
                self.open_print_window(ui.ctx());
            }
            let panorama = egui::Button::new(item(ui, icons::PANORAMA, tr("Export 360° Panorama…")));
            if ui
                .add_enabled(editing, panorama)
                .tip(tr(
                    "Save the scene all round the editor's camera as one 360° picture, for photo sphere viewers, websites and headsets.",
                ))
                .on_disabled_hover_text(not_editing)
                .clicked()
            {
                self.export_panorama_with_dialog();
            }

            ui.separator();
            widgets::section_label(ui, tr("Collaborate"));
            if ui
                .add_enabled(
                    editing && self.team.is_none(),
                    egui::Button::new(item(
                        ui,
                        icons::SHARE_NETWORK,
                        tr("Start Collaborate Session…"),
                    )),
                )
                .tip(tr("Host a session others can join with an invite link."))
                .clicked()
            {
                self.share_with_team_create();
            }
            if ui
                .add_enabled(
                    editing && self.team.is_none(),
                    egui::Button::new(item(ui, icons::SIGN_IN, tr("Join Collaborate Session…"))),
                )
                .tip(tr("Join someone's session with their invite link."))
                .clicked()
            {
                self.join_team_create();
            }
            if ui
                .button(item(ui, icons::GEAR, tr("Set Up Collaborate…")))
                .tip(tr(
                    "Get Tailscale ready so people anywhere can join your sessions.",
                ))
                .clicked()
            {
                self.set_up_collaborate();
            }
            if ui
                .button(item(ui, icons::CLOUD, tr("Axcenity Account…")))
                .tip(tr(
                    "Sign in to axcenity.com and sync projects between your computers.",
                ))
                .clicked()
            {
                self.open_cloud_account();
            }

            ui.separator();
            widgets::section_label(ui, tr("Publish"));
            self.build_game_menu(ui, editing);

            ui.separator();
            widgets::section_label(ui, tr("Styles"));
            if ui
                .add_enabled(
                    editing,
                    egui::Button::new(item(ui, icons::FILE_CSS, tr("Open Stylesheet…"))),
                )
                .tip(tr(
                    "Open a .css stylesheet that styles the game's Screens, to edit it beside the scene.",
                ))
                .on_disabled_hover_text(not_editing)
                .clicked()
            {
                self.open_stylesheet_with_dialog();
            }
            if ui
                .add_enabled(
                    editing,
                    egui::Button::new(item(ui, icons::PALETTE, tr("New Stylesheet"))),
                )
                .tip(tr(
                    "Make a new stylesheet for the game's Screens and open it.",
                ))
                .on_disabled_hover_text(not_editing)
                .clicked()
            {
                self.new_stylesheet();
            }

            ui.separator();
            widgets::section_label(ui, tr("Tools"));
            if ui
                .add_enabled(
                    self.project.is_some(),
                    egui::Button::new(item(ui, icons::MAGNIFYING_GLASS, tr("Check Assets"))),
                )
                .tip(tr(
                    "Scan the open project for missing files, invalid references, \
                         import failures, and broken dependencies.",
                ))
                .on_disabled_hover_text(tr("Open a project first."))
                .clicked()
            {
                self.run_asset_check();
            }
            if ui
                .add_enabled(
                    self.project.is_some(),
                    egui::Button::new(item(ui, icons::SPARKLE, tr("Set Up VS Code Autocomplete"))),
                )
                .tip(tr(
                    "Add the engine's API to this project for luau-lsp, so VS Code \
                         autocompletes it and checks scripts as Luau.",
                ))
                .on_disabled_hover_text(tr("Open a project first."))
                .clicked()
            {
                self.set_up_autocomplete();
            }
            ui.separator();
            let settings = egui::Button::new(item(ui, icons::GEAR_SIX, tr("Settings…")))
                .shortcut_text(crate::shortcuts::Action::Settings.menu_text(ui.ctx()));
            if ui.add(settings).clicked() {
                self.settings.open = true;
            }
            ui.separator();
            if ui.button(item(ui, icons::SIGN_OUT, tr("Quit"))).clicked() {
                self.request_and_go_ahead(ui.ctx(), Discard::Quit);
            }
        });
        ui.menu_button(tr("Edit"), |ui| {
            // Nothing can be edited mid-drag, or while the game plays.
            let busy = self.viewport.is_dragging() || self.playing();
            // "Undo Move Pad", so it's clear what will be undone: a step of
            // the tab in use (`undo_target.rs`).
            let steps = self.undo_steps();
            let undo_busy = self.undo_busy();
            // Whose history it is: "Material history" (ease-of-use M6).
            widgets::section_label(ui, &history_title(&self.undo_target_name()));
            let undo_label = steps.undo.first().cloned();
            let undo = egui::Button::new(item(
                ui,
                icons::ARROW_COUNTER_CLOCKWISE,
                match &undo_label {
                    Some(label) => tr_args("Undo {label}", &[("label", label)]),
                    None => tr("Undo").to_owned(),
                },
            ))
            .shortcut_text(crate::shortcuts::Action::Undo.menu_text(ui.ctx()));
            if ui
                .add_enabled(undo_label.is_some() && !undo_busy, undo)
                .clicked()
            {
                self.undo();
            }
            let redo_label = steps.redo.first().cloned();
            let redo = egui::Button::new(item(
                ui,
                icons::ARROW_CLOCKWISE,
                match &redo_label {
                    Some(label) => tr_args("Redo {label}", &[("label", label)]),
                    None => tr("Redo").to_owned(),
                },
            ))
            .shortcut_text(crate::shortcuts::Action::Redo.menu_text(ui.ctx()));
            if ui
                .add_enabled(redo_label.is_some() && !undo_busy, redo)
                .clicked()
            {
                self.redo();
            }
            ui.add_enabled_ui(!undo_busy, |ui| {
                crate::widgets::menu_button(
                    ui,
                    Some(icons::CLOCK_COUNTER_CLOCKWISE),
                    tr("Undo History"),
                    |ui| {
                        if let Some(jump) = undo_history(ui, &steps) {
                            self.jump_in_history(jump);
                            ui.close();
                        }
                    },
                );
            });
            ui.separator();

            // These act on the selection, the same as its right-click menu in the Explorer.
            let selected = self.selected;
            let renamable = selected
                .and_then(|id| self.world.get(id))
                .is_some_and(properties::can_rename)
                && !self.playing();
            let editable =
                selected.is_some_and(|id| tree::check_editable(&self.world, id).is_ok()) && !busy;
            let rename = egui::Button::new(item(ui, icons::PENCIL_SIMPLE, tr("Rename")))
                .shortcut_text(crate::shortcuts::Action::Rename.menu_text(ui.ctx()));
            if ui.add_enabled(renamable, rename).clicked()
                && let Some(id) = selected
            {
                self.explorer.start_rename(&self.world, id);
            }
            let duplicate = egui::Button::new(item(ui, icons::COPY, tr("Duplicate")))
                .shortcut_text(crate::shortcuts::Action::Duplicate.menu_text(ui.ctx()));
            if ui.add_enabled(editable, duplicate).clicked() && selected.is_some() {
                self.duplicate_selected();
            }
            let drop = egui::Button::new(item(ui, icons::ARROW_LINE_DOWN, tr("Drop to Surface")))
                .shortcut_text(crate::shortcuts::Action::DropToSurface.menu_text(ui.ctx()));
            if ui
                .add_enabled(editable, drop)
                .tip(tr(
                    "Drop what's selected straight down onto the surface below it.",
                ))
                .clicked()
            {
                self.drop_selection_to_surface();
            }
            let deletable =
                selected.is_some_and(|id| tree::check_delete(&self.world, id).is_ok()) && !busy;
            let delete = egui::Button::new(item(ui, icons::TRASH, tr("Delete")))
                .shortcut_text(crate::shortcuts::Action::Delete.menu_text(ui.ctx()));
            let plants = self.plants.any() && !busy;
            if ui.add_enabled(deletable || plants, delete).clicked() {
                if selected.is_some() {
                    self.delete_selected();
                } else {
                    self.delete_plants();
                }
            }
            ui.separator();
            // One search for everything: commands, objects, files and
            // settings. Ctrl+Shift+P and Ctrl+P open the same list (the first
            // with `>` typed, for commands only), so they have no items here.
            let search = egui::Button::new(item(ui, icons::MAGNIFYING_GLASS, tr("Search…")))
                .shortcut_text(crate::shortcuts::Action::Search.menu_text(ui.ctx()));
            if ui.add(search).clicked() {
                self.palette.toggle();
            }
            let find = egui::Button::new(item(ui, icons::MAGNIFYING_GLASS, tr("Find in Scripts…")))
                .shortcut_text(crate::shortcuts::Action::FindInScripts.menu_text(ui.ctx()));
            if ui.add_enabled(self.project.is_some(), find).clicked() {
                self.find.show_and_focus();
                self.search_scripts();
            }
            let update =
                egui::Button::new(item(ui, icons::ARROWS_CLOCKWISE, tr("Update Scripts…")));
            if ui
                .add_enabled(self.project.is_some() && !busy, update)
                .tip(tr(
                    "Change the old names in every script to the names Axcenity uses now.",
                ))
                .clicked()
            {
                self.ask_update_scripts();
            }
        });
        // View: the editor's own windows and how they're laid out. The
        // look of the whole editor (theme, accent, text size) is in
        // Settings, one click away on the gear at the right.
        ui.menu_button(tr("View"), |ui| {
            widgets::section_label(ui, tr("Panels"));
            for group in Pane::GROUPS {
                crate::widgets::menu_button(ui, Some(group.icon), group.label, |ui| {
                    for &pane in group.panes {
                        // A tool menu shows while its tool is in use,
                        // over the Scene view or docked, unless it's hidden.
                        let menu = pane.is_tool_menu();
                        let shown = if menu {
                            self.layout.menu_shown(pane)
                        } else {
                            self.layout.is_open(pane)
                        };
                        let entry =
                            egui::Button::selectable(shown, item(ui, pane.icon(), pane.label()));
                        let tip = if menu {
                            tr("Show or hide it while its tool is in use. Drag it by its name to move it, or onto a panel to dock it there.")
                        } else {
                            tr("Show or hide it. Drag a panel by its tab to move it.")
                        };
                        if ui.add(entry).tip(tip).clicked() {
                            if menu {
                                self.layout.toggle_menu(pane);
                            } else {
                                self.layout.toggle(pane);
                            }
                        }
                    }
                });
            }
            ui.separator();
            if ui
                .button(item(ui, icons::ARROW_COUNTER_CLOCKWISE, tr("Reset Layout")))
                .tip(tr("Put every panel back where it starts."))
                .clicked()
            {
                self.layout.reset();
            }
            let mut folded = self.layout.is_folded();
            if ui
                .checkbox(&mut folded, tr("Fold the Right Column"))
                .tip(tr(
                    "Fold the panels down the right to a strip of tabs: a tab slides its panel out \
                     over the Scene, and back when you're done.",
                ))
                .clicked()
            {
                self.layout.toggle_fold();
            }
            crate::widgets::menu_button(ui, Some(icons::LAYOUT), tr("Layout"), |ui| {
                self.layout_menu(ui);
            });
            ui.separator();
            if ui
                .button(item(ui, icons::STAR, tr("New Ribbon Tab…")))
                .tip(tr(
                    "Make your own ribbon tab from any of the ribbon's groups.",
                ))
                .clicked()
            {
                self.ribbon_tabs.edit(None);
            }
        });
        // Viewport: what the Scene view draws over the world while editing,
        // so there's nothing in it until a project is open (the same
        // switches stay in Settings > Viewport).
        let project = self.project.is_some();
        ui.add_enabled_ui(project, |ui| {
            ui.menu_button(tr("Viewport"), |ui| self.viewport_menu(ui))
                .response
                .on_disabled_hover_text(tr("Open a project to change what the viewport shows."));
        });
        ui.menu_button(tr("Debug"), |ui| {
            if ui
                .button(item(ui, icons::GAUGE, tr("Graphics Benchmark…")))
                .tip(tr(
                    "Measure how this computer draws the viewport and get recommended \
                         editor graphics settings. Changes nothing until you apply them.",
                ))
                .clicked()
            {
                self.open_graphics_benchmark();
            }
            if ui
                .add_enabled(
                    project,
                    egui::Button::new(item(ui, icons::BONE, tr("Animator Inspector…"))),
                )
                .tip(tr(
                    "During Play, watch the selected Animator live: its state, blends, \
                         layers, tracks, parameters and the events it fires.",
                ))
                .on_disabled_hover_text(tr("Open a project first."))
                .clicked()
            {
                self.open_animator_inspector();
            }
            // Only in debug builds (`cargo run`), never in a release.
            if cfg!(debug_assertions) {
                ui.separator();
                let panic = egui::Button::new(item(ui, icons::WARNING, tr("Panic during Play")));
                if ui
                    .add_enabled(self.playing(), panic)
                    .tip(tr(
                        "Makes the engine panic on the next frame, to check that \
                             Play stops and reports it instead of closing the editor.",
                    ))
                    .on_disabled_hover_text(tr("Press Play first."))
                    .clicked()
                    && let Some(session) = &mut self.play
                {
                    session.panic_next_frame();
                }
            }
        });
        ui.menu_button(tr("Help"), |ui| {
            if ui
                .add_enabled(
                    self.project.is_some(),
                    egui::Button::selectable(
                        self.learn_open,
                        item(ui, icons::BOOK_OPEN, tr("Learn")),
                    ),
                )
                .tip(tr("Tutorials and the API Reference, beside your project"))
                .on_disabled_hover_text(tr("Learn is on the start screen until a project is open."))
                .clicked()
            {
                self.learn_open = !self.learn_open;
            }
            if ui
                .button(item(ui, icons::GIT_BRANCH, tr("Version Explorer")))
                .tip(tr(
                    "This build's version, the releases, features, known issues, \
                         and what changed between two versions",
                ))
                .clicked()
            {
                self.layout.open(Pane::VersionExplorer);
            }
            if ui
                .button(item(ui, icons::ARROW_CIRCLE_UP, tr("Check for Updates…")))
                .clicked()
            {
                self.open_updates();
            }
            if ui
                .button(item(ui, icons::INFO, tr("About Axcenity")))
                .clicked()
            {
                self.about_open = true;
            }
        });
    }

    /// Menu bar > Viewport: the guides drawn over the Scene view while
    /// editing, what it shows (View Mode) and the debug overlays. These are
    /// the user's own and saved between runs; Settings > Viewport has them
    /// all too, with the grid's strength.
    pub(in crate::app) fn viewport_menu(&mut self, ui: &mut egui::Ui) {
        widgets::section_label(ui, tr("Guides"));
        overlay_menu_item(
            ui,
            &mut self.grid,
            icons::GRID_NINE,
            tr("Grid"),
            tr("The measuring grid on the ground plate, with its distances in units."),
        );
        overlay_menu_item(
            ui,
            &mut self.view_cube,
            icons::CUBE_FOCUS,
            tr("View Cube"),
            tr(
                "The cube in the viewport's corner: click a face, edge or corner to look from there.",
            ),
        );
        overlay_menu_item(
            ui,
            &mut self.wind_dial,
            icons::WIND,
            tr("Wind Dial"),
            WIND_DIAL_HINT,
        );
        overlay_menu_item(
            ui,
            &mut self.viewport_bar,
            icons::SLIDERS_HORIZONTAL,
            tr("Viewport Bar"),
            VIEWPORT_BAR_HINT,
        );
        overlay_menu_item(
            ui,
            &mut self.light_cones,
            icons::FLASHLIGHT,
            tr("Light Cones"),
            tr(
                "Where every light shines. Off, only the selected light (or the part it's in) shows its cone.",
            ),
        );
        overlay_menu_item(
            ui,
            &mut self.game_ui,
            icons::BROWSER,
            tr("Game UI"),
            tr(
                "The game's Screens (its HUD and menus) over the scene while editing. Off, they show only in Play, or while one of their elements is selected.",
            ),
        );
        overlay_menu_item(
            ui,
            &mut self.ray_badge,
            icons::SUN,
            tr("Ray Tracing Badge"),
            RAY_BADGE_HINT,
        );
        overlay_menu_item(
            ui,
            &mut self.move_guide,
            icons::ARROWS_OUT_CARDINAL,
            tr("Movement Guide"),
            MOVE_GUIDE_HINT,
        );
        ui.separator();
        crate::widgets::menu_button(ui, Some(icons::EYE), tr("View Mode"), |ui| {
            for mode in ViewMode::all() {
                let item = widgets::menu_choice(self.view_mode == mode, plain(ui, mode.label()));
                if ui.add(item).tip(mode.hint()).clicked() {
                    self.view_mode = mode;
                    ui.close();
                }
            }
        });
        widgets::section_label(ui, tr("Overlays"));
        self.overlay_items(ui, false);
        ui.separator();
        if ui
            .button(theme::menu_item(
                ui.ctx(),
                icons::SLIDERS,
                tr("Viewport Settings…"),
            ))
            .tip(tr("All of these, and the grid's strength, in Settings."))
            .clicked()
        {
            self.settings.open = true;
            self.settings.page = settings::SettingsPage::Viewport;
        }
    }

    /// File > Build Game ▸: a game anyone can run without the editor, for
    /// this OS or another, and whether it shows the splash. `enabled` is
    /// false with no project open, or during Play.
    fn build_game_menu(&mut self, ui: &mut egui::Ui, enabled: bool) {
        crate::widgets::menu_button(ui, Some(icons::FILE_ARROW_UP), tr("Build Game"), |ui| {
            self.build_game_list(ui, enabled);
        });
    }

    /// What File > Build Game ▸ lists: where to build for, then Build
    /// Settings ▸.
    pub(in crate::app) fn build_game_list(&mut self, ui: &mut egui::Ui, enabled: bool) {
        if ui
            .add_enabled(enabled, egui::Button::new(plain(ui, tr("For this OS"))))
            .clicked()
        {
            self.export_game_with_dialog();
            ui.close();
        }
        ui.separator();
        for (target, label) in [
            (files::ExportTarget::Windows, "For Windows"),
            (files::ExportTarget::MacOS, "For macOS"),
            (files::ExportTarget::Linux, "For Linux"),
        ] {
            if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                self.export_game_for_with_dialog(target);
                ui.close();
            }
        }
        if !enabled {
            ui.weak(if self.playing() {
                "Press Stop before building."
            } else {
                "Open a project first."
            });
        }
        ui.separator();
        // What a first game never needs, one step further in, so the
        // list is short and opens beside its row.
        crate::widgets::menu_button(ui, Some(icons::SLIDERS), tr("Build Settings"), |ui| {
            self.build_settings_menu(ui);
        });
    }

    /// Build Game ▸ Build Settings ▸: the build profile, the loading
    /// screen, the Game Console, the ray traced look and VR.
    pub(in crate::app) fn build_settings_menu(&mut self, ui: &mut egui::Ui) {
        self.build_profile_menu(ui);
        ui.separator();
        self.loading_screen_menu(ui);
        ui.separator();
        let switches = self
            .project
            .as_ref()
            .map(|project| (project.developer_console, project.ray_traced_by_default));
        if let Some((mut on, mut ray_traced)) = switches {
            if ui
                .checkbox(&mut on, tr("Game Console (F9)"))
                .tip(tr(
                    "Built games open the Game Console with F9: the log, stats and \
                     commands. Play in the editor and --dev have it anyway.",
                ))
                .changed()
            {
                self.set_developer_console(on);
            }
            if ui
                .checkbox(&mut ray_traced, tr("Ray Traced Look by Default"))
                .tip(tr(
                    "A built game's first start on a GPU that can ray trace turns on \
                     hardware ray tracing with ray traced shadows and ambient occlusion. \
                     Players can change it after (UserGameSettings.HardwareRayTracing).",
                ))
                .changed()
            {
                self.set_ray_traced_by_default(ray_traced);
            }
        }
        // Whether built games are played in a VR headset (VR8).
        if let Some(now) = self.project.as_ref().map(|project| project.vr) {
            ui.separator();
            for vr in axcenity_project::VrSupport::ALL {
                if ui
                    .radio(now == vr, command_palette::vr_label(vr))
                    .tip(vr.meaning())
                    .clicked()
                    && now != vr
                {
                    self.set_vr_support(vr);
                }
            }
        }
    }

    /// The Build Game menu's build profiles (R13): Release, Development and
    /// the project's own (`build-profiles.json`), the picked one ticked.
    fn build_profile_menu(&mut self, ui: &mut egui::Ui) {
        let Some(project) = &self.project else {
            return;
        };
        let folder = project.folder.clone();
        ui.label(tr("Build profile"));
        let profiles = match axcenity_project::BuildProfiles::read(&folder) {
            Ok(profiles) => profiles,
            Err(err) => {
                ui.weak(format!(
                    "{} can't be read: {err}",
                    axcenity_project::BUILD_PROFILES_FILE
                ));
                axcenity_project::BuildProfiles::default()
            }
        };
        let picked = files::picked_profile(&folder);
        let mut chosen = None;
        for name in profiles.names() {
            let tip = profiles
                .get(&name)
                .map(|profile| profile.describe())
                .unwrap_or_default();
            if ui.radio(name == picked, name.as_str()).tip(tip).clicked() && name != picked {
                chosen = Some(name);
            }
        }
        if let Some(name) = chosen {
            self.pick_build_profile(&name);
        }
    }

    /// The Build Game menu's loading screen: the Axcenity splash, none, or
    /// one of the Workspace's ScreenGuis, for how long and whether it waits
    /// for a script.
    fn loading_screen_menu(&mut self, ui: &mut egui::Ui) {
        let Some(project) = &self.project else {
            ui.weak(tr("Loading screen: open a project first."));
            return;
        };
        let (show_splash, mut loading) = (project.show_splash, project.loading_screen.clone());
        ui.label(tr("Loading screen"));
        #[derive(PartialEq)]
        enum Choice {
            Splash,
            Nothing,
            Gui(String),
        }
        let current = match loading.screen_gui.as_str() {
            "" if show_splash => Choice::Splash,
            "" => Choice::Nothing,
            name => Choice::Gui(name.to_owned()),
        };
        let mut choices = vec![
            (Choice::Splash, "Axcenity splash".to_owned()),
            (Choice::Nothing, "None".to_owned()),
        ];
        let workspace = self.world.workspace();
        for id in self.world.descendants(workspace) {
            if let Some(gui) = self.world.get(id)
                && gui.class() == ClassName::ScreenGui
                && !choices
                    .iter()
                    .any(|(choice, _)| *choice == Choice::Gui(gui.name().to_owned()))
            {
                choices.push((Choice::Gui(gui.name().to_owned()), gui.name().to_owned()));
            }
        }
        // A saved name with no ScreenGui left: still shown, so it can be changed.
        if let Choice::Gui(name) = &current
            && !choices.iter().any(|(choice, _)| choice == &current)
        {
            choices.push((Choice::Gui(name.clone()), format!("{name} (missing)")));
        }
        let mut picked = None;
        for (choice, label) in choices {
            if ui.radio(choice == current, label).clicked() && choice != current {
                picked = Some(choice);
            }
        }
        let none_shown = picked.as_ref().unwrap_or(&current) == &Choice::Nothing;
        match picked {
            Some(Choice::Splash) => {
                loading.screen_gui.clear();
                self.set_loading_screen(loading.clone());
                self.set_show_splash(true);
            }
            Some(Choice::Nothing) => {
                loading.screen_gui.clear();
                self.set_loading_screen(loading.clone());
                self.set_show_splash(false);
            }
            Some(Choice::Gui(name)) => {
                loading.screen_gui = name;
                self.set_loading_screen(loading.clone());
            }
            None => {}
        }
        if !loading.screen_gui.is_empty() {
            let mut seconds = loading.min_seconds;
            let response = ui
                .horizontal(|ui| {
                    ui.label(tr("Show for at least"));
                    ui.add(
                        egui::DragValue::new(&mut seconds)
                            .range(0.0..=60.0)
                            .speed(0.1)
                            .fixed_decimals(1)
                            .suffix(" s"),
                    )
                })
                .inner;
            // Saved when a drag ends or a typed value is in, not every frame.
            loading.min_seconds = seconds;
            if let Some(project) = &mut self.project {
                project.loading_screen.min_seconds = seconds;
            }
            if response.drag_stopped() || (response.changed() && !response.dragged()) {
                self.set_loading_screen(loading.clone());
            }
        }
        if !none_shown {
            let mut wait = loading.wait_for_script;
            if ui
                .checkbox(&mut wait, tr("Wait for a script"))
                .tip(tr("Stays up until a ClientScript calls \
                     game:GetService(\"LoadFirst\"):RemoveDefaultLoadingScreen()"))
                .changed()
            {
                loading.wait_for_script = wait;
                self.set_loading_screen(loading);
            }
        }
    }
}

/// How many steps to undo (negative) or redo (positive), picked in
/// Edit ▸ Undo History.
pub(in crate::app) type HistoryJump = isize;

/// The newest steps that can be undone and redone, at most this many of each.
pub(in crate::app) const HISTORY_ROWS: usize = 25;

/// Edit ▸ Undo History: the steps that can be redone (dimmed, the furthest
/// at the top), then the steps that can be undone, newest first. Clicking
/// a step undoes back to before it, or redoes up to it.
fn undo_history(
    ui: &mut egui::Ui,
    steps: &crate::app::undo_target::UndoSteps,
) -> Option<HistoryJump> {
    let (undo, redo) = (&steps.undo, &steps.redo);
    if undo.is_empty() && redo.is_empty() {
        ui.weak(tr("Nothing to undo yet."));
        return None;
    }
    let mut jump = None;
    let palette = theme::palette(ui.ctx());
    for (index, label) in redo.iter().enumerate().take(HISTORY_ROWS).rev() {
        let text = egui::RichText::new(theme::with_icon(icons::ARROW_CLOCKWISE, label))
            .color(palette.text_weak);
        if ui
            .button(text)
            .tip(tr("Undone. Click to redo every step up to this one."))
            .clicked()
        {
            jump = Some(index as isize + 1);
        }
    }
    if !redo.is_empty() && !undo.is_empty() {
        ui.separator();
    }
    for (index, label) in undo.iter().enumerate().take(HISTORY_ROWS) {
        if ui
            .button(theme::menu_item(
                ui.ctx(),
                icons::ARROW_COUNTER_CLOCKWISE,
                label,
            ))
            .tip(tr("Click to undo this step and every step after it."))
            .clicked()
        {
            jump = Some(-(index as isize + 1));
        }
    }
    if undo.len() > HISTORY_ROWS {
        let older = undo.len() - HISTORY_ROWS;
        ui.weak(tr_args("and {count} older", &[("count", &older)]));
    }
    jump
}

/// "Scene history", "Material history": the title over a history's steps.
fn history_title(name: &str) -> String {
    tr_args("{history} history", &[("history", &name)])
}

impl EditorApp {
    /// The menu bar's undo chip (ease-of-use M6): it names the history
    /// Ctrl+Z acts on now ("Scene", "Material", "Tree Studio"), so which
    /// undo is used is never a guess. Its hover says what Ctrl+Z will undo
    /// and how the history is chosen; a click lists the history's steps, as
    /// Edit ▸ Undo History does. Not during Play or in Character Studio.
    fn undo_chip(&mut self, ui: &mut egui::Ui) {
        if self.project.is_none() || self.playing() || self.character_workspace.is_some() {
            return;
        }
        let name = self.undo_target_name();
        let steps = self.undo_steps();
        let keys = crate::shortcuts::Action::Undo.menu_text(ui.ctx());
        let next = match steps.undo.first() {
            Some(step) => tr_args(
                "{keys} undoes \"{step}\" in {history}.",
                &[("keys", &keys), ("step", step), ("history", &name)],
            ),
            None => tr_args("Nothing to undo in {history} yet.", &[("history", &name)]),
        };
        let tip = format!(
            "{next}\n{}",
            tr(
                "Undo follows the tab you last clicked. The Material, Tree Studio, Model \
                Studio and other studio tabs, block scripts and Event Graphs keep their own \
                history; every other tab undoes the scene."
            )
        );
        let palette = theme::palette(ui.ctx());
        let text = egui::RichText::new(theme::with_icon(icons::ARROW_COUNTER_CLOCKWISE, &name))
            .color(palette.text_weak)
            .size(theme::type_scale::SMALL);
        let response = ui.add(egui::Button::new(text).frame(false)).tip(tip);
        let busy = self.undo_busy();
        egui::Popup::menu(&response).show(|ui| {
            widgets::section_label(ui, &history_title(&name));
            ui.add_enabled_ui(!busy, |ui| {
                if let Some(jump) = undo_history(ui, &steps) {
                    self.jump_in_history(jump);
                    ui.close();
                }
            });
        });
    }
}

/// A menu item with `icon` in the menu's icon column (`theme::menu_item`).
fn item(ui: &egui::Ui, icon: &str, text: impl Into<String>) -> egui::Atoms<'static> {
    theme::menu_item(ui.ctx(), icon, text)
}

/// A menu item without an icon, its label lined up with those that have one.
fn plain(ui: &egui::Ui, text: impl Into<String>) -> egui::Atoms<'static> {
    theme::menu_entry(ui.ctx(), None, text)
}
