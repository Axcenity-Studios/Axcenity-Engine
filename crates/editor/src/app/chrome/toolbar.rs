use super::ribbon_menus::{insert_hint, insert_items, insert_menu};
use super::*;
use crate::app::ribbon_pictures::{self, BuildPicture, CodePicture, SnapPicture};
use crate::widgets::Tip;
use axcenity_locale::{tr, tr_args, tr_key};

/// Why the scene tools are greyed out.
const SCENE_HIDDEN: &str = "These act on the Scene View: show it (Show Scene, before these \
                            tools) to use them.";

impl EditorApp {
    /// The ribbon under the menu bar: the tools, the snapping settings, then
    /// buttons that insert each primitive and each kind of script. The
    /// ribbon's tabs, on the app background like the header, over the
    /// ribbon itself, a shade lighter with a hairline above and below, so
    /// the tabs don't run into its buttons. Play, Run and Stop are pinned at
    /// the right of the tabs' row, so they're there whichever tab shows.
    pub(in crate::app) fn toolbar(&mut self, ui: &mut egui::Ui) {
        let palette = theme::palette(ui.ctx());
        ui.spacing_mut().item_spacing.y = 0.0;
        let centered = self.appearance.ribbon == theme::RibbonAlign::Centered;
        let mut clicks = RibbonClicks::default();
        let active_tab = egui::Frame::new()
            .inner_margin(egui::Margin {
                left: 8,
                right: 8,
                top: 2,
                bottom: 0,
            })
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let tab = self.ribbon_tabs.tab_bar(ui, centered);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.pinned_play(ui, &mut clicks);
                    });
                    tab
                })
                .inner
            })
            .inner;
        let groups = self.ribbon_tabs.groups();
        let ribbon = egui::Frame::new()
            .fill(palette.panel)
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                // Every tab keeps the tallest tab's height (Home's snapping
                // grid), so the panels below don't jump when tabs change.
                let tallest_id = ribbon::tallest_id(ui.ctx());
                let tallest: f32 = ui.data(|d| d.get_temp(tallest_id)).unwrap_or(0.0);
                ui.set_min_height(tallest);
                let top = ui.min_rect().top();
                self.ribbon_row(ui, &groups, &mut clicks, "ribbon");
                let height = ui.min_rect().bottom() - top;
                if height > tallest {
                    ui.data_mut(|d| d.insert_temp(tallest_id, height));
                }
            })
            .response
            .rect;
        let line = egui::Stroke::new(1.0_f32, palette.border);
        let painter = ui.painter();
        painter.hline(ribbon.x_range(), ribbon.top() + 0.5, line);
        painter.hline(ribbon.x_range(), ribbon.bottom() - 0.5, line);
        // The active tab is filled like the ribbon and joins it, over the line.
        if let Some(tab) = active_tab {
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(tab.left() + 1.0, ribbon.top() - 0.5),
                    egui::pos2(tab.right() - 1.0, ribbon.top() + 1.0),
                ),
                0,
                palette.panel,
            );
        }
        if let Some(what) = clicks.insert {
            let near = self.selected;
            self.act(Action::Insert { what, near });
        }
        if let Some(class) = clicks.insert_script {
            self.act(Action::InsertScript(class));
        }
        if clicks.insert_controls {
            self.insert_controls_ui();
        }
        if clicks.insert_game_menu {
            self.insert_game_menu();
        }
        if clicks.weld {
            self.weld_selected();
        }
        if clicks.new_sketch {
            self.start_sketch();
        }
        if clicks.pull {
            self.toggle_pull_tool();
        }
        if let Some(tool) = clicks.draw {
            self.toggle_draw_tool(tool);
        }
        if clicks.offset {
            self.toggle_offset_tool();
        }
        if let Some(axis) = clicks.flip {
            self.flip_selected(axis);
        }
        if let Some(kind) = clicks.guide {
            self.toggle_guide_tool(kind);
        }
        if let Some(preset) = clicks.road {
            self.toggle_road_tool(preset);
        }
        if let Some(shelf) = clicks.place {
            self.open_place(Some(shelf));
        }
        if clicks.delete_guides {
            self.delete_all_guides();
        }
        if clicks.measure {
            self.toggle_measure_tool();
        }
        if clicks.section {
            self.toggle_section();
        }
        if clicks.check_overlaps {
            self.check_overlaps(ui.ctx());
        }
        if clicks.pin {
            self.add_pin();
        }
        if clicks.phases {
            self.toggle_phases(ui.ctx());
        }
        if clicks.keep_dimensions {
            self.keep_dimensions();
        }
        if clicks.review_kit {
            self.insert_review_kit();
        }
        if let Some(id) = clicks.make_drivable {
            self.make_drivable(id);
        }
        if let Some(kind) = clicks.vehicle_kind {
            self.insert_vehicle_kind(kind, self.selected);
        }
        if let Some(mode) = clicks.transit_line {
            self.insert_transit_line(mode);
        }
        if clicks.metro_train {
            self.insert_metro_train();
        }
        if clicks.metro_station {
            self.arm_station(axcenity_procedural::PathPreset::DoubleTrack);
        }
        if clicks.ferry_route {
            self.insert_ferry_route();
        }
        if let Some(action) = clicks.solid {
            self.solid_action(action);
        }
        if let Some(class) = clicks.constraint {
            self.pick_constraint_tool(class);
        }
        if clicks.bake_probes {
            self.bake_probes_asked = true;
        }
        if clicks.fill_probes {
            self.fill_with_probes();
        }
        if clicks.import {
            self.import_with_dialog(axcenity_assets::PROJECT_TEXTURES_FOLDER);
        }
        if clicks.check_assets {
            self.run_asset_check();
        }
        if clicks.play {
            if self.paused() {
                self.continue_play();
            } else if self.playing() {
                self.pause_play();
            } else {
                self.play();
            }
        }
        if let Some(mode) = clicks.play_in {
            self.play_in(mode);
        }
        if clicks.run {
            self.run();
        }
        if clicks.stop {
            self.stop();
        }
    }

    /// Insert > Nature: a tree of each species, and the Tree Studio to
    /// shape them.
    fn nature_menu(&mut self, ui: &mut egui::Ui, playing: bool, chosen: &mut Option<Insertable>) {
        let button = ui
            .add_enabled(
                !playing,
                RibbonButton::new(icons::TREE, tr("Nature"))
                    .picture(ribbon_pictures::draw_nature)
                    .dropdown(),
            )
            .on_hover_text(tr(
                "Insert a tree of a species (oak, maple, birch, willow, poplar, pine, spruce, \
                 bush or a dead tree) or rocks and wood for an environment, each made from a \
                 recipe written into the project, or open the Tree Studio to shape trees.",
            ))
            .on_disabled_hover_text(tr("Press Stop to edit."));
        let mut species = None;
        let mut street = None;
        let mut studio = false;
        let mut debris = None;
        let mut ivy = None;
        let mut weeds = None;
        let mut hedge = None;
        let can_make_hedge = !self.hedge_hosts().is_empty();
        let can_grow_ivy = !self.ivy_hosts().is_empty();
        let environment = self.debris_environment();
        egui::Popup::menu(&button).show(|ui| {
            insert_items(ui, &[&Insertable::NATURE], chosen);
            ui.separator();
            for preset in axcenity_procedural::tree::Preset::ALL {
                let icon = match preset {
                    axcenity_procedural::tree::Preset::Pine
                    | axcenity_procedural::tree::Preset::WhitePine
                    | axcenity_procedural::tree::Preset::Spruce
                    | axcenity_procedural::tree::Preset::BlueSpruce
                    | axcenity_procedural::tree::Preset::Juniper
                    | axcenity_procedural::tree::Preset::PineSapling
                    | axcenity_procedural::tree::Preset::BaldCypress
                    | axcenity_procedural::tree::Preset::MontereyCypress => icons::TREE_EVERGREEN,
                    axcenity_procedural::tree::Preset::Bush
                    | axcenity_procedural::tree::Preset::Boxwood
                    | axcenity_procedural::tree::Preset::Bramble
                    | axcenity_procedural::tree::Preset::BerryShrub
                    | axcenity_procedural::tree::Preset::SeaGrape
                    | axcenity_procedural::tree::Preset::Banksia => icons::PLANT,
                    axcenity_procedural::tree::Preset::CoconutPalm
                    | axcenity_procedural::tree::Preset::FanPalm
                    | axcenity_procedural::tree::Preset::TreeFern => icons::TREE_PALM,
                    _ => icons::TREE,
                };
                // A species planted along streets offers its street size
                // beside its full size (the street review, 2026-12-30).
                if axcenity_procedural::tree::TreeRecipe::street_size(preset).is_some() {
                    ui.menu_button(theme::menu_item(ui.ctx(), icon, preset.name()), |ui| {
                        // The full size says plainly what it costs: on
                        // a desktop GPU at 2560x1440 a street of twelve 21 m Maples took
                        // 18 to 20 ms a frame against 10.7 for main's 8 m
                        // ones, most of it their shadows and the crowns
                        // filling the view (2026-12-30).
                        let full = format!(
                            "{} {}",
                            preset.description(),
                            tr("A grown tree is costly to draw: a street lined with them can take 7 to 9 ms more of each frame than the same street of smaller trees. For streets, use the street size.")
                        );
                        if ui.button(tr("Full size")).tip(full).clicked()
                        {
                            species = Some(preset);
                            ui.close();
                        }
                        if ui
                            .button(tr("Street size"))
                            .tip(tr("A younger, smaller tree for a street: about half as tall, its crown lifted clear of the cars and people under it."))
                            .clicked()
                        {
                            street = Some(preset);
                            ui.close();
                        }
                    });
                    continue;
                }
                if ui
                    .button(theme::menu_item(ui.ctx(), icon, preset.name()))
                    .tip(preset.description())
                    .clicked()
                {
                    species = Some(preset);
                    ui.close();
                }
            }
            ui.separator();
            debris = crate::app::debris::rocks_and_wood_menu(ui, environment);
            ivy = crate::app::ivy::ivy_menu(ui, can_grow_ivy);
            weeds = crate::app::edge_weeds::edge_weeds_menu(ui, can_grow_ivy);
            hedge = crate::app::hedge::hedge_menu(ui, can_make_hedge);
            ui.separator();
            if ui
                .button(theme::menu_item(
                    ui.ctx(),
                    Pane::TreeStudio.icon(),
                    tr("Tree Studio…"),
                ))
                .tip(tr(
                    "Shape a tree's size, branches, bark and leaves, with a live preview.",
                ))
                .clicked()
            {
                studio = true;
                ui.close();
            }
        });
        if let Some(species) = species {
            let near = self.selected;
            self.insert_tree_species(species, near);
        }
        if let Some(species) = street {
            let near = self.selected;
            self.insert_street_tree(species, near);
        }
        if studio {
            self.open_tree_studio();
        }
        if let Some(choice) = debris {
            let near = self.selected;
            self.debris_choice(choice, near);
        }
        if let Some(style) = ivy {
            self.grow_ivy(style);
        }
        if let Some(amount) = weeds {
            self.grow_edge_weeds(amount);
        }
        if let Some(look) = hedge {
            self.start_hedge(look);
        }
    }

    /// Insert ▸ Decals: a plain decal, the built-in wear decals (cracks,
    /// a pothole patch, lane paint, tracks, stains, curb debris, a trail)
    /// and a Road Wear scatter palette of them.
    /// Effects ▸ Particles: a plain ParticleEmitter, or one set up as a
    /// fire, smoke, sparks and so on inside each selected part, and a test
    /// burst from the selected parts' emitters. (This was the Emission
    /// tool's particle half; a part's own glow is in Properties.)
    fn particles_menu(
        &mut self,
        ui: &mut egui::Ui,
        playing: bool,
        chosen: &mut Option<Insertable>,
    ) {
        let particles = Insertable::ParticleEmitter;
        let button = ui
            .add_enabled(
                !playing,
                RibbonButton::new(theme::insert_icon(particles), tr("Particles"))
                    .picture(ribbon_pictures::draw_particles)
                    .dropdown(),
            )
            .on_hover_text(tr(
                "Insert a ParticleEmitter, or put one set up as fire, smoke, sparks, stars or \
                 magic in each selected part.",
            ))
            .on_disabled_hover_text(tr("Press Stop to edit."));
        let parts = self.tool_parts();
        let emitters =
            build_tools::lights_in(&self.world, &parts, ClassName::ParticleEmitter).len();
        let mut action = None;
        egui::Popup::menu(&button).show(|ui| {
            insert_items(ui, &[&[particles]], chosen);
            ui.separator();
            ui.label(
                egui::RichText::new(tr("In the selected parts"))
                    .size(theme::type_scale::SMALL)
                    .weak(),
            );
            for kind in axcenity_core::ParticleType::ALL {
                if ui
                    .add_enabled(
                        !parts.is_empty(),
                        egui::Button::new(theme::menu_item(
                            ui.ctx(),
                            theme::class_icon(ClassName::ParticleEmitter),
                            kind.as_str(),
                        )),
                    )
                    .tip(tr_args(
                        "Put a ParticleEmitter set up as {kind} in each selected part.",
                        &[("kind", &kind.as_str().to_lowercase())],
                    ))
                    .on_disabled_hover_text(tr("Select the parts to give it to."))
                    .clicked()
                {
                    action = Some(build_tools::ToolAction::AddEmitter(kind));
                    ui.close();
                }
            }
            ui.separator();
            if ui
                .add_enabled(
                    emitters > 0,
                    egui::Button::new(theme::menu_item(
                        ui.ctx(),
                        icons::SPARKLE,
                        tr("Burst from the selected parts"),
                    )),
                )
                .tip(tr(
                    "Give off 20 particles from each of their emitters, to see them.",
                ))
                .on_disabled_hover_text(tr("The selected parts have no ParticleEmitter."))
                .clicked()
            {
                action = Some(build_tools::ToolAction::Burst);
                ui.close();
            }
        });
        if let Some(action) = action {
            self.apply_tool_action(action);
        }
    }

    fn decals_menu(&mut self, ui: &mut egui::Ui, playing: bool, chosen: &mut Option<Insertable>) {
        let button = ui
            .add_enabled(
                !playing,
                RibbonButton::new(icons::STICKER, tr("Decals"))
                    .picture(ribbon_pictures::draw_decals)
                    .dropdown(),
            )
            .on_hover_text(tr(
                "Insert a decal: a plain one for your own picture, or a ready-made crack, \
                 pothole patch, worn line, tire mark, stain, curb debris or trail with its own \
                 bumps and shine, or make a Road Wear palette to paint them on with the Scatter \
                 brush.",
            ))
            .on_disabled_hover_text(tr("Press Stop to edit."));
        let mut wear = None;
        let mut palette = false;
        let mut new_look = false;
        egui::Popup::menu(&button).show(|ui| {
            insert_items(
                ui,
                &[&[Insertable::ProjectedDecal, Insertable::Decal]],
                chosen,
            );
            ui.separator();
            // Each kind under its heading; every one is a new random look.
            use axcenity_procedural::wear_decals::{WearDecal, WearGroup};
            for group in WearGroup::ALL {
                ui.label(
                    egui::RichText::new(tr(group.label()))
                        .size(theme::type_scale::SMALL)
                        .weak(),
                );
                for decal in WearDecal::ALL.into_iter().filter(|d| d.group() == group) {
                    if ui
                        .button(theme::menu_item(
                            ui.ctx(),
                            crate::app::wear_decals::icon(decal),
                            tr(decal.label()),
                        ))
                        .tip(tr(decal.description()))
                        .clicked()
                    {
                        wear = Some(decal);
                        ui.close();
                    }
                }
            }
            ui.separator();
            if ui
                .button(theme::menu_item(
                    ui.ctx(),
                    icons::SHUFFLE,
                    tr("New look for the selected wear decals"),
                ))
                .tip(tr(
                    "Every wear decal is made at random: this makes the selected ones again with \
                     a different look, where they are. Undo brings the old look back.",
                ))
                .clicked()
            {
                new_look = true;
                ui.close();
            }
            if ui
                .button(theme::menu_item(
                    ui.ctx(),
                    icons::GRAINS,
                    tr("Road Wear scatter palette"),
                ))
                .tip(tr(
                    "Make a scatter palette of cracks, patches, tire marks and stains, and open \
                     the Scatter panel: paint them onto the terrain with Paint decals.",
                ))
                .clicked()
            {
                palette = true;
                ui.close();
            }
        });
        if let Some(decal) = wear {
            let near = self.selected;
            self.insert_wear_decal(decal, near);
        }
        if palette {
            self.new_road_wear_palette();
        }
        if new_look {
            self.new_wear_decal_look();
        }
    }

    /// The Animate tab's studios, one click each: Animation, Sequencer,
    /// Character Studio on the selected character, and Face Studio.
    fn studios_ribbon(&mut self, ui: &mut egui::Ui, group: RibbonGroup) {
        ribbon::group_tinted(ui, group.label(), Some(group.hue()), |ui| {
            for (pane, hint) in [
                (
                    Pane::Animation,
                    tr(
                        "Show or hide Animation: the selected character's clips, poses and the \
                        state machine that picks what it plays.",
                    ),
                ),
                (
                    Pane::Sequencer,
                    tr(
                        "Show or hide the Sequencer: cutscenes, with cameras, clips, sounds \
                        and events on a timeline.",
                    ),
                ),
            ] {
                let picture = if pane == Pane::Animation {
                    ribbon_pictures::draw_animation
                } else {
                    ribbon_pictures::draw_sequencer
                };
                let button = RibbonButton::new(pane.icon(), pane.label())
                    .picture(picture)
                    .switch()
                    .selected(self.layout.is_open(pane));
                if ui.add(button).tip(hint).clicked() {
                    self.layout.toggle(pane);
                }
            }
            let character = self.selected.filter(|&id| {
                crate::character_workspace::game::editable_character(&self.world, id).is_some()
            });
            let body = RibbonButton::new(icons::USER_FOCUS, tr("Character Studio"))
                .picture(ribbon_pictures::draw_character_studio);
            if ui
                .add_enabled(character.is_some() && !self.playing(), body)
                .tip(tr(
                    "Change how the selected character looks: body, clothes, hair and face. \
                     Done brings it back here as one undo step.",
                ))
                .on_disabled_hover_text(if self.playing() {
                    tr("Press Stop to edit.")
                } else {
                    tr(
                        "Select a character in the Explorer or the viewport first, or add one \
                         with Character on the left.",
                    )
                })
                .clicked()
                && let Some(id) = character
            {
                // A failure is said in the Output.
                let _ = self.edit_in_character_studio(id);
            }
            let face =
                RibbonButton::new(Pane::CharacterStudio.icon(), Pane::CharacterStudio.label())
                    .picture(ribbon_pictures::draw_face_studio)
                    .switch()
                    .selected(self.layout.is_open(Pane::CharacterStudio));
            if ui
                .add(face)
                .tip(tr(
                    "Show or hide Face Studio: the selected character's face rig, expressions \
                     and lip sync.",
                ))
                .clicked()
            {
                self.layout.toggle(Pane::CharacterStudio);
            }
        });
    }

    /// Play (or Pause, Continue), Run and Stop at the right of the ribbon's
    /// tab row, styled like the navigation tabs, on every tab.
    fn pinned_play(&mut self, ui: &mut egui::Ui, clicks: &mut RibbonClicks) {
        let buttons = self.play_buttons(ui.ctx());
        // Drawn right to left, so Stop first.
        ui.spacing_mut().item_spacing.x = 2.0;
        for (index, button) in buttons.iter().enumerate().rev() {
            if index == 0 {
                self.pinned_play_window(ui, clicks);
            }
            let clicked = ui
                .add_enabled(
                    button.enabled,
                    ribbon::PinnedButton::new(button.icon, button.label, button.color),
                )
                .tip(&button.hover)
                .on_disabled_hover_text(button.disabled_hover)
                .clicked();
            match index {
                0 => clicks.play |= clicked,
                1 => clicks.run |= clicked,
                _ => clicks.stop |= clicked,
            }
        }
        self.pinned_player_switch(ui);
    }

    /// While two or more players play, one button per player before Play:
    /// whose game the Scene shows and the keys and mouse control, a click
    /// away on every tab (the first-game rewalk, 2026-12-31: switching took
    /// the Test tab's Viewing list, which also has the server).
    fn pinned_player_switch(&mut self, ui: &mut egui::Ui) {
        let Some(play) = &mut self.play else {
            return;
        };
        if play.running() || play.clients() < 2 {
            return;
        }
        let shown = play.view();
        ui.add_space(6.0);
        // Drawn right to left, so the last player first.
        for (view, name) in play.views().into_iter().rev() {
            if view == crate::play::multi::PlayView::Server {
                continue;
            }
            let button = ui
                .selectable_label(view == shown, &name)
                .tip(tr_args("See and control {name}'s game", &[("name", &name)]));
            if button.clicked() {
                play.set_view(view);
            }
        }
    }

    /// The caret after the pinned Play: the Play menu (viewport, window,
    /// fullscreen or windowed fullscreen).
    fn pinned_play_window(&mut self, ui: &mut egui::Ui, clicks: &mut RibbonClicks) {
        let palette = theme::palette(ui.ctx());
        let mode = self.shown_play_window();
        let enabled = self.project.is_some();
        let (rect, button) = ui.allocate_exact_size(
            egui::vec2(16.0, 26.0),
            if enabled {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        // Named for screen readers (and the palette test) by what it opens.
        button.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, tr("Play In"))
        });
        if ui.is_rect_visible(rect) {
            let hover = theme::ease(
                ui.ctx(),
                button.id.with("hover"),
                button.hovered() && enabled,
            );
            ui.painter().rect_filled(
                rect,
                theme::radius::CONTROL,
                palette.control_hover.gamma_multiply(hover),
            );
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                icons::CARET_DOWN,
                egui::FontId::proportional(theme::size::ICON_SMALL),
                if enabled {
                    theme::mix(palette.text_weak, palette.text_strong, hover)
                } else {
                    palette.text_muted
                },
            );
        }
        let button = button.tip(if enabled {
            format!("Play in: {}. {}", mode.label(), mode.hint())
        } else {
            "Open a project first.".to_owned()
        });
        egui::Popup::menu(&button).show(|ui| {
            if let Some(mode) = self.play_window_menu(ui) {
                clicks.play_in = Some(mode);
            }
        });
    }

    /// Where Play shows the game: this Play's place while it plays, else
    /// the Play menu's choice.
    pub(in crate::app) fn shown_play_window(&self) -> crate::play::window::PlayWindow {
        if self.in_headset() || (self.playing() && self.headset_waited_for()) {
            crate::play::window::PlayWindow::Headset
        } else if self.playing() {
            self.game_window
                .as_ref()
                .map_or(crate::play::window::PlayWindow::Viewport, |window| {
                    window.mode
                })
        } else {
            self.play_window
        }
    }

    /// Play (Pause or Continue while the game runs), Run and Stop, as the
    /// pinned buttons and the Game group show them.
    fn play_buttons(&self, ctx: &egui::Context) -> [PlayButton; 3] {
        let palette = theme::palette(ctx);
        let playing = self.playing();
        let paused = self.paused();
        let can_play = self.project.is_some();
        // Paused (at a breakpoint or between frames), Play is Continue; while the
        // game runs, it's Pause (roadmap G6).
        let pausing = self.pausing();
        let (icon, label, hover) = if paused {
            (
                filled_icons::PLAY,
                "Continue",
                "Continue the game from where it paused",
            )
        } else if pausing {
            (
                filled_icons::PAUSE,
                "Pausing…",
                "Play pauses at the next line a script runs",
            )
        } else if playing {
            (
                filled_icons::PAUSE,
                "Pause",
                "Pause at the next line a script runs, to see its variables and step",
            )
        } else {
            (filled_icons::PLAY, "Play", "Save, then run the game here")
        };
        let shortcut = |action: crate::shortcuts::Action| action.menu_text(ctx);
        let open_first = "Open a project first.";
        [
            PlayButton {
                icon,
                label,
                hover: format!("{hover} ({})", shortcut(crate::shortcuts::Action::Play)),
                color: if playing && !paused {
                    palette.warning
                } else {
                    palette.success
                },
                enabled: (playing && !pausing || paused || !playing) && can_play,
                disabled_hover: if pausing {
                    "Waiting for a script to run a line."
                } else {
                    open_first
                },
            },
            PlayButton {
                icon: filled_icons::PERSON_SIMPLE_RUN,
                label: "Run",
                hover: format!(
                    "Save, then run the game with no player: Scripts and physics run, no \
                     character spawns, and the fly camera stays ({})",
                    shortcut(crate::shortcuts::Action::Run)
                ),
                color: palette.success,
                enabled: !playing && can_play,
                disabled_hover: if playing {
                    "The game is playing."
                } else {
                    open_first
                },
            },
            PlayButton {
                icon: filled_icons::STOP,
                label: "Stop",
                hover: format!(
                    "Stop the game and go back to editing ({})",
                    shortcut(crate::shortcuts::Action::Stop)
                ),
                color: palette.error,
                enabled: playing,
                disabled_hover: "The game isn't playing.",
            },
        ]
    }

    /// The ribbon's groups in a row: centred unless Settings > Appearance >
    /// Ribbon is Left, scrolling sideways when they don't fit, with Show
    /// Scene before the scene tools while no Scene View shows. The tab
    /// editor's preview draws a tab with this too; `salt` keeps the widths
    /// it remembers apart from the real ribbon's.
    pub(in crate::app) fn ribbon_row(
        &mut self,
        ui: &mut egui::Ui,
        groups: &[RibbonGroup],
        clicks: &mut RibbonClicks,
        salt: &str,
    ) {
        let scene = self.scene_shown(ui.ctx());
        // Centred, the groups start half the room they leave from the
        // left: their width is known from the last frame this tab
        // was drawn (the first frame of a tab is drawn again).
        let centered = self.appearance.ribbon == theme::RibbonAlign::Centered;
        let room = ui.available_width();
        let width_id = egui::Id::new(("ribbon width", salt, format!("{groups:?}"), scene));
        egui::ScrollArea::horizontal()
            .id_salt(("ribbon row", salt))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if centered {
                        match ui.data(|d| d.get_temp::<f32>(width_id)) {
                            Some(width) => ui.add_space(((room - width) / 2.0).max(0.0).floor()),
                            None => ui.ctx().request_discard("ribbon width"),
                        }
                    }
                    let start = ui.cursor().left();
                    let fits = fitted(ui, groups, salt, scene, room);
                    // Show Scene goes before the first greyed-out group,
                    // where it's seen however narrow the window is.
                    let mut offered = scene;
                    for (index, &group) in groups.iter().enumerate() {
                        // Each group's width counts the separator before it.
                        let group_start = ui.cursor().left();
                        if index > 0 {
                            ui.add(egui::Separator::default().vertical().spacing(6.0));
                        }
                        let fit = fits[index];
                        if fit == Fit::Folded {
                            self.folded_group(ui, group, clicks, scene);
                            let width = ui.min_rect().right() - group_start;
                            let id = group_width_id(salt, group, scene, fit);
                            ui.data_mut(|d| d.insert_temp(id, width));
                            continue;
                        }
                        if !offered && group.needs_scene() {
                            offered = true;
                            let show = ui
                                .add(RibbonButton::new(icons::CUBE_FOCUS, tr("Show Scene")))
                                .tip(tr("Show the Scene View, to use its tools"));
                            if show.clicked() {
                                self.layout.open(Pane::Scene);
                                ui.ctx().request_repaint();
                            }
                            ui.add(egui::Separator::default().vertical().spacing(6.0));
                        }
                        if scene || !group.needs_scene() {
                            self.ribbon_group(ui, group, clicks);
                        } else {
                            // Acting on a scene that isn't shown would
                            // change the world out of sight.
                            ui.add_enabled_ui(false, |ui| {
                                self.ribbon_group(ui, group, clicks);
                            })
                            .response
                            .on_disabled_hover_text(SCENE_HIDDEN);
                        }
                        if fit == Fit::Full {
                            let group_width = ui.min_rect().right() - group_start;
                            let id = group_width_id(salt, group, scene, fit);
                            ui.data_mut(|d| d.insert_temp(id, group_width));
                        }
                    }
                    let width = ui.min_rect().right() - start;
                    let known = ui.data(|d| d.get_temp::<f32>(width_id));
                    if known.is_none_or(|known| (known - width).abs() > 0.5) {
                        ui.data_mut(|d| d.insert_temp(width_id, width));
                        if known.is_some() {
                            ui.ctx().request_repaint();
                        }
                    }
                });
            });
    }

    /// A group with no room on the ribbon: one button with the group's
    /// name, opening its buttons in a menu under it.
    fn folded_group(
        &mut self,
        ui: &mut egui::Ui,
        group: RibbonGroup,
        clicks: &mut RibbonClicks,
        scene: bool,
    ) {
        let mut button = RibbonButton::new(icons::SQUARES_FOUR, group.label()).dropdown();
        if let Some(picture) = ribbon_pictures::group_picture(group) {
            button = button.picture(picture);
        }
        let response = ui.add(button).tip(tr(
            "More tools: the window is too narrow to show this group's buttons.",
        ));
        egui::Popup::menu(&response).show(|ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                if scene || !group.needs_scene() {
                    self.ribbon_group(ui, group, clicks);
                } else {
                    ui.add_enabled_ui(false, |ui| self.ribbon_group(ui, group, clicks))
                        .response
                        .on_disabled_hover_text(SCENE_HIDDEN);
                }
            });
        });
    }

    /// The custom tab editor (`ribbon_tabs.rs`), with its preview drawn by
    /// [`ribbon_row`](Self::ribbon_row), the ribbon's own code. The
    /// preview's buttons are covered, and anything they'd do waits in a
    /// `RibbonClicks` that's dropped.
    pub(in crate::app) fn ribbon_tab_editor(&mut self, ctx: &egui::Context) {
        if !self.ribbon_tabs.is_editing() {
            return;
        }
        // Taken out while it's drawn, so the preview can borrow the app.
        let mut tabs = std::mem::take(&mut self.ribbon_tabs);
        tabs.editor_window(ctx, &mut |ui, groups| {
            let mut ignored = RibbonClicks::default();
            self.ribbon_row(ui, groups, &mut ignored, "tab preview");
        });
        self.ribbon_tabs = tabs;
    }

    /// The ribbon buttons for `tools`. Clicking one picks it.
    /// Build ▸ Pivot (and the Tools group of custom tabs): Edit Pivot and
    /// Reset Pivot.
    fn pivot_buttons(&mut self, ui: &mut egui::Ui, playing: bool) {
        let has_target =
            crate::viewport::pivot_target(&self.world, &self.selection, self.selected).is_some();
        let edit = RibbonButton::new(icons::CROSSHAIR_SIMPLE, tr("Edit Pivot"))
            .picture(ribbon_pictures::draw_edit_pivot)
            .selected(self.edit_pivot);
        if ui
            .add_enabled(!playing, edit)
            .tip(tr(
                "Move or turn the selected Part's or Model's pivot point without moving \
                 the object, so Move and Rotate act around that point and angle.",
            ))
            .on_disabled_hover_text(tr("Press Stop to edit."))
            .clicked()
        {
            self.edit_pivot = !self.edit_pivot;
        }
        let reset = RibbonButton::new(icons::ARROW_COUNTER_CLOCKWISE, tr("Reset Pivot"))
            .picture(ribbon_pictures::draw_reset_pivot);
        if ui
            .add_enabled(!playing && has_target, reset)
            .tip(tr("Put the selected object's pivot back at its center."))
            .on_disabled_hover_text(if playing {
                "Press Stop to edit."
            } else {
                "Select a Part or Model first."
            })
            .clicked()
        {
            self.reset_pivot();
        }
    }

    /// The snapping switches and steps: the Snapping group of custom tabs,
    /// and the popup of the Snap button on the Scene View's bar. With
    /// `with_groups`, Collision Groups… too (otherwise it's on Test ▸
    /// Check); true when that was clicked.
    pub(in crate::app) fn snapping_grid(&mut self, ui: &mut egui::Ui, with_groups: bool) -> bool {
        let snap = &mut self.snap;
        let mut open_groups = false;
        egui::Grid::new("snapping")
            .num_columns(4)
            // Columns well apart, so each box goes with its name.
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                ribbon::picture_switch(ui, &mut snap.move_on, tr("Move"), |painter, rect| {
                    ribbon_pictures::draw_snap(painter, rect, SnapPicture::Move)
                })
                .tip(tr("Move and scale in steps of this length."));
                // Typed math such as 0.25*2 (`number_math`).
                let current = f64::from(snap.move_step);
                let drag = egui::DragValue::new(&mut snap.move_step)
                    .range(Snap::MIN_MOVE_STEP..=1000.0)
                    .speed(0.05)
                    .max_decimals(3)
                    .suffix(axcenity_editor_kit::lengths::box_suffix());
                axcenity_editor_kit::number_math::add_length_enabled(
                    ui,
                    snap.move_on,
                    drag,
                    current,
                );
                ribbon::picture_switch(ui, &mut snap.surfaces, tr("Surfaces"), |painter, rect| {
                    ribbon_pictures::draw_snap(painter, rect, SnapPicture::Surfaces)
                })
                .tip(tr(
                    "Moved and resized parts snap flush against, or in line with, the \
                 faces of parts near them.",
                ));
                ribbon::picture_switch(ui, &mut snap.points, tr("Snap Points"), |painter, rect| {
                    ribbon_pictures::draw_snap(painter, rect, SnapPicture::Points)
                })
                .tip(tr(
                    "Show markers on the parts around a move, and click its corners, \
                 edge and face middles and Attachments to theirs.",
                ));
                ribbon::picture_switch(ui, &mut snap.join, tr("Join Surfaces"), |painter, rect| {
                    ribbon_pictures::draw_snap(painter, rect, SnapPicture::Join)
                })
                .tip(tr(
                    "When you let go of a part you moved, weld it to the parts it's \
                 touching, so they move as one in the game.",
                ));
                ui.end_row();
                ribbon::picture_switch(ui, &mut snap.rotate_on, tr("Rotate"), |painter, rect| {
                    ribbon_pictures::draw_snap(painter, rect, SnapPicture::Rotate)
                })
                .tip(tr("Rotate in steps of this many degrees."));
                // Typed math such as 90/4 (`number_math`).
                let current = f64::from(snap.rotate_step);
                let drag = egui::DragValue::new(&mut snap.rotate_step)
                    .range(Snap::MIN_ROTATE_STEP..=180.0)
                    .speed(0.5)
                    .max_decimals(2)
                    .suffix("°");
                axcenity_editor_kit::number_math::add_enabled(ui, snap.rotate_on, drag, current);
                ribbon::picture_switch(ui, &mut snap.edges, tr("Edges"), |painter, rect| {
                    ribbon_pictures::draw_snap(painter, rect, SnapPicture::Edges)
                })
                .tip(tr(
                    "Moved parts line their edges and middles up with the parts \
                 beside them, shown with pink lines. Hold Ctrl while moving to \
                 place freely.",
                ));
                ribbon::picture_switch(
                    ui,
                    &mut snap.collisions,
                    tr("Collisions"),
                    |painter, rect| {
                        ribbon_pictures::draw_snap(painter, rect, SnapPicture::Collisions)
                    },
                )
                .tip(tr(
                    "Moved, resized and turned parts stop at solid parts (CanCollide) \
                 instead of going into them.",
                ));
                if with_groups {
                    open_groups =
                        ribbon::picture_button(ui, tr("Collision Groups…"), |painter, rect| {
                            ribbon_pictures::draw_snap(painter, rect, SnapPicture::Groups)
                        })
                        .tip(tr(
                            "Name collision groups and choose which of them collide: parts \
                     in groups that don't pass through each other.",
                        ))
                        .clicked();
                }
                ui.end_row();
            });
        open_groups
    }

    pub(super) fn tool_buttons(&mut self, ui: &mut egui::Ui, tools: &[Tool]) {
        for tool in tools {
            // Lighting is a menu of lights to place, not a panel.
            if *tool == Tool::Lighting {
                self.lighting_menu(ui, |_| {});
                continue;
            }
            let key = tool.key();
            let hover = match key {
                Some(key) if *tool == Tool::Select => format!("Select tool ({})", key.name()),
                Some(key) => format!(
                    "{} tool ({}). Click again to go back to Select.",
                    tool.label(),
                    key.name()
                ),
                None => format!("{} tool", tool.label()),
            };
            let tool_picked = *tool;
            let mut button = RibbonButton::new(theme::tool_icon(*tool), tool.label())
                .selected(self.tool_lit(*tool));
            if Tool::TRANSFORM.contains(tool) {
                button = button.picture(move |painter, rect| {
                    ribbon_pictures::draw_tool(painter, rect, tool_picked)
                });
            }
            if Tool::BUILD.contains(tool) {
                button = button.picture(move |painter, rect| {
                    ribbon_pictures::draw_part_tool(painter, rect, tool_picked)
                });
            }
            if ui.add(button).tip(hover).clicked() {
                self.toggle_tool(*tool);
            }
        }
    }

    /// Build ▸ Anchor: one click anchors the selected parts, or lets them
    /// go when they're all anchored already (M does the same). It shows lit
    /// while the selection is anchored. Properties' Anchored box sets one.
    fn anchor_button(&mut self, ui: &mut egui::Ui, playing: bool) {
        let parts = self.tool_parts();
        let anchored = !parts.is_empty() && self.all_anchored(&parts);
        let key = shortcuts::Action::Anchor.menu_text(ui.ctx());
        let button = RibbonButton::new(icons::ANCHOR, tr("Anchor"))
            .picture(|p, r| ribbon_pictures::draw_build(p, r, BuildPicture::Anchor))
            .switch()
            .selected(anchored);
        let hover = if anchored {
            tr_args(
                "Let the selected parts go ({key}): unanchored parts fall and collide.",
                &[("key", &key)],
            )
        } else {
            tr_args(
                "Anchor the selected parts ({key}): anchored parts stay where they are.",
                &[("key", &key)],
            )
        };
        if ui
            .add_enabled(!playing && !parts.is_empty(), button)
            .tip(hover)
            .on_disabled_hover_text(if playing {
                tr("Press Stop to edit.")
            } else {
                tr("Select the parts to anchor.")
            })
            .clicked()
        {
            self.toggle_anchored();
        }
    }

    /// Whether a Scene View showed last frame (docked, split or in its own
    /// window). The ribbon's scene tools and their keys need one.
    pub(in crate::app) fn scene_shown(&self, ctx: &egui::Context) -> bool {
        self.scene_drawn_pass
            .is_some_and(|frame| frame + 1 >= theme::frame_number(ctx))
    }

    /// Picks `tool`, or, if it's already picked, goes back to Select: a
    /// tool's button (or key) turns it off again, as well as on.
    pub(in crate::app) fn toggle_tool(&mut self, tool: Tool) {
        self.tool = if self.tool == tool {
            Tool::Select
        } else {
            tool
        };
        if !matches!(
            self.tool,
            Tool::Select | Tool::Move | Tool::Rotate | Tool::Transform
        ) {
            self.edit_pivot = false;
        }
    }

    /// Draws one of the ribbon's groups. Buttons that act on the whole app
    /// are noted in `clicks`, and the toolbar acts on them once it's drawn.
    pub(in crate::app) fn ribbon_group(
        &mut self,
        ui: &mut egui::Ui,
        group: RibbonGroup,
        clicks: &mut RibbonClicks,
    ) {
        let playing = self.playing();
        let can_play = self.project.is_some();
        match group {
            RibbonGroup::Game => ribbon::group_tinted(ui, tr("Game"), Some(group.hue()), |ui| {
                let [play, run, stop] = self.play_buttons(ui.ctx());
                let add = |ui: &mut egui::Ui, button: &PlayButton| {
                    let ribbon_button = RibbonButton::new(button.icon, button.label)
                        .family(theme::filled())
                        .color(button.color);
                    ui.add_enabled(button.enabled, ribbon_button)
                        .tip(&button.hover)
                        .on_disabled_hover_text(button.disabled_hover)
                        .clicked()
                };
                clicks.play = add(ui, &play);
                // Where Play shows the game: the viewport, a window,
                // fullscreen or windowed fullscreen (remembered).
                let mode = self.shown_play_window();
                let button = ui
                    .add_enabled(
                        can_play,
                        RibbonButton::new(mode.icon(), mode.short_label()).dropdown(),
                    )
                    .tip(format!(
                        "Where Play shows the game: {}. {}",
                        mode.label(),
                        mode.hint()
                    ))
                    .on_disabled_hover_text(tr("Open a project first."));
                egui::Popup::menu(&button).show(|ui| {
                    if let Some(mode) = self.play_window_menu(ui) {
                        clicks.play_in = Some(mode);
                    }
                });
                clicks.run = add(ui, &run);
                clicks.stop = add(ui, &stop);
            }),
            RibbonGroup::Clients => {
                ribbon::group_tinted(ui, tr("Clients"), Some(group.hue()), |ui| {
                    self.play_settings_controls(ui, playing);
                })
            }
            RibbonGroup::Check => ribbon::group_tinted(ui, tr("Check"), Some(group.hue()), |ui| {
                let button = RibbonButton::new(icons::MAGNIFYING_GLASS, tr("Check Assets"))
                    .picture(|p, r| ribbon_pictures::draw_code(p, r, CodePicture::CheckAssets));
                clicks.check_assets = ui
                    .add_enabled(can_play, button)
                    .tip(tr(
                        "Scan the open project for missing files, invalid references, \
                         import failures, and broken dependencies.",
                    ))
                    .on_disabled_hover_text(tr("Open a project first."))
                    .clicked();
                // Moved here from Snapping (2026-12-29): which parts collide
                // is checked by playing, not a way to place them.
                let groups =
                    ribbon::picture_button(ui, tr("Collision Groups…"), |painter, rect| {
                        ribbon_pictures::draw_snap(painter, rect, SnapPicture::Groups)
                    })
                    .tip(tr(
                        "Name collision groups and choose which of them collide: parts \
                     in groups that don't pass through each other.",
                    ));
                if groups.clicked() {
                    self.collision_groups.open = true;
                }
                for (pane, hint) in [
                    (
                        Pane::Profiler,
                        "Show or hide the Profiler panel: frame time, GPU cost and memory during Play.",
                    ),
                    (
                        Pane::PerformanceAdvisor,
                        "Show or hide the Performance Advisor: what makes the game slow, with \
                         the evidence and fixes to preview and undo.",
                    ),
                    (
                        Pane::Mixer,
                        "Show or hide the Mixer panel: SoundGroups with live levels, mute and solo.",
                    ),
                    (
                        Pane::Tests,
                        "Show or hide the Tests panel: run the project's Luau game tests.",
                    ),
                    (
                        Pane::LodInspector,
                        "Show or hide the LOD Inspector for the selected MeshPart.",
                    ),
                ] {
                    let btn = RibbonButton::new(pane.icon(), pane.label())
                        .picture_if(pane_picture(pane))
                        .switch()
                        .selected(self.layout.is_open(pane));
                    if ui.add(btn).tip(hint).clicked() {
                        self.layout.toggle(pane);
                    }
                }
            }),
            RibbonGroup::Plugins => self.plugin_ribbon_groups(ui),
            RibbonGroup::Tools => ribbon::group_tinted(ui, tr("Tools"), Some(group.hue()), |ui| {
                self.tool_buttons(ui, &Tool::TRANSFORM);
                self.pivot_buttons(ui, playing);
            }),
            RibbonGroup::Pivot => ribbon::group_tinted(ui, tr("Pivot"), Some(group.hue()), |ui| {
                self.pivot_buttons(ui, playing);
            }),
            RibbonGroup::Build => {
                ribbon::group_tinted(ui, group.label(), Some(group.hue()), |ui| {
                    self.tool_buttons(ui, &[Tool::Paint, Tool::Material]);
                    self.anchor_button(ui, playing);
                    // Lights are World ▸ Lights & Sky's Lights menu.
                    self.tool_buttons(ui, &[Tool::Angular]);
                    let editor = RibbonButton::new(Pane::Material.icon(), tr("Material Editor"))
                        .picture(|p, r| {
                            ribbon_pictures::draw_build(p, r, BuildPicture::MaterialEditor)
                        })
                        .switch()
                        .selected(self.layout.is_open(Pane::Material));
                    if ui
                    .add(editor)
                    .tip(tr(
                        "Show or hide the Material editor: make and change .material.json files, \
                         their maps and how they shade.",
                    ))
                    .clicked()
                {
                    self.layout.toggle(Pane::Material);
                }
                    let drop = RibbonButton::new(icons::ARROW_LINE_DOWN, tr("Physics Drop"))
                        .picture(|p, r| {
                            ribbon_pictures::draw_build(p, r, BuildPicture::PhysicsDrop)
                        })
                        .selected(self.physics_drop.active());
                    if ui
                        .add_enabled(self.can_physics_drop(), drop)
                        .tip(tr(
                            "Drop the selected parts with physics: they fall, tumble and settle on \
                         what's below, without pressing Play. Then Apply keeps where they \
                         landed, or Discard puts them back.",
                        ))
                        .on_disabled_hover_text(if playing {
                            tr("Press Stop to edit.")
                        } else {
                            tr("Select parts or a Model to drop.")
                        })
                        .clicked()
                    {
                        self.start_physics_drop();
                    }
                    let paint = RibbonButton::new(icons::PAINT_ROLLER, tr("Paint Surfaces"))
                        .picture(|p, r| {
                            ribbon_pictures::draw_build(p, r, BuildPicture::PaintSurfaces)
                        })
                        .selected(self.surface_brush.painting);
                    if ui
                        .add_enabled(!playing && !self.surface_brush_parts().is_empty(), paint)
                        .tip(tr(
                            "Paint other materials (brick, plaster, moss...) onto the selected parts \
                             with a brush, blended over their own look. Its layers and settings are \
                             in Properties.",
                        ))
                        .on_disabled_hover_text(if playing {
                            tr("Press Stop to edit.")
                        } else {
                            tr("Select a part to paint first.")
                        })
                        .clicked()
                    {
                        self.toggle_surface_brush();
                    }
                })
            }
            RibbonGroup::Snapping => {
                ribbon::group_tinted(ui, tr("Snapping"), Some(group.hue()), |ui| {
                    if self.snapping_grid(ui, true) {
                        self.collision_groups.open = true;
                    }
                })
            }
            RibbonGroup::Parts => ribbon::group_tinted(ui, tr("Parts"), Some(group.hue()), |ui| {
                for what in Insertable::PARTS {
                    let mut button = RibbonButton::new(theme::insert_icon(what), what.label());
                    if let Insertable::Part(shape) = what {
                        button = button.picture(move |painter, rect| {
                            ribbon_pictures::draw_part(painter, rect, shape)
                        });
                    }
                    if ui
                        .add_enabled(!playing, button)
                        .tip(insert_hint(what))
                        .on_disabled_hover_text(tr("Press Stop to edit."))
                        .clicked()
                    {
                        clicks.insert = Some(what);
                    }
                }
            }),
            RibbonGroup::Effects => {
                ribbon::group_tinted(ui, tr("Effects"), Some(group.hue()), |ui| {
                    insert_menu(
                        ui,
                        (
                            icons::SPEAKER_HIGH,
                            tr_key("Sound"),
                            ribbon_pictures::draw_sound,
                        ),
                        tr("Insert a Sound, a SoundGroup or a Reverb Zone."),
                        &[&Insertable::AUDIO],
                        playing,
                        &mut clicks.insert,
                    );
                    self.particles_menu(ui, playing, &mut clicks.insert);
                    self.decals_menu(ui, playing, &mut clicks.insert);
                    insert_menu(
                        ui,
                        (
                            icons::APERTURE,
                            tr_key("Post FX"),
                            ribbon_pictures::draw_post_fx,
                        ),
                        tr(
                            "Insert a lens effect over the whole picture, a Graphics Volume that \
                     changes the look inside it, or a Weather Volume that keeps rain and snow \
                     out of a room.",
                        ),
                        &[&Insertable::LENS, &Insertable::VOLUMES],
                        playing,
                        &mut clicks.insert,
                    );
                    let effect = RibbonButton::new(Pane::Effect.icon(), Pane::Effect.label())
                        .picture(ribbon_pictures::draw_effect)
                        .switch()
                        .selected(self.layout.is_open(Pane::Effect));
                    if ui
                        .add(effect)
                        .tip(tr(
                            "Show or hide the Effect editor for the selected particle effect.",
                        ))
                        .clicked()
                    {
                        self.layout.toggle(Pane::Effect);
                    }
                })
            }
            RibbonGroup::Lights => {
                ribbon::group_tinted(ui, tr("Lights & Sky"), Some(group.hue()), |ui| {
                    // Placing lights and inserting probes, one menu.
                    let insert = &mut clicks.insert;
                    let bake = &mut clicks.bake_probes;
                    let fill = &mut clicks.fill_probes;
                    self.lighting_menu(ui, |ui| {
                        ui.separator();
                        ui.weak(tr("Light probes:"));
                        insert_items(ui, &[&Insertable::PROBES], insert);
                        if ui
                            .button(theme::menu_item(
                                ui.ctx(),
                                icons::CAMERA_ROTATE,
                                tr("Bake Probes"),
                            ))
                            .tip(tr(
                                "Bake every LightProbeVolume and ReflectionProbe: the light around \
                             each probe is saved in assets/probes. Bake again after changing \
                             the world: an out-of-date volume has a warning in the Explorer.",
                            ))
                            .clicked()
                        {
                            *bake = true;
                        }
                        if ui
                            .button(theme::menu_item(
                                ui.ctx(),
                                icons::GRID_FOUR,
                                tr("Fill with Probes"),
                            ))
                            .tip(tr(
                                "Put a LightProbeVolume around the selected parts or model, with \
                             its probes spaced to fit 512. Probes inside solid parts are left \
                             out of the bake. Then Bake Probes.",
                            ))
                            .clicked()
                        {
                            *fill = true;
                        }
                    });
                    insert_menu(
                        ui,
                        (icons::CLOUD_SUN, tr_key("Sky"), ribbon_pictures::draw_sky),
                        tr("Insert an Atmosphere, Clouds, Weather, outlines or color correction."),
                        &[&Insertable::SKY],
                        playing,
                        &mut clicks.insert,
                    );
                })
            }
            RibbonGroup::Gameplay => {
                ribbon::group_tinted(ui, tr("Gameplay"), Some(group.hue()), |ui| {
                    insert_menu(
                        ui,
                        (
                            icons::PERSON_SIMPLE,
                            tr_key("Character"),
                            ribbon_pictures::draw_character,
                        ),
                        tr(
                            "Insert a ready character, or the pieces of one: an Avatar, a controller, \
                     Health, Tools and an Inventory, or an agent that walks it.",
                        ),
                        &[
                            &Insertable::HUMANOIDS,
                            &Insertable::CHARACTERS,
                            &Insertable::HEALTH,
                            &Insertable::TOOLS,
                            &Insertable::AGENTS,
                        ],
                        playing,
                        &mut clicks.insert,
                    );
                    insert_menu(
                        ui,
                        (
                            icons::HAND_POINTING,
                            tr_key("Interact"),
                            ribbon_pictures::draw_interact,
                        ),
                        tr("Insert a Prompt, a Click Detector, a Seat, or a Coin to collect."),
                        &[
                            &Insertable::INTERACTION,
                            &Insertable::SEATS,
                            &Insertable::COLLECTING,
                        ],
                        playing,
                        &mut clicks.insert,
                    );
                    insert_menu(
                        ui,
                        (icons::FLAG, tr_key("Spawn"), ribbon_pictures::draw_spawn),
                        tr("Insert a SpawnPoint, a Team, a Checkpoint or a Camera viewpoint."),
                        &[
                            &Insertable::SPAWNING,
                            &Insertable::CHECKPOINTS,
                            &Insertable::CAMERAS,
                        ],
                        playing,
                        &mut clicks.insert,
                    );
                })
            }
            RibbonGroup::Solid => {
                ribbon::group_tinted(ui, tr("Combine"), Some(group.hue()), |ui| {
                    use crate::app::solid::SolidAction;
                    let parts = self.solid_parts();
                    for action in SolidAction::COMBINE {
                        let usable = action.usable(&self.world, &parts);
                        let button = RibbonButton::new(action.icon(), action.label()).picture(
                            move |p, r| ribbon_pictures::draw_build(p, r, solid_picture(action)),
                        );
                        if ui
                            .add_enabled(!playing && usable, button)
                            .tip(action.hover())
                            .on_disabled_hover_text(if playing {
                                "Press Stop to edit."
                            } else {
                                action.needs()
                            })
                            .clicked()
                        {
                            clicks.solid = Some(action);
                        }
                    }
                })
            }
            RibbonGroup::Sketch => {
                ribbon::group_tinted(ui, tr("Sketch"), Some(group.hue()), |ui| {
                    let placing = self.viewport.sketch.placing;
                    let button = RibbonButton::new(icons::PENCIL_RULER, tr("New Sketch"))
                        .picture(|p, r| ribbon_pictures::draw_build(p, r, BuildPicture::NewSketch))
                        .selected(placing || self.sketch_editing().is_some());
                    clicks.new_sketch = ui
                        .add_enabled(!playing, button)
                        .tip(tr(
                            "Sketch on a part's face or the ground: click where, then draw lines, \
                         Bezier curves, rectangles, circles, polygons and slots. Closed shapes \
                         rise into a solid you can push and taper; a shape inside another is a \
                         hole. Everything stays editable until you Bake it.",
                        ))
                        .on_disabled_hover_text(tr("Press Stop to edit."))
                        .clicked();
                    let button = RibbonButton::new(icons::ARROW_FAT_LINES_UP, tr("Pull"))
                        .picture(|p, r| ribbon_pictures::draw_build(p, r, BuildPicture::Pull))
                        .selected(self.pull_tool.is_some());
                    clicks.pull = ui
                        .add_enabled(!playing, button)
                        .tip(tr(
                            "Pull a flat face out or push it in: a part's side, the top or a \
                         side of a sketch solid, or a flat sketch shape. Drag it, or click it \
                         and click again where it should go; type a distance and press Enter \
                         for an exact one. Ctrl makes a new solid from the face instead. A \
                         shape drawn on a part, pushed in, cuts into it.",
                        ))
                        .on_disabled_hover_text(tr("Press Stop to edit."))
                        .clicked();
                    use crate::viewport::sketch::SketchTool;
                    let drawing = &self.viewport.sketch;
                    for (tool, icon, label, tip) in [
                        (
                            SketchTool::Line,
                            icons::LINE_SEGMENTS,
                            tr("Line"),
                            tr(
                                "Draw a shape point by point on any face or the ground. Click \
                             the first point again, double-click or press Enter to close it.",
                            ),
                        ),
                        (
                            SketchTool::Rectangle,
                            icons::RECTANGLE,
                            tr("Rectangle"),
                            tr(
                                "Draw a rectangle on any face or the ground, corner to corner. \
                             Type 3,4 and press Enter for an exact size.",
                            ),
                        ),
                        (
                            SketchTool::Circle,
                            icons::CIRCLE,
                            tr("Circle"),
                            tr(
                                "Draw a circle on any face or the ground, from the middle out. \
                             Type a radius and press Enter for an exact one.",
                            ),
                        ),
                        (
                            SketchTool::Arc,
                            icons::RAINBOW,
                            tr("Arc"),
                            tr(
                                "Draw an arch on any face or the ground: from one end to the \
                             other, then click how far it bulges.",
                            ),
                        ),
                    ] {
                        let on = drawing.anywhere && drawing.tool == tool;
                        let button = RibbonButton::new(icon, label)
                            .picture(move |p, r| {
                                ribbon_pictures::draw_build(p, r, sketch_picture(tool))
                            })
                            .selected(on);
                        if ui
                            .add_enabled(!playing, button)
                            .tip(tip)
                            .on_disabled_hover_text(tr("Press Stop to edit."))
                            .clicked()
                        {
                            clicks.draw = Some(tool);
                        }
                    }
                    let offsetting = self.face_tool.as_ref().is_some_and(|tool| {
                        tool.kind == crate::viewport::face_tool::FaceToolKind::Offset
                    });
                    let button = RibbonButton::new(icons::FRAME_CORNERS, tr("Offset"))
                        .picture(|p, r| ribbon_pictures::draw_build(p, r, BuildPicture::Offset))
                        .selected(offsetting);
                    clicks.offset = ui
                        .add_enabled(!playing, button)
                        .tip(tr(
                            "Draw a face's outline moved in or out by the same distance all \
                             round: a frame round a window, a border on a floor. Drag on the \
                             face, or type a distance and press Enter.",
                        ))
                        .on_disabled_hover_text(tr("Press Stop to edit."))
                        .clicked();
                    let has_selection = !self.selection_roots().is_empty();
                    let flip = ui
                        .add_enabled(
                            !playing && has_selection,
                            RibbonButton::new(icons::FLIP_HORIZONTAL, tr("Flip"))
                                .picture(|p, r| {
                                    ribbon_pictures::draw_build(p, r, BuildPicture::Flip)
                                })
                                .dropdown(),
                        )
                        .tip(tr(
                            "Mirror the selected parts left to right, upside down or front to \
                             back, about the middle of the selection.",
                        ))
                        .on_disabled_hover_text(if playing {
                            tr("Press Stop to edit.")
                        } else {
                            tr("Select the parts or models to flip first.")
                        });
                    egui::Popup::menu(&flip).show(|ui| {
                        for axis in super::super::flip::FlipAxis::ALL {
                            if ui.button(tr(axis.label())).clicked() {
                                clicks.flip = Some(axis);
                            }
                        }
                    });
                    use crate::viewport::guide_tool::GuideToolKind;
                    let guides = ui
                        .add_enabled(
                            !playing,
                            RibbonButton::new(icons::LINE_SEGMENT, tr("Guides"))
                                .picture(|p, r| {
                                    ribbon_pictures::draw_build(p, r, BuildPicture::Guides)
                                })
                                .selected(self.guide_tool.is_some())
                                .dropdown(),
                        )
                        .tip(tr(
                            "Guide lines and points to draw and place against: along an edge, \
                             a set distance from it, or at an angle. Drawing snaps to them.",
                        ))
                        .on_disabled_hover_text(tr("Press Stop to edit."));
                    egui::Popup::menu(&guides).show(|ui| {
                        let guide = ui
                            .selectable_label(
                                self.guide_tool == Some(GuideToolKind::Line),
                                tr("Guide"),
                            )
                            .tip(tr(
                                "Drag from an edge for a guide line along it, or from a corner \
                                 for a guide point. Type a distance and press Enter for an exact \
                                 one.",
                            ));
                        if guide.clicked() {
                            clicks.guide = Some(GuideToolKind::Line);
                        }
                        let angle = ui
                            .selectable_label(
                                self.guide_tool == Some(GuideToolKind::Angle),
                                tr("Angle Guide"),
                            )
                            .tip(tr(
                                "Click a corner, then click again to set the angle from its edge, \
                                 or type degrees and press Enter.",
                            ));
                        if angle.clicked() {
                            clicks.guide = Some(GuideToolKind::Angle);
                        }
                        ui.separator();
                        if ui
                            .button(tr("Delete All Guides"))
                            .tip(tr(
                                "Take every guide line and point away, as one undo step.",
                            ))
                            .clicked()
                        {
                            clicks.delete_guides = true;
                        }
                    });
                })
            }
            RibbonGroup::Measure => {
                ribbon::group_tinted(ui, tr("Measure"), Some(group.hue()), |ui| {
                    let button = RibbonButton::new(icons::RULER, tr("Measure"))
                        .picture(|p, r| ribbon_pictures::draw_build(p, r, BuildPicture::Measure))
                        .selected(self.measure_tool.is_some());
                    clicks.measure = ui
                        .add_enabled(!playing, button)
                        .tip(tr(
                            "Click points in the Scene View to measure the distance between \
                         them and the length of the path through them; click the first point \
                         again for the area inside. Also gives the selected parts' volume and \
                         surface area. Lengths show in the unit chosen in Settings.",
                        ))
                        .on_disabled_hover_text(tr("Press Stop to edit."))
                        .clicked();
                    let button = RibbonButton::new(icons::MAP_PIN, tr("Pin"))
                        .picture(|p, r| ribbon_pictures::draw_build(p, r, BuildPicture::Pin));
                    clicks.pin = ui
                        .add_enabled(!playing, button)
                        .tip(tr(
                            "Leave a review note: a pin above the selected object, about it, or \
                         where the view is centered. Type its label and note in Properties. Pins \
                         are saved with the world and shown only while editing.",
                        ))
                        .on_disabled_hover_text(tr("Press Stop to edit."))
                        .clicked();
                    let shown = super::phases::is_open(ui.ctx())
                        || self.viewport.phase_view != crate::phases::PhaseView::All;
                    let button = RibbonButton::new(icons::BULLDOZER, tr("Phases"))
                        .picture(|p, r| ribbon_pictures::draw_build(p, r, BuildPicture::Phases))
                        .selected(shown);
                    clicks.phases = ui
                        .add_enabled(!playing, button)
                        .tip(tr(
                            "Renovation phases: mark the selection Existing, Demolish or New, \
                         and show the building as it is, what comes down, or as it will be.",
                        ))
                        .on_disabled_hover_text(tr("Press Stop to edit."))
                        .clicked();
                    let measured = self
                        .measure_tool
                        .as_ref()
                        .is_some_and(|tool| tool.points.len() > 1);
                    let button =
                        RibbonButton::new(icons::ARROWS_HORIZONTAL, tr("Keep as Dimensions"))
                            .picture(|p, r| {
                                ribbon_pictures::draw_build(p, r, BuildPicture::KeepDimensions)
                            });
                    clicks.keep_dimensions = ui
                        .add_enabled(!playing && measured, button)
                        .tip(tr(
                            "Keep the Measure tool's path as dimension lines that stay in the \
                         scene, each labeled with its length.",
                        ))
                        .on_disabled_hover_text(if playing {
                            tr("Press Stop to edit.")
                        } else {
                            tr("Turn on Measure and click two or more points first.")
                        })
                        .clicked();
                    let button = RibbonButton::new(icons::PRESENTATION, tr("Review Panel"))
                        .picture(|p, r| {
                            ribbon_pictures::draw_build(p, r, BuildPicture::ReviewPanel)
                        });
                    clicks.review_kit = ui
                        .add_enabled(!playing && self.project.is_some(), button)
                        .tip(tr(
                            "Add a Review panel for Play and built games: it lists the pins \
                         (click one to walk to it) and switches the design options, for \
                         everyone when the game is hosted.",
                        ))
                        .on_disabled_hover_text(if playing {
                            tr("Press Stop to edit.")
                        } else {
                            tr("Save the world as a project first: the review panel is files in it.")
                        })
                        .clicked();
                    let button = RibbonButton::new(icons::SCISSORS, tr("Section"))
                        .picture(|p, r| ribbon_pictures::draw_build(p, r, BuildPicture::Section))
                        .selected(self.section_cut().is_some());
                    clicks.section = ui
                        .add_enabled(!playing, button)
                        .tip(tr(
                            "Cut the Scene View open to see inside: everything above a height \
                         is cut away, like a plan drawing, or only what's inside a box is kept. \
                         Walls and floors the cut goes through are filled solid, and clicks go \
                         through what's cut away.",
                        ))
                        .on_disabled_hover_text(tr("Press Stop to edit."))
                        .clicked();
                    let button = RibbonButton::new(icons::INTERSECT, tr("Overlaps"))
                        .picture(|p, r| ribbon_pictures::draw_build(p, r, BuildPicture::Overlaps));
                    clicks.check_overlaps = ui
                        .add(button)
                        .tip(tr(
                            "List the parts that go into each other, in the selection or, with \
                         nothing selected, the whole Workspace, deepest first. Click a pair to \
                         pick and look at both.",
                        ))
                        .clicked();
                })
            }
            RibbonGroup::Constraints => {
                ribbon::group_tinted(ui, tr("Constraints"), Some(group.hue()), |ui| {
                    let can_weld =
                        !crate::constraints::weld_pairs(&self.world, &self.tool_parts()).is_empty();
                    let button = RibbonButton::new(icons::LINK_SIMPLE, tr("Weld"))
                        .picture(|p, r| ribbon_pictures::draw_build(p, r, BuildPicture::Weld));
                    clicks.weld = ui
                        .add_enabled(!playing && can_weld, button)
                        .tip(tr(
                            "Weld the selected parts to the largest of them, where they are now: \
                         unanchored, they move as one body in the game.",
                        ))
                        .on_disabled_hover_text(if playing {
                            "Press Stop to edit."
                        } else {
                            "Select two or more parts to weld."
                        })
                        .clicked();
                    let active = self.constraint_tool.map(|tool| tool.class);
                    let icon = active.map_or(icons::DOOR_OPEN, theme::class_icon);
                    let button = RibbonButton::new(icon, tr("Constraint"))
                        .picture(|p, r| ribbon_pictures::draw_build(p, r, BuildPicture::Constraint))
                        .selected(active.is_some());
                    let button = ui
                    .add_enabled(!playing, button)
                    .tip(
                        tr("Join two parts with a hinge, ball socket, slider, spring, rope or rod: \
                         pick one, click a surface on one part, then a surface on another. \
                         Or push and turn a part with a mover: click a surface on it (an \
                         align then takes a surface on the part it follows). The \
                         Attachments and the constraint are one undo step. Esc stops."),
                    )
                    .on_disabled_hover_text(tr("Press Stop to edit."));
                    egui::Popup::menu(&button).show(|ui| {
                        let groups = [&crate::constraints::JOINTS[..], &crate::constraints::MOVERS];
                        for (i, classes) in groups.into_iter().enumerate() {
                            if i > 0 {
                                ui.separator();
                            }
                            for &class in classes {
                                let label = theme::menu_item(
                                    ui.ctx(),
                                    theme::class_icon(class),
                                    class.to_string(),
                                );
                                let item = egui::Button::selectable(active == Some(class), label);
                                if ui.add(item).clicked() {
                                    clicks.constraint = Some(Some(class));
                                }
                            }
                        }
                        if active.is_some() && ui.button(tr("Stop")).clicked() {
                            clicks.constraint = Some(None);
                        }
                    });
                    for what in Insertable::CONSTRAINTS {
                        let picture = if what == Insertable::Gear {
                            BuildPicture::Gear
                        } else {
                            BuildPicture::Attachment
                        };
                        let button = RibbonButton::new(theme::insert_icon(what), what.label())
                            .picture(move |p, r| ribbon_pictures::draw_build(p, r, picture));
                        if ui
                            .add_enabled(!playing, button)
                            .tip(insert_hint(what))
                            .on_disabled_hover_text(tr("Press Stop to edit."))
                            .clicked()
                        {
                            clicks.insert = Some(what);
                        }
                    }
                })
            }
            RibbonGroup::Import => {
                ribbon::group_tinted(ui, tr("Models"), Some(group.hue()), |ui| {
                    let button = RibbonButton::new(icons::FILE_ARROW_DOWN, tr("Import…"))
                        .picture(|p, r| ribbon_pictures::draw_build(p, r, BuildPicture::Import));
                    clicks.import = ui
                        .add_enabled(!playing, button)
                        .tip(IMPORT_HOVER)
                        .on_disabled_hover_text(tr("Press Stop to edit."))
                        .clicked();
                    let studio = RibbonButton::new(Pane::ModelStudio.icon(), tr("Model Studio"))
                        .picture(|p, r| {
                            ribbon_pictures::draw_build(p, r, BuildPicture::ModelStudio)
                        })
                        .switch()
                        .selected(self.layout.is_open(Pane::ModelStudio));
                    if ui
                    .add_enabled(can_play, studio)
                    .tip(
                        tr("Open the Model Studio: make a shape and model it, unwrap, paint, sculpt and rig it, then save it as a .glb."),
                    )
                    .on_disabled_hover_text(tr("Open a project first."))
                    .clicked()
                {
                    self.layout.open(Pane::ModelStudio);
                }
                    let depot = RibbonButton::new(Pane::Toolbox.icon(), Pane::Toolbox.label())
                        .picture(|p, r| ribbon_pictures::draw_build(p, r, BuildPicture::Depot))
                        .switch()
                        .selected(self.layout.is_open(Pane::Toolbox));
                    if ui
                        .add(depot)
                        .tip(tr(
                            "Show or hide the Depot panel: browse online assets and the asset library.",
                        ))
                        .clicked()
                    {
                        self.layout.toggle(Pane::Toolbox);
                    }
                })
            }
            RibbonGroup::Ui => ribbon::group_tinted(ui, tr("UI"), Some(group.hue()), |ui| {
                let screen = Insertable::ScreenGui;
                let button = RibbonButton::new(theme::insert_icon(screen), tr("Screen"))
                    .picture(ribbon_pictures::draw_screen);
                if ui
                    .add_enabled(!playing, button)
                    .tip(insert_hint(screen))
                    .on_disabled_hover_text(tr("Press Stop to edit."))
                    .clicked()
                {
                    clicks.insert = Some(screen);
                }
                insert_menu(
                    ui,
                    (
                        icons::SQUARES_FOUR,
                        tr_key("Layout"),
                        ribbon_pictures::draw_layout,
                    ),
                    tr("Insert a Panel, a scrolling frame, pages, a table or a Billboard."),
                    &[
                        &[
                            Insertable::Frame,
                            Insertable::ScrollingFrame,
                            Insertable::Table,
                        ],
                        &[Insertable::PageLayout, Insertable::Page],
                        &[Insertable::BillboardGui],
                    ],
                    playing,
                    &mut clicks.insert,
                );
                insert_menu(
                    ui,
                    (
                        icons::TEXT_T,
                        tr_key("Elements"),
                        ribbon_pictures::draw_elements,
                    ),
                    tr("Insert text, buttons, images, inputs and bars."),
                    &[
                        &[
                            Insertable::TextLabel,
                            Insertable::TextButton,
                            Insertable::ImageLabel,
                        ],
                        &[
                            Insertable::TextBox,
                            Insertable::Slider,
                            Insertable::Toggle,
                            Insertable::Dropdown,
                        ],
                        &[Insertable::ProgressBar, Insertable::HealthBar],
                    ],
                    playing,
                    &mut clicks.insert,
                );
                let button = RibbonButton::new(icons::GAME_CONTROLLER, tr("Controls"))
                    .picture(ribbon_pictures::draw_controls);
                clicks.insert_controls = ui
                    .add_enabled(!playing && can_play, button)
                    .tip(tr(
                        "Insert a ready-made Controls menu: a Screen listing the input \
                         map's actions, and a ClientScript that rebinds one to the next key \
                         or button pressed after its button is clicked. In the game, Menu \
                         (Escape, or Start on a controller) shows it.",
                    ))
                    .on_disabled_hover_text(tr("Open a project, and press Stop to edit."))
                    .clicked();
                let button = RibbonButton::new(icons::PAUSE_CIRCLE, tr("Game Menu"))
                    .picture(ribbon_pictures::draw_game_menu);
                clicks.insert_game_menu = ui
                    .add_enabled(!playing && can_play, button)
                    .tip(tr(
                        "Insert the game menu the templates have: Menu (Escape, or Start on a \
                         controller) pauses the game, with Settings (graphics, sound, chat, \
                         controls, interface), Players, Save and Load and Leave. Its files go \
                         into the project (any it has already are kept): change what's on it \
                         in scripts/MenuSettings.module.lua and its colors in menu.css.",
                    ))
                    .on_disabled_hover_text(tr("Open a project, and press Stop to edit."))
                    .clicked();
                let button = RibbonButton::new(icons::FLAG_BANNER, tr("Title Screen"))
                    .picture(ribbon_pictures::draw_title_screen);
                if ui
                    .add_enabled(!playing && can_play, button)
                    .tip(tr(
                        "Insert a title screen: the game's name and a Start button, shown \
                         as the game starts. Players can't move or be hurt until they press \
                         Start (click, tap, Enter or a controller's A). Type the title in \
                         Properties.",
                    ))
                    .on_disabled_hover_text(tr("Open a project, and press Stop to edit."))
                    .clicked()
                {
                    clicks.insert = Some(Insertable::TitleScreen);
                }
                let button = RibbonButton::new(icons::TROPHY, tr("Win or Lose"))
                    .picture(ribbon_pictures::draw_win_or_lose);
                if ui
                    .add_enabled(!playing && can_play, button)
                    .tip(tr(
                        "Insert Win or Lose: \"You win\" or \"You lose\" with a Play again \
                         button that starts the game over. A player wins by knocking out the \
                         enemies, reaching the Counter's goal or touching a part, and loses \
                         when their health runs out.",
                    ))
                    .on_disabled_hover_text(tr("Open a project, and press Stop to edit."))
                    .clicked()
                {
                    clicks.insert = Some(Insertable::GameResult);
                }
                let designer = RibbonButton::new(Pane::UiDesigner.icon(), Pane::UiDesigner.label())
                    .picture(ribbon_pictures::draw_ui_designer)
                    .switch()
                    .selected(self.layout.is_open(Pane::UiDesigner));
                if ui
                    .add(designer)
                    .tip(tr("Show or hide the UI Designer artboard and inspector."))
                    .clicked()
                {
                    self.layout.toggle(Pane::UiDesigner);
                }
            }),
            RibbonGroup::Scripts => {
                ribbon::group_tinted(ui, tr("Scripts"), Some(group.hue()), |ui| {
                    for class in explorer::SCRIPT_CLASSES {
                        let button = RibbonButton::new(theme::class_icon(class), class.as_str())
                            .picture(move |p, r| {
                                ribbon_pictures::draw_code(p, r, script_picture(class))
                            });
                        if ui
                            .add_enabled(!playing && can_play, button)
                            .tip(explorer::script_hover(class))
                            .on_disabled_hover_text(if playing {
                                "Press Stop to edit."
                            } else {
                                "Open a project first."
                            })
                            .clicked()
                        {
                            clicks.insert_script = Some(class);
                        }
                    }
                    for (pane, hint) in [
                        (
                            Pane::BehaviorTree,
                            "Show or hide the Behavior Tree graph editor.",
                        ),
                        (Pane::Dialogue, "Show or hide the Dialogue graph editor."),
                        (
                            Pane::DataTable,
                            "Show or hide the Data Table spreadsheet editor.",
                        ),
                    ] {
                        let btn = RibbonButton::new(pane.icon(), pane.label())
                            .picture_if(pane_picture(pane))
                            .switch()
                            .selected(self.layout.is_open(pane));
                        if ui.add(btn).tip(hint).clicked() {
                            self.layout.toggle(pane);
                        }
                    }
                })
            }
            RibbonGroup::Architecture => self.architecture_ribbon(ui, group.hue()),
            RibbonGroup::Terrain => {
                ribbon::group_tinted(ui, group.label(), Some(group.hue()), |ui| {
                    // One button: the studio's tools are in its bar over
                    // the Scene View, so there's no Brush menu beside it
                    // as well (2026-12-29 review: it lit up with Terrain).
                    let in_use = self.terrain_in_use();
                    let editor = RibbonButton::new(icons::MOUNTAINS, tr("Terrain"))
                        .picture(ribbon_pictures::draw_terrain)
                        .switch()
                        .selected(in_use);
                    if ui
                        .add_enabled(can_play && !playing, editor)
                        .tip(tr(
                            "Open the Terrain Studio: make, sculpt, paint and generate terrain. Its tools are in the bar along the bottom of the Scene View.",
                        ))
                        .on_disabled_hover_text(if playing {
                            tr("Press Stop to edit.")
                        } else {
                            tr("Open a project first.")
                        })
                        .clicked()
                    {
                        if in_use {
                            self.hide_terrain_studio();
                        } else {
                            self.show_terrain_studio();
                        }
                    }
                    // Fitting the selected parts to the ground, beside it.
                    {
                        use crate::app::solid::SolidAction;
                        let parts = self.solid_parts();
                        let fit = RibbonButton::new(icons::ARROW_LINE_DOWN, tr("Fit to Terrain"))
                            .picture(|p, r| {
                                ribbon_pictures::draw_build(
                                    p,
                                    r,
                                    solid_picture(SolidAction::ConformToTerrain),
                                )
                            })
                            .dropdown();
                        let fit = ui
                            .add_enabled(!playing && can_play, fit)
                            .tip(tr(
                                "Fit the selected parts or models to the Terrain: turn them into \
                                 ground, set them on it, or level the ground under them.",
                            ))
                            .on_disabled_hover_text(if playing {
                                "Press Stop to edit."
                            } else {
                                "Open a project first."
                            });
                        egui::Popup::menu(&fit).show(|ui| {
                            for action in SolidAction::FIT {
                                let usable = action.usable(&self.world, &parts);
                                if ui
                                    .add_enabled(
                                        usable,
                                        egui::Button::new(theme::menu_item(
                                            ui.ctx(),
                                            action.icon(),
                                            action.label(),
                                        )),
                                    )
                                    .tip(action.hover())
                                    .on_disabled_hover_text(action.needs())
                                    .clicked()
                                {
                                    clicks.solid = Some(action);
                                }
                            }
                        });
                    }
                    let scatter = RibbonButton::new(Pane::Scatter.icon(), tr("Scatter"))
                        .picture(ribbon_pictures::draw_scatter)
                        .switch()
                        .selected(self.layout.is_open(Pane::Scatter));
                    if ui
                    .add_enabled(can_play, scatter)
                    .tip(
                        tr("Open the Scatter pane: choose props and models, how big each is, its share of the mix and whether it collides, then paint them onto terrain."),
                    )
                    .on_disabled_hover_text(tr("Open a project first."))
                    .clicked()
                {
                    self.open_scatter();
                }
                    // Roads and railways are on Transport now; the splines
                    // that aren't transport stay here.
                    insert_menu(
                        ui,
                        (icons::PATH, tr_key("Splines"), ribbon_pictures::draw_road),
                        tr(
                            "Insert a Spline, something that follows one, bends models along \
                             one or scatters them, or a Terrain Path. Roads, railways and their \
                             pieces are in Transport; Quick Building is beside Floor Plan in \
                             Build.",
                        ),
                        &[&SPLINE_TOOLS],
                        playing,
                        &mut clicks.insert,
                    );
                })
            }
            RibbonGroup::Panels => {
                ribbon::group_tinted(ui, tr("Panels"), Some(group.hue()), |ui| {
                    for pane in Pane::CORE {
                        let picture: fn(&egui::Painter, egui::Rect) = match pane {
                            Pane::Properties => ribbon_pictures::draw_properties,
                            Pane::Console => ribbon_pictures::draw_console,
                            Pane::Assets => ribbon_pictures::draw_assets,
                            _ => ribbon_pictures::draw_explorer,
                        };
                        let button = RibbonButton::new(pane.icon(), pane.label())
                            .picture(picture)
                            .switch()
                            .selected(self.layout.is_open(pane));
                        if ui
                        .add(button)
                        .tip(format!(
                            "Show or hide the {} panel. Drag a panel by its tab to move it. \
                             More panels are on their matching ribbon tabs and under View › Panels.",
                            pane.label()
                        ))
                        .clicked()
                    {
                        self.layout.toggle(pane);
                    }
                    }
                    let scene_open = [Pane::Levels, Pane::Layers, Pane::Tags]
                        .into_iter()
                        .any(|pane| self.layout.is_open(pane));
                    let scene = ui
                        .add(
                            RibbonButton::new(icons::STACK, tr("Scene"))
                                .picture(ribbon_pictures::draw_scene_panels)
                                .switch()
                                .selected(scene_open)
                                .dropdown(),
                        )
                        .tip(tr("Open Levels, Layers or Tags panels."));
                    egui::Popup::menu(&scene)
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                        .show(|ui| {
                            for pane in [Pane::Levels, Pane::Layers, Pane::Tags] {
                                let item = egui::Button::selectable(
                                    self.layout.is_open(pane),
                                    theme::menu_item(ui.ctx(), pane.icon(), pane.label()),
                                );
                                if ui.add(item).clicked() {
                                    self.layout.toggle(pane);
                                }
                            }
                        });
                })
            }
            RibbonGroup::Roads
            | RibbonGroup::Trains
            | RibbonGroup::Metro
            | RibbonGroup::Buses
            | RibbonGroup::Ferries
            | RibbonGroup::Planes
            | RibbonGroup::Vehicles => self.transport_group(ui, group, clicks),
            RibbonGroup::Nature => {
                ribbon::group_tinted(ui, group.label(), Some(group.hue()), |ui| {
                    self.nature_menu(ui, playing, &mut clicks.insert);
                    let trees = RibbonButton::new(Pane::TreeStudio.icon(), tr("Tree Studio"))
                        .picture(ribbon_pictures::draw_tree_studio)
                        .switch()
                        .selected(self.layout.is_open(Pane::TreeStudio));
                    if ui
                        .add_enabled(can_play, trees)
                        .tip(tr(
                            "Open the Tree Studio: pick a tree's species and shape its size, branches, bark and leaves, with a live preview. Every tree of that kind in the scene changes with it.",
                        ))
                        .on_disabled_hover_text(tr("Open a project first."))
                        .clicked()
                    {
                        self.open_tree_studio();
                    }
                })
            }
            RibbonGroup::Studios => self.studios_ribbon(ui, group),
            RibbonGroup::Overlays => {
                ribbon::group_tinted(ui, tr("View"), Some(group.hue()), |ui| {
                    let cube = RibbonButton::new(icons::CUBE_FOCUS, tr("View Cube"))
                        .picture(|p, r| ribbon_pictures::draw_code(p, r, CodePicture::ViewCube))
                        .switch()
                        .selected(self.view_cube);
                    if ui
                        .add(cube)
                        .tip(tr(
                            "Show or hide the view cube in the viewport's corner: click a face, \
                         edge or corner to look from there, or the house for the starting view.",
                        ))
                        .clicked()
                    {
                        self.view_cube = !self.view_cube;
                    }
                    let dial = RibbonButton::new(icons::WIND, tr("Wind"))
                        .picture(|p, r| ribbon_pictures::draw_code(p, r, CodePicture::Wind))
                        .switch()
                        .selected(self.wind_dial);
                    if ui
                        .add(dial)
                        .tip(format!("Show or hide the wind dial. {WIND_DIAL_HINT}"))
                        .clicked()
                    {
                        self.wind_dial = !self.wind_dial;
                    }
                    let grid = RibbonButton::new(icons::GRID_NINE, tr("Grid"))
                        .picture(|p, r| ribbon_pictures::draw_code(p, r, CodePicture::Grid))
                        .switch()
                        .selected(self.grid);
                    if ui
                    .add(grid)
                    .tip(
                        tr("Show or hide the measuring grid on the ground plate, with its distances \
                         in units."),
                    )
                    .clicked()
                {
                    self.grid = !self.grid;
                }
                    let any = self.overlays.any() || self.light_cones || self.game_ui;
                    let button = RibbonButton::new(icons::STACK_SIMPLE, tr("Overlays"))
                        .picture(|p, r| ribbon_pictures::draw_code(p, r, CodePicture::Overlays))
                        .selected(any)
                        .dropdown();
                    let button = ui.add(button).tip(
                    tr("Debug drawings over the viewport: colliders, raycasts, the nav mesh and more."),
                );
                    egui::Popup::menu(&button)
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                        .show(|ui| self.overlay_items(ui, true));
                    let mode = RibbonButton::new(icons::EYE, tr("View Mode"))
                        .picture(|p, r| ribbon_pictures::draw_code(p, r, CodePicture::ViewMode))
                        .selected(self.view_mode != ViewMode::Lit)
                        .dropdown();
                    let mode = ui.add(mode).tip(tr(
                        "Show the scene lit, or one of the renderer's debug views.",
                    ));
                    egui::Popup::menu(&mode).show(|ui| {
                        for mode in ViewMode::all() {
                            let item = widgets::menu_choice(
                                self.view_mode == mode,
                                theme::menu_entry(ui.ctx(), None, mode.label()),
                            );
                            if ui.add(item).tip(mode.hint()).clicked() {
                                self.view_mode = mode;
                            }
                        }
                    });
                })
            }
        }
    }
}

impl EditorApp {
    /// The overlay toggles, for the ribbon's Overlays menu and the menu
    /// bar's Viewport menu. With `guides`, Light Cones and Game UI too: the
    /// Viewport menu has them under Guides already, so it leaves them out.
    pub(in crate::app) fn overlay_items(&mut self, ui: &mut egui::Ui, guides: bool) {
        let overlays = &mut self.overlays;
        let items: [(&mut bool, &'static str, &'static str, &'static str); 15] = [
            (
                &mut overlays.colliders,
                icons::CUBE,
                "Colliders",
                "Draw the shape each part actually collides with, including sensors and terrain chunks.",
            ),
            (
                &mut overlays.raycasts,
                icons::LINE_SEGMENT,
                "Raycasts",
                "Draw recent workspace:Raycast calls during Play.",
            ),
            (
                &mut overlays.bounds,
                icons::SQUARE,
                "Bounds",
                "Draw each part's Size box.",
            ),
            (
                &mut overlays.emitters,
                icons::SPEAKER_HIGH,
                "Emitters",
                "Mark where each spatial Sound is heard from.",
            ),
            (
                &mut overlays.nav_mesh,
                icons::FOOTPRINTS,
                "Nav Mesh",
                "Show where characters can walk. Each color is ground that connects; it rebuilds after you move parts or sculpt terrain.",
            ),
            (
                &mut overlays.agent_paths,
                icons::PATH,
                "Agent Paths",
                "During Play, draw the path each NavigationAgent is walking, from its feet to its Destination.",
            ),
            (
                &mut overlays.constraints,
                icons::LINK_SIMPLE,
                "Constraints",
                "Draw each WeldConstraint as a line between its parts (gray when disabled) and every Attachment as a small gizmo.",
            ),
            (
                &mut overlays.contacts,
                icons::ARROWS_IN_LINE_VERTICAL,
                "Contacts",
                "During Play, mark where parts touch, with a line the way each contact pushes, longer the harder it pushes.",
            ),
            (
                &mut overlays.bodies,
                icons::CROSSHAIR,
                "Bodies",
                "During Play, mark each moving part's (or welded group's) center of mass: yellow while it's simulated, blue with a z once it's asleep.",
            ),
            (
                &mut overlays.water,
                icons::WAVES,
                "Water",
                "During Play, mark the points where water holds up each moving part that reaches it, with an arrow up as long as the water pushes there (gray above the surface).",
            ),
            (
                &mut overlays.streaming,
                icons::BROADCAST,
                "Streaming",
                "With World.StreamingEnabled on, show what streams around the camera, while editing too: each unit's box (green there at once, blue loading, gray kept if loaded), what's always there in orange, both radii, and how much a player standing here has.",
            ),
            (
                &mut overlays.light_probes,
                icons::LIGHTBULB,
                "Light Probes",
                "Show every light probe volume's probes as discs filled with the light their bake gives a surface facing you, so dark or leaking probes stand out. Volumes are outlined green when baked, orange when the world has changed since, gray before their first bake and red when the bake file is missing.",
            ),
            (
                &mut overlays.culling,
                icons::FRAME_CORNERS,
                "Culling",
                "Hold what's drawn to where the camera is now, then fly away to see it: each part's bounds in green where it's drawn and red where it's culled, and the view it was held at.",
            ),
            (
                &mut overlays.skeletons,
                icons::BONE,
                "Skeletons",
                "Draw each rigged MeshPart's bones: where the animation has them during Play and in the Sequencer's preview, at rest while editing. The selected one's are brighter.",
            ),
            (
                &mut overlays.clearances,
                icons::RULER,
                "Code Checks",
                "Check floor plans against common building-code limits: where each door swings (not over stairs or another door) and how wide its opening is (32 in), each straight stair's risers (7¾ in at most, all within ⅜ in), treads (10 in at least) and headroom (6 ft 8 in), each room's ceiling (7 ft) and anything low overhead (80 in), and rooms with no way in or out. Green meets the limit, amber doesn't. Design hints, not a code review.",
            ),
        ];
        for (on, icon, label, hint) in items {
            overlay_menu_item(ui, on, icon, label, hint);
        }
        ui.separator();
        if guides {
            overlay_menu_item(
                ui,
                &mut self.light_cones,
                icons::FLASHLIGHT,
                tr("Light Cones"),
                tr(
                    "Show where every light shines. Off, only the selected light (or the part it's in) shows its cone.",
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
        }
        overlay_menu_item(
            ui,
            &mut overlays.stream_editing,
            icons::BROADCAST,
            tr("Stream While Editing"),
            tr(
                "With World.StreamingEnabled on, leave out what's beyond StreamingTargetRadius of the camera while editing, as in Play, so a big world edits as light as it plays. What's selected always shows.",
            ),
        );
    }

    /// Beside Play and Stop (Phases 64 and 67): how many clients Play
    /// runs, the network emulated between them, and, while several play,
    /// which one the viewport shows.
    fn play_settings_controls(&mut self, ui: &mut egui::Ui, playing: bool) {
        let palette = theme::palette(ui.ctx());
        let density = theme::density(ui.ctx());
        let compact = density == theme::Density::Compact;
        let height = ribbon::button_height(density);

        // Players count card: matches the ribbon's button height and icon-over-caption rhythm.
        let mut clients = self.play_settings.clients;
        egui::Frame::new()
            .fill(palette.surface)
            .stroke(egui::Stroke::new(1.0_f32, palette.border))
            .corner_radius(theme::radius::CONTROL)
            .inner_margin(egui::Margin::symmetric(8, if compact { 2 } else { 4 }))
            .show(ui, |ui| {
                let inner_h = (height - if compact { 4.0 } else { 8.0 }).max(18.0);
                if compact {
                    ui.horizontal_centered(|ui| {
                        ui.set_height(inner_h);
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(
                            egui::RichText::new(icons::USERS)
                                .size(crate::theme::size::ICON_MEDIUM)
                                .color(if playing {
                                    palette.text_muted
                                } else {
                                    palette.text_secondary
                                }),
                        );
                        ui.add_enabled(
                            !playing,
                            egui::DragValue::new(&mut clients)
                                .range(1..=crate::play::multi::MAX_CLIENTS),
                        )
                        .tip(tr(
                            "How many players Play runs, each a client with its own world. The \
                             first plays on the server; the others join it, as players on other \
                             computers do.",
                        ))
                        .on_disabled_hover_text(tr(
                            "Stop the game to change how many clients play.",
                        ));
                    });
                } else {
                    ui.allocate_ui_with_layout(
                        egui::vec2(62.0, inner_h),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                ui.label(
                                    egui::RichText::new(icons::USERS)
                                        .size(crate::theme::size::ICON_MEDIUM)
                                        .color(if playing {
                                            palette.text_muted
                                        } else {
                                            palette.text_secondary
                                        }),
                                );
                                ui.add_enabled(
                                    !playing,
                                    egui::DragValue::new(&mut clients)
                                        .range(1..=crate::play::multi::MAX_CLIENTS),
                                )
                                .tip(tr(
                                    "How many players Play runs, each a client with its own \
                                     world. The first plays on the server; the others join it, as \
                                     players on other computers do.",
                                ))
                                .on_disabled_hover_text(tr(
                                    "Stop the game to change how many clients play.",
                                ));
                            });
                            ui.label(
                                egui::RichText::new(tr("Players"))
                                    .size(theme::type_scale::CAPTION)
                                    .color(palette.text_secondary),
                            );
                        },
                    );
                }
            });
        self.play_settings.clients = clients;

        // While multiple clients play, show a matching Viewing selector card beside Players.
        if let Some(play) = &mut self.play
            && play.clients() > 1
        {
            let views = play.views();
            let shown = play.view();
            let name = views
                .iter()
                .find(|(view, _)| *view == shown)
                .map(|(_, name)| name.clone())
                .unwrap_or_default();
            egui::Frame::new()
                .fill(palette.surface)
                .stroke(egui::Stroke::new(1.0_f32, palette.border))
                .corner_radius(theme::radius::CONTROL)
                .inner_margin(egui::Margin::symmetric(8, if compact { 2 } else { 4 }))
                .show(ui, |ui| {
                    let inner_h = (height - if compact { 4.0 } else { 8.0 }).max(18.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(92.0, inner_h),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            egui::ComboBox::from_id_salt("play view")
                                .width(86.0)
                                .selected_text(name)
                                .show_ui(ui, |ui| {
                                    for (view, name) in views {
                                        if ui.selectable_label(view == shown, name).clicked() {
                                            play.set_view(view);
                                        }
                                    }
                                })
                                .response
                                .tip(tr(
                                    "Which device the viewport, Explorer and Properties show: the \
                                     server, from the fly camera, or a client's game, which gets \
                                     the keys and mouse.",
                                ));
                            if !compact {
                                ui.label(
                                    egui::RichText::new(tr("Viewing"))
                                        .size(theme::type_scale::CAPTION)
                                        .color(palette.text_secondary),
                                );
                            }
                        },
                    );
                });
        }

        // Network emulation dropdown matching the ribbon's dropdown buttons (Overlays, View Mode).
        let conditions = self.play_settings.conditions;
        let emulating =
            !conditions.latency.is_zero() || !conditions.jitter.is_zero() || conditions.loss > 0.0;
        let network_tip = if emulating {
            format!(
                "Network emulation active: {:.0} ms latency, {:.0} ms jitter, {:.0}% packet loss.",
                conditions.latency.as_secs_f64() * 1000.0,
                conditions.jitter.as_secs_f64() * 1000.0,
                conditions.loss * 100.0,
            )
        } else {
            "Emulate latency, jitter, and packet loss between Play's clients (2 or more)."
                .to_owned()
        };
        let network_btn = ui
            .add(
                RibbonButton::new(icons::WIFI_HIGH, tr("Network"))
                    .picture(|p, r| ribbon_pictures::draw_code(p, r, CodePicture::Network))
                    .switch()
                    .selected(emulating)
                    .dropdown(),
            )
            .tip(network_tip);
        egui::Popup::menu(&network_btn)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_min_width(230.0);
                let mut conditions = self.play_settings.conditions;
                ui.label(widgets::micro(tr("Presets"), palette.text_weak));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                    for (label, lat_ms, jit_ms, loss_pct) in [
                        ("Ideal", 0.0, 0.0, 0.0),
                        ("Wi-Fi", 40.0, 8.0, 0.5),
                        ("4G", 120.0, 25.0, 2.0),
                        ("Lossy", 250.0, 60.0, 8.0),
                    ] {
                        let active = (conditions.latency.as_secs_f64() * 1000.0 - lat_ms).abs()
                            < 0.5
                            && (conditions.jitter.as_secs_f64() * 1000.0 - jit_ms).abs() < 0.5
                            && (conditions.loss * 100.0 - loss_pct).abs() < 0.1;
                        if widgets::chip(ui, label, active).clicked() {
                            conditions.latency =
                                std::time::Duration::from_secs_f64(lat_ms / 1000.0);
                            conditions.jitter = std::time::Duration::from_secs_f64(jit_ms / 1000.0);
                            conditions.loss = loss_pct / 100.0;
                        }
                    }
                });
                ui.separator();
                let mut latency = conditions.latency.as_secs_f64() * 1000.0;
                let mut jitter = conditions.jitter.as_secs_f64() * 1000.0;
                let mut loss = conditions.loss * 100.0;
                crate::responsive::form(ui, "play network", |ui| {
                    ui.label(tr("Latency"));
                    ui.add(
                        egui::DragValue::new(&mut latency)
                            .range(0.0..=1000.0)
                            .suffix(" ms"),
                    )
                    .tip(tr("Added to every packet each way between the clients."));
                    ui.end_row();
                    ui.label(tr("Jitter"));
                    ui.add(
                        egui::DragValue::new(&mut jitter)
                            .range(0.0..=500.0)
                            .suffix(" ms"),
                    )
                    .tip(tr("Each packet is up to this much earlier or later."));
                    ui.end_row();
                    ui.label(tr("Packet loss"));
                    ui.add(
                        egui::DragValue::new(&mut loss)
                            .range(0.0..=50.0)
                            .suffix(" %"),
                    )
                    .tip(tr("This share of packets never arrives."));
                    ui.end_row();
                });
                ui.weak(tr("Applies between Play's clients when 2 or more run."));
                conditions.latency = std::time::Duration::from_secs_f64(latency / 1000.0);
                conditions.jitter = std::time::Duration::from_secs_f64(jitter / 1000.0);
                conditions.loss = loss / 100.0;
                if conditions != self.play_settings.conditions {
                    self.play_settings.conditions = conditions;
                    if let Some(play) = &mut self.play {
                        play.emulate(conditions);
                    }
                }
            });

        // Pause on errors toggle matching View Cube / Grid / Profiler ribbon toggles.
        let pause_on_error = self.play_settings.pause_on_error;
        if ui
            .add(
                RibbonButton::new(icons::BUG, tr("Pause on errors"))
                    .picture(|p, r| ribbon_pictures::draw_code(p, r, CodePicture::PauseOnErrors))
                    .switch()
                    .selected(pause_on_error),
            )
            .tip(tr(
                "A script error pauses Play where it happened, with that script's variables, \
                 instead of only being shown in Output.",
            ))
            .clicked()
        {
            self.set_pause_on_error(!pause_on_error);
        }
    }
}

/// One of Play, Run and Stop: how it looks, and whether it can be pressed.
struct PlayButton {
    icon: &'static str,
    label: &'static str,
    hover: String,
    color: egui::Color32,
    enabled: bool,
    disabled_hover: &'static str,
}

/// World ▸ Terrain ▸ Splines: the splines that aren't transport (those
/// are on the Transport mode's tabs). Its Building Generator is Build's
/// Quick Building, beside Floor Plan, since 2026-12-29.
const SPLINE_TOOLS: [Insertable; 5] = [
    Insertable::Spline,
    Insertable::SplineFollower,
    Insertable::SplineMesh,
    Insertable::SplineScatter,
    Insertable::TerrainPath,
];

/// How a group is drawn for the room the ribbon has.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fit {
    Full,
    /// One button with the group's name, opening its buttons in a menu.
    Folded,
}

/// Where the ribbon remembers how wide `group` was drawn in full, or
/// `folded`, with the separator before it.
fn group_width_id(salt: &str, group: RibbonGroup, scene: bool, fit: Fit) -> egui::Id {
    let folded = fit == Fit::Folded;
    egui::Id::new((
        "ribbon group width",
        salt,
        format!("{group:?}"),
        scene,
        folded,
    ))
}

/// About how wide a folded group's button and the separator before it are,
/// in points, until one has been drawn.
const FOLDED_WIDTH: f32 = 80.0;

/// How each of `groups` is drawn so they fit in `room`. From the right,
/// a group folds into one button, and the next group to its left gives
/// way next. All of them
/// show in full until each has been drawn once.
fn fitted(ui: &egui::Ui, groups: &[RibbonGroup], salt: &str, scene: bool, room: f32) -> Vec<Fit> {
    let width =
        |group, fit| ui.data(|d| d.get_temp::<f32>(group_width_id(salt, group, scene, fit)));
    let mut fits = vec![Fit::Full; groups.len()];
    let Some(full) = groups
        .iter()
        .map(|&group| width(group, Fit::Full))
        .collect::<Option<Vec<f32>>>()
    else {
        return fits;
    };
    let width_of = |index: usize, fit: Fit| match fit {
        Fit::Full => full[index],
        Fit::Folded => width(groups[index], fit).unwrap_or(FOLDED_WIDTH),
    };
    // A little to spare for rounding.
    let room = room - 4.0;
    let total = |fits: &[Fit]| {
        fits.iter()
            .enumerate()
            .map(|(i, &fit)| width_of(i, fit))
            .sum::<f32>()
    };
    // The first group always shows in full; a very narrow window scrolls.
    for index in (1..groups.len()).rev() {
        if total(&fits) <= room {
            break;
        }
        fits[index] = Fit::Folded;
    }
    fits
}

/// The Build tab picture for a Combine action.
fn solid_picture(action: crate::app::solid::SolidAction) -> BuildPicture {
    use crate::app::solid::SolidAction;
    match action {
        SolidAction::Union => BuildPicture::Union,
        SolidAction::Negate => BuildPicture::Negate,
        SolidAction::Intersect => BuildPicture::Intersect,
        SolidAction::Separate => BuildPicture::Separate,
        SolidAction::GroupAsMesh => BuildPicture::GroupAsMesh,
        SolidAction::UngroupMesh => BuildPicture::UngroupMesh,
        SolidAction::ToTerrain => BuildPicture::ToTerrain,
        SolidAction::ConformToTerrain => BuildPicture::ConformToTerrain,
        SolidAction::BlendIntoTerrain => BuildPicture::BlendIntoTerrain,
    }
}

/// The Build tab picture for a sketch drawing tool.
fn sketch_picture(tool: crate::viewport::sketch::SketchTool) -> BuildPicture {
    use crate::viewport::sketch::SketchTool;
    match tool {
        SketchTool::Rectangle => BuildPicture::Rectangle,
        SketchTool::Circle => BuildPicture::Circle,
        SketchTool::Arc => BuildPicture::Arc,
        _ => BuildPicture::Line,
    }
}

/// The picture for a script class's Insert button.
fn script_picture(class: ClassName) -> CodePicture {
    match class {
        ClassName::LocalScript => CodePicture::ClientScript,
        ClassName::ModuleScript => CodePicture::ModuleScript,
        _ => CodePicture::Script,
    }
}

/// The picture for a panel's show-or-hide button, where it has one.
fn pane_picture(pane: Pane) -> Option<ribbon::Picture<'static>> {
    let which = match pane {
        Pane::BehaviorTree => CodePicture::BehaviorTree,
        Pane::Dialogue => CodePicture::Dialogue,
        Pane::DataTable => CodePicture::DataTable,
        Pane::Profiler => CodePicture::Profiler,
        Pane::PerformanceAdvisor => CodePicture::PerformanceAdvisor,
        Pane::Mixer => CodePicture::Mixer,
        Pane::Tests => CodePicture::Tests,
        Pane::LodInspector => CodePicture::LodInspector,
        _ => return None,
    };
    Some(Box::new(move |p, r| {
        ribbon_pictures::draw_code(p, r, which)
    }))
}
