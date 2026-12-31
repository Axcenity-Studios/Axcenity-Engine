use super::*;
use crate::app::openers::Editor;
use axcenity_locale::tr;

impl EditorApp {
    /// Whether the Scene View draws the game's Screens (production
    /// readiness P3.2): always in Play; while editing, only with Viewport >
    /// Game UI on or while an element of a Screen is selected, so the
    /// game's HUD isn't over the scene being built.
    pub(in crate::app) fn game_ui_shown(&self) -> bool {
        self.playing()
            || self.game_ui
            || self
                .selection
                .iter()
                .any(|&id| screen_of(&self.world, id).is_some())
    }

    /// The one Screen the Scene View draws while editing with an element of
    /// it selected (and Viewport > Game UI off): that one alone, so
    /// selecting the Win or Lose settings doesn't also bring the title
    /// screen's card over the scene. `None` draws every enabled Screen.
    pub(in crate::app) fn game_screen_alone(&self) -> Option<InstanceId> {
        if self.playing() || self.game_ui {
            return None;
        }
        self.selection
            .iter()
            .find_map(|&id| screen_of(&self.world, id))
    }

    /// The Explorer panel, then whatever was clicked or done in it.
    pub(in crate::app) fn explorer_pane(&mut self, ui: &mut egui::Ui) {
        let editing = !self.playing();
        self.update_layer_sets();
        self.explorer.others.clear();
        for member in self.team_selections() {
            for id in member.selection {
                self.explorer
                    .others
                    .entry(id)
                    .or_default()
                    .push(member.color);
            }
        }
        self.explorer.plugin_items = if editing {
            self.plugins.explorer_actions()
        } else {
            Vec::new()
        };
        // The game's world during Play, otherwise the one being edited.
        let world = shown(&self.world, &self.play);
        let explorer = self.explorer.show(ui, world, &self.selection, editing);
        let rows: Vec<InstanceId> = if explorer.clicked.is_some() {
            self.explorer
                .rows(world)
                .into_iter()
                .map(|row| row.id)
                .collect()
        } else {
            Vec::new()
        };
        if explorer.clicked.is_some() || explorer.keep_group {
            self.select_clicked(
                explorer.clicked,
                explorer.modifiers,
                Some(&rows),
                explorer.keep_group,
            );
            ui.ctx().request_repaint();
        }
        if let Some(selection) = explorer.select {
            self.selected = selection.last().copied();
            self.selection = selection;
            ui.ctx().request_repaint();
        }
        if let Some(action) = explorer.action {
            self.act(action);
            // The Explorer was drawn before this change, so draw it again.
            ui.ctx().request_repaint();
        }
        if let Some(id) = explorer.open {
            self.open_instance(ui.ctx(), id);
        }
        if let Some(id) = explorer.view {
            self.view_instance(id);
        }
    }

    /// The Properties panel (with the Style section for UI elements), then
    /// the edit made in it.
    pub(in crate::app) fn properties_pane(&mut self, ui: &mut egui::Ui) {
        // A tool in use: its options first (`app/tool_panel.rs`).
        self.tool_options_section(ui);
        let editing = !self.playing();
        // The Terrain Studio's terrain selected: its own rows folded to a
        // line, so the studio has the room.
        if self.terrain_properties_foldable(ui.ctx()) && !self.terrain_properties_line(ui) {
            return;
        }
        // In Collaborate, who else has this selected: their changes may
        // land while you edit (the later one wins).
        if editing && let Some(selected) = self.selected {
            let others: Vec<_> = self
                .team_selections()
                .into_iter()
                .filter(|member| member.selection.contains(&selected))
                .collect();
            if !others.is_empty() {
                let palette = theme::palette(ui.ctx());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for member in &others {
                        let (dot, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(dot.center(), 4.0, member.color);
                    }
                    let names: Vec<&str> = others.iter().map(|m| m.name.as_str()).collect();
                    ui.label(
                        egui::RichText::new(format!("Also selected by {}", names.join(", ")))
                            .color(palette.text_weak),
                    );
                });
                // A bar in their colour for a field someone is dragging
                // (C6): what you set there now may be overwritten.
                for member in &others {
                    if let Some(field) = &member.editing {
                        changing_bar(ui, &member.name, member.color, field);
                    }
                }
                ui.add_space(theme::space::XS);
            }
        }
        // Walls selected: their finish first (`app/wall_finishes.rs`).
        if editing {
            self.selected_walls_finish(ui);
        }
        // A line's train selected, or a Station: its card, over its own
        // groups (`app/transit_train_card.rs`, `transit_station_card.rs`).
        if editing {
            self.train_card(ui);
            self.loose_train_card(ui);
            self.station_card(ui);
        }
        // An enemy selected: how hard it hits, how well it fights, how
        // fast it moves and its health (`app/enemy_card.rs`).
        if editing {
            self.enemy_card(ui);
        }
        // A junction clicked in the Scene view: its intersection card
        // (`app/intersections.rs`), in place of "Nothing selected".
        let junction = editing.then(|| self.shown_junction()).flatten();
        if let Some(junction) = &junction
            && junction.intersection.is_none()
        {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| self.intersection_section(ui, junction, true));
            return;
        }
        // Plants on terrains alone selected: the Plant panel
        // (`app/plant_selection.rs`), in place of "Nothing selected".
        if editing
            && self.selection.is_empty()
            && !(self.plants.picked.is_empty() && self.plants.pieces.is_empty())
        {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| {
                    self.plant_panel(ui);
                    // Single trees of tree lines and scatters.
                    if !self.plants.picked.is_empty() && !self.plants.pieces.is_empty() {
                        ui.separator();
                    }
                    self.piece_panel(ui);
                });
            return;
        }
        let intersection_card = junction
            .as_ref()
            .map(|junction| self.intersection_card_for(junction));
        let mut intersection_action = None;
        // Over the Sequencer's preview, what it shows; a change there is
        // tried on it (`sequence_edit`).
        let previewing = self.sequence_previewing();
        let world = match self.sequencer.shown().filter(|_| previewing) {
            Some(preview) => &preview.world,
            None => shown(&self.world, &self.play),
        };
        let stylesheets = self
            .project
            .as_ref()
            .map_or(&[][..], |project| project.stylesheets.as_slice());
        let selected = self.selected;
        let kept = match (&self.play, selected) {
            (Some(session), Some(id)) => session.kept().fields(id),
            _ => Vec::new(),
        };
        // Several selected: what they have in common, edited together.
        let many: Vec<InstanceId> = self
            .selection
            .iter()
            .copied()
            .filter(|id| world.get(*id).is_some())
            .collect();
        // The Paint Surfaces section, for the selected parts.
        let paint_parts = if editing {
            let chosen: Vec<InstanceId> = if many.is_empty() {
                selected.into_iter().collect()
            } else {
                many.clone()
            };
            crate::surface_brush::parts(world, &chosen)
        } else {
            Vec::new()
        };
        let mut brush_action = None;
        if many.len() > 1 {
            let edit = properties::show_many(ui, world, &self.assets, &many, !editing);
            if !paint_parts.is_empty() {
                brush_action =
                    crate::surface_brush::section(ui, world, &paint_parts, &mut self.surface_brush);
            }
            if let Some(edit) = edit {
                self.apply_many(&many, edit);
                ui.ctx().request_repaint();
            }
            if let Some(action) = brush_action {
                self.surface_brush_action(action);
                ui.ctx().request_repaint();
            }
            self.stop_if_asked(ui.ctx());
            return;
        }
        let mut style_edit = None;
        let mut row_action = None;
        // Plugins only run while editing.
        let plugin_rows = if editing {
            self.plugins.property_rows()
        } else {
            Vec::new()
        };
        // What this editor is dragging, for the others (C6).
        if !ui.input(|input| input.pointer.any_down()) {
            self.team_panel.editing_field = None;
        }
        // With nothing selected, the place's settings and what was
        // selected lately are a click away.
        let nothing = selected.and_then(|id| world.get(id)).is_none();
        let (place, recent) = if nothing {
            self.nothing_selected_shortcuts(world)
        } else {
            Default::default()
        };
        let project_root = self.project.as_ref().map(|project| project.folder.clone());
        let mut picked = None;
        let mut weather_action = None;
        let mut environment_action = None;
        let preset_names = self.environment_presets.names(&self.assets).to_vec();
        let mut camera_action = None;
        let mut climate_action = None;
        let mut water_preset = None;
        let looking_through = self.looking_through();
        let material_files: Vec<String> = self
            .asset_browser
            .entries()
            .iter()
            .filter(|entry| entry.kind == crate::asset_browser::AssetKind::Material)
            .map(|entry| entry.path.clone())
            .collect();
        properties::offer_material_files(ui.ctx(), material_files);
        let edit = properties::show(ui, world, &self.assets, selected, !editing, &kept, |ui| {
            if nothing {
                // The scene's quick settings on top: the time of day and the
                // sun (Day and Night), the weather, then the looks; the
                // services and what was selected lately folded below.
                let shown = crate::climate_inspector::shown_for_scene(world);
                climate_action = crate::climate_inspector::show(ui, world, shown, editing)
                    .filter(|_| editing)
                    .map(|action| (shown.climate, action));
                if editing {
                    weather_action = crate::weather_inspector::show_scene(
                        ui,
                        world,
                        &mut self.weather_ui,
                        project_root.as_deref(),
                    );
                    environment_action = crate::environment_presets::show(
                        ui,
                        &mut self.environment_presets,
                        &preset_names,
                        project_root.is_some(),
                    );
                }
                picked = properties::nothing_selected(ui, &place, &recent);
                return;
            }
            if editing
                && selected
                    .and_then(|id| world.get(id))
                    .is_some_and(|instance| instance.class() == ClassName::Lighting)
            {
                environment_action = crate::environment_presets::show(
                    ui,
                    &mut self.environment_presets,
                    &preset_names,
                    project_root.is_some(),
                );
            }
            if editing
                && let Some(instance) = selected.and_then(|id| world.get(id))
                && matches!(instance.class(), ClassName::Lighting | ClassName::Weather)
            {
                weather_action = crate::weather_inspector::show(
                    ui,
                    world,
                    &mut self.weather_ui,
                    project_root.as_deref(),
                    instance.class() == ClassName::Lighting,
                );
            }
            // The clock and date show in Play too, as they run.
            if let Some(shown) = crate::climate_inspector::shown_for(world, selected) {
                climate_action = crate::climate_inspector::show(ui, world, shown, editing)
                    .filter(|_| editing)
                    .map(|action| (shown.climate, action));
            }
            if editing && let Some(water) = crate::water_inspector::water_for(world, selected) {
                water_preset = crate::water_inspector::show(ui).map(|preset| (water, preset));
            }
            if editing
                && let Some(id) = selected
                && world
                    .get(id)
                    .is_some_and(|instance| instance.class() == ClassName::Camera)
            {
                camera_action =
                    super::super::cameras::camera_section(ui, looking_through == Some(id))
                        .map(|action| (id, action));
            }
            // Stylesheets are edited, not the game, so not during Play.
            if editing {
                style_edit = style_panel::show(ui, world, selected, stylesheets);
            }
            if !paint_parts.is_empty() {
                brush_action =
                    crate::surface_brush::section(ui, world, &paint_parts, &mut self.surface_brush);
            }
            if let Some(instance) = selected.and_then(|id| world.get(id)) {
                row_action = properties::plugin_sections(ui, instance, &plugin_rows, None);
            }
            // An Intersection's rows are above: only Reset, Copy, Paste.
            if let Some(card) = &intersection_card {
                intersection_action =
                    super::super::intersections::intersection_card(ui, card, false);
            }
        });
        drop(plugin_rows);
        if let (Some(junction), Some(action)) = (&junction, intersection_action) {
            self.intersection_action(junction, action);
            ui.ctx().request_repaint();
        }
        if let Some(action) = brush_action {
            self.surface_brush_action(action);
            ui.ctx().request_repaint();
        }
        if let Some((id, action)) = camera_action {
            self.camera_action(id, action);
            ui.ctx().request_repaint();
        }
        if let Some((climate, action)) = climate_action {
            let before = self.world.clone();
            if action == crate::climate_inspector::ClimateInspectorAction::SelectClimate {
                if let Some(id) = climate {
                    self.select_from_viewport(Some(id));
                }
            } else if crate::climate_inspector::apply_action(&mut self.world, climate, action) {
                self.history
                    .record_world(&mut self.world, "Change Climate".to_owned(), before);
            }
            ui.ctx().request_repaint();
        }
        if let Some((water, preset)) = water_preset {
            let before = self.world.clone();
            if preset.apply(&mut self.world, water).is_ok() {
                self.history.record_world(
                    &mut self.world,
                    format!("Water Preset {}", preset.name),
                    before,
                );
            }
            ui.ctx().request_repaint();
        }
        if let Some(action) = environment_action {
            self.environment_action(action);
            ui.ctx().request_repaint();
        }
        if let Some(action) = weather_action {
            if matches!(
                action,
                crate::weather_inspector::WeatherInspectorAction::SelectWeather
            ) {
                if let Some(id) = crate::weather_inspector::find_weather(&self.world) {
                    self.select_from_viewport(Some(id));
                }
            } else {
                let before = self.world.clone();
                if crate::weather_inspector::apply_action(&mut self.world, action).is_some() {
                    self.history
                        .record_world(&mut self.world, "Change Weather".to_owned(), before);
                }
            }
            ui.ctx().request_repaint();
        }
        match picked {
            Some(properties::NothingSelectedPick::Select(id)) => {
                self.select_from_viewport(Some(id));
                ui.ctx().request_repaint();
            }
            Some(properties::NothingSelectedPick::ProjectSettings) => {
                self.settings.open = true;
                self.settings.page = settings::SettingsPage::Project;
            }
            None => {}
        }
        // Other panels may already be drawn this frame, so draw again to
        // show the change everywhere.
        if let (Some(id), Some(edit)) = (selected, edit) {
            if let properties::Edit::Property(field, _) = &edit
                && ui.input(|input| input.pointer.any_down())
            {
                self.team_panel.editing_field = Some((*field).to_owned());
            }
            match edit {
                properties::Edit::Property(field, value)
                    if previewing
                        && axcenity_anim::PropertyName::from_name(field).is_some_and(|p| {
                            axcenity_anim::PropertyName::sequence_keyable().any(|k| k == p)
                        }) =>
                {
                    self.sequence_edit(vec![(id, vec![(field, value)])], &[id]);
                }
                edit => self.apply(id, edit),
            }
            ui.ctx().request_repaint();
        }
        if let (Some(id), Some(edit)) = (selected, style_edit) {
            self.apply_style(id, edit);
            ui.ctx().request_repaint();
        }
        if let (Some(id), Some(action)) = (selected, row_action) {
            self.plugin_row_action(id, action);
            ui.ctx().request_repaint();
        }
        self.stop_if_asked(ui.ctx());
    }

    /// Stops the game when Stop was clicked on Properties' Play line.
    fn stop_if_asked(&mut self, ctx: &egui::Context) {
        if properties::take_stop(ctx) && self.playing() {
            self.stop();
            ctx.request_repaint();
        }
    }

    /// What the empty Properties panel offers in `world`: its services
    /// that have settings worth a look, then what was selected lately and is
    /// still there.
    fn nothing_selected_shortcuts(
        &self,
        world: &World,
    ) -> (Vec<properties::Shortcut>, Vec<properties::Shortcut>) {
        let shortcut = |id: InstanceId| {
            world
                .get(id)
                .map(|instance| (id, instance.name().to_owned(), instance.class()))
        };
        let place = [
            ClassName::Workspace,
            ClassName::Lighting,
            ClassName::Players,
            ClassName::StarterPlayer,
            ClassName::SoundService,
        ]
        .into_iter()
        .filter_map(|class| world.service(class))
        .filter_map(shortcut)
        .collect();
        let recent = if self.recent_selections.0 == world.identity() {
            self.recent_selections
                .1
                .iter()
                .copied()
                .filter_map(shortcut)
                .collect()
        } else {
            Vec::new()
        };
        (place, recent)
    }

    /// Keeps [`recent_selections`](Self::recent_selections) up to date with
    /// what's selected now: once a frame, newest first, five at most.
    pub(in crate::app) fn note_recent_selection(&mut self) {
        const KEPT: usize = 5;
        let world = shown(&self.world, &self.play);
        let identity = world.identity();
        if self.recent_selections.0 != identity {
            self.recent_selections = (identity, Vec::new());
        }
        let Some(id) = self.selected.filter(|id| world.get(*id).is_some()) else {
            return;
        };
        let recent = &mut self.recent_selections.1;
        if recent.first() == Some(&id) {
            return;
        }
        recent.retain(|kept| *kept != id);
        recent.insert(0, id);
        recent.truncate(KEPT);
    }

    /// The Assets panel, then what was asked for in it.
    pub(in crate::app) fn assets_pane(&mut self, ui: &mut egui::Ui) {
        let can_save = assets::any_prefab(&self.world, &self.selection_roots());
        // The Scatter pane adds the props and models clicked.
        let picking_scatter = self.scatter_picking();
        // Or the pictures clicked, as its palette's decals.
        let picking_decals = self.scatter_decal_picking();
        // A selected SplineMesh or SplineScatter takes the models clicked.
        let spline_models = self.spline_models_picking();
        // A selected ScatterRule takes the props and models clicked (PW1).
        let scatter_models = self.scatter_rule_picking();
        let action = {
            let picking = if picking_scatter {
                Some(Picking::Scatter(self.scatter.sources()))
            } else if picking_decals {
                Some(Picking::ScatterDecals(self.scatter.decal_textures()))
            } else if let Some((_, entries)) = &scatter_models {
                Some(Picking::ScatterModels(entries.clone()))
            } else {
                spline_models.map(|(_, models)| Picking::SplineModels(models))
            };
            self.asset_browser.plugin_actions = if self.playing() {
                Vec::new()
            } else {
                self.plugins.asset_actions()
            };
            self.check_put_back();
            self.asset_browser
                .show(ui, !self.playing(), can_save, picking.as_ref())
        };
        // A Toolbox card let go over the panel is got into the project and
        // shown here (G1).
        let rect = ui.max_rect();
        let zone = ui.interact(
            rect,
            ui.id().with("toolbox-card-drop"),
            egui::Sense::hover(),
        );
        if zone
            .dnd_hover_payload::<crate::toolbox_panel::CardDrag>()
            .is_some()
        {
            let palette = theme::palette(ui.ctx());
            ui.painter().rect_stroke(
                rect.shrink(1.0),
                4,
                egui::Stroke::new(1.5_f32, palette.accent),
                egui::StrokeKind::Inside,
            );
        }
        if let Some(card) = zone.dnd_release_payload::<crate::toolbox_panel::CardDrag>() {
            self.drop_toolbox_card_on_assets(ui.ctx(), &card);
            ui.ctx().request_repaint();
        }
        match action {
            Some(BrowserAction::Place(entry)) => self.drop_asset(&entry, None),
            Some(BrowserAction::Pick(entry)) if picking_scatter => {
                if let Some(source) = entry.foliage_source()
                    && self.use_global_asset(&entry.path)
                {
                    self.add_scatter_item(source);
                }
            }
            Some(BrowserAction::Pick(entry)) if picking_decals => {
                if self.use_global_asset(&entry.path) {
                    self.add_scatter_decal(&entry.path);
                }
            }
            Some(BrowserAction::Pick(entry)) if scatter_models.is_some() => {
                if let (Some((rule, _)), Some(source)) = (&scatter_models, entry.foliage_source())
                    && self.use_global_asset(&entry.path)
                {
                    self.pick_scatter_model(*rule, &source);
                }
            }
            Some(BrowserAction::Pick(entry)) => {
                if let Some((generator, _)) = self.spline_models_picking()
                    && self.use_global_asset(&entry.path)
                {
                    self.pick_spline_model(generator, &entry.path);
                }
            }
            Some(BrowserAction::Import { image_folder }) => self.import_with_dialog(image_folder),
            Some(BrowserAction::OpenToolbox) => self.open_toolbox(None),
            Some(BrowserAction::SavePrefab) => self.save_prefab(),
            Some(BrowserAction::RenamePrefab { path, name }) => self.rename_prefab(&path, &name),
            Some(BrowserAction::DuplicatePrefab { path }) => self.duplicate_prefab(&path),
            Some(BrowserAction::NewVariant { path }) => self.new_variant(&path),
            Some(BrowserAction::PrefabFits { path, fits }) => self.set_prefab_fits(&path, fits),
            Some(BrowserAction::DeleteAssets { name, files }) => self.delete_assets(&name, &files),
            Some(BrowserAction::ExportPackage { name, paths }) => {
                self.export_package_with_dialog(&name, paths)
            }
            Some(BrowserAction::EditMaterial(path)) => self.open_material(&path),
            Some(BrowserAction::EditModel(path)) => self.open_in_model_studio(&path),
            Some(BrowserAction::EditTree(path)) => self.open_tree_of_model(&path),
            Some(BrowserAction::EditInBlender(path)) => self.edit_in_blender(&path),
            Some(BrowserAction::FindReferences(path)) => self.find_asset_references(&path),
            Some(BrowserAction::View(path)) => self.view_asset(&path),
            Some(BrowserAction::PluginAction {
                plugin,
                action,
                path,
            }) => self.plugin_asset_action(plugin, action, &path),
            Some(BrowserAction::RenameAsset { from, to }) => self.rename_asset(&from, &to),
            Some(BrowserAction::OrganizeTexturePacks) => self.organize_texture_packs(),
            Some(BrowserAction::PutBackTextureMaps) => self.put_back_texture_maps(),
            Some(BrowserAction::FindUnused(paths)) => self.find_unused_assets(&paths),
            Some(BrowserAction::SetImportPreset { path, preset }) => {
                self.set_import_preset(&path, preset.as_deref());
            }
            Some(BrowserAction::Notice { error, text }) => {
                if error {
                    self.output.error(text);
                } else {
                    self.output.info(text);
                }
            }
            None => {}
        }
    }

    /// The UI Designer tab (see `ui_designer.rs`), then what was done in it.
    pub(in crate::app) fn ui_designer_pane(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
    ) {
        // The ScreenGuis designed lately come back first (`app/openers.rs`).
        let recent = self.recent_screen_guis();
        self.ui_designer.set_recent(recent);
        // The shown ScreenGui's Event Graph, lent to the designer.
        self.ui_designer
            .follow(shown(&self.world, &self.play), self.selected);
        let gui = self.ui_designer.current_gui();
        self.note_object(Editor::UiDesigner, 0, gui);
        let document = gui.and_then(|gui| self.graph_document(gui));
        let path = gui
            .and_then(|gui| self.world.get(gui))
            .map(|gui| axcenity_blocks::ui_graph::ui_graph_path(gui.name()))
            .unwrap_or_default();
        let editing = !self.playing();
        // The Image picker's pictures, only while an element with an
        // `Image` is selected (each is a thumbnail to read).
        let wants_images = editing
            && self
                .selected
                .and_then(|id| self.world.get(id))
                .is_some_and(|instance| instance.property("Image").is_some());
        let images = if wants_images {
            self.asset_browser.pictures(ui.ctx())
        } else {
            Vec::new()
        };
        // The scripts, only while an element is selected (the inspector's
        // Code & animation searches them).
        let texts = if self.selected.is_some() {
            self.script_texts()
        } else {
            Vec::new()
        };
        let scripts: Vec<crate::ui_designer::links::ScriptText> = texts
            .iter()
            .map(|(path, text)| crate::ui_designer::links::ScriptText { path, text })
            .collect();
        let locked_by = self
            .team
            .as_ref()
            .and_then(|team| team.editing_elsewhere(&path));
        let (stylesheets, graph) = match self.project.as_mut() {
            Some(project) => {
                let graph = document.map(|index| GraphPane {
                    graph: &mut project.ui_graphs[index].graph,
                    path: &path,
                    locked_by: locked_by.as_deref(),
                });
                (&project.stylesheets[..], graph)
            }
            None => (&[][..], None),
        };
        let scene = DesignerScene {
            world: shown(&self.world, &self.play),
            selected: self.selected,
            selection: &self.selection,
            stylesheets,
            assets: &self.assets,
            images: &images,
            scripts: &scripts,
            editing,
        };
        let actions = self
            .ui_designer
            .show_with_graph(ui, &scene, render_state, graph);
        if !actions.is_empty() {
            self.designer_actions(actions);
            // Other panels may already be drawn this frame.
            ui.ctx().request_repaint();
        }
    }

    /// Does what was done in the UI Designer. Each edit goes through the
    /// same paths as the Properties panel, the Explorer and the viewport's
    /// handles, so it's an undo step and shows in the Scene View and Play.
    pub(in crate::app) fn designer_actions(&mut self, actions: Vec<DesignerAction>) {
        for action in actions {
            match action {
                DesignerAction::GraphStep(before) => {
                    self.graph_step(before);
                    continue;
                }
                DesignerAction::PreviewOutput(lines) => {
                    for (error, line) in lines {
                        let line = format!("Live Preview: {line}");
                        if error {
                            self.output.error(line);
                        } else {
                            self.output.info(line);
                        }
                    }
                    continue;
                }
                DesignerAction::Language(language) => {
                    // Play shows the game's world; editing, the edit world.
                    let world = match &mut self.play {
                        Some(session) => session.world_mut(),
                        None => &mut self.world,
                    };
                    world.set_language(&language);
                    continue;
                }
                DesignerAction::UiSettings(settings) => {
                    let world = match &mut self.play {
                        Some(session) => session.world_mut(),
                        None => &mut self.world,
                    };
                    world.set_ui_settings(settings);
                    continue;
                }
                _ => {}
            }
            if self.playing()
                && !matches!(
                    action,
                    DesignerAction::Select(_) | DesignerAction::SelectMany(_)
                )
            {
                continue;
            }
            match action {
                DesignerAction::Select(id) => self.select_from_viewport(id),
                DesignerAction::SelectMany(ids) => self.select_many(ids),
                DesignerAction::GroupDrag { resize, edits } => self.apply_ui_drags(resize, edits),
                DesignerAction::Arrange { label, positions } => self.arrange(label, positions),
                DesignerAction::PasteStyle { ids, declarations } => {
                    self.paste_style(ids, declarations)
                }
                DesignerAction::MoveInto { ids, parent } => self.move_ui_into(ids, parent),
                DesignerAction::Place {
                    id,
                    position,
                    size,
                    resize,
                } => {
                    let Some(name) = self.world.get(id).map(|i| i.name().to_owned()) else {
                        continue;
                    };
                    let (key, label) = if resize {
                        ("Size", format!("Resize {name}"))
                    } else {
                        ("Position", format!("Move {name}"))
                    };
                    // Sealed when the drag or the typing ends.
                    self.change(
                        id,
                        history::Field::Property(key),
                        label,
                        vec![
                            Edit::Property("Position", Value::UDim2(position)),
                            Edit::Property("Size", Value::UDim2(size)),
                        ],
                    );
                }
                DesignerAction::Duplicate => self.duplicate_selected(),
                DesignerAction::Delete => self.delete_selected(),
                DesignerAction::Paste { parent, clipboard } => self.paste_ui(parent, clipboard),
                DesignerAction::DesignSize { gui, width, height } => {
                    let Some(name) = self.world.get(gui).map(|i| i.name().to_owned()) else {
                        continue;
                    };
                    self.change(
                        gui,
                        history::Field::Property("DesignWidth"),
                        format!("Change design size of {name}"),
                        vec![
                            Edit::Property("DesignWidth", Value::Number(f64::from(width))),
                            Edit::Property("DesignHeight", Value::Number(f64::from(height))),
                        ],
                    );
                }
                DesignerAction::ScaleMode(gui, mode) => {
                    self.apply(
                        gui,
                        Edit::Property("ScaleMode", Value::String(mode.to_owned())),
                    );
                    self.history.seal();
                }
                DesignerAction::Anchor { id, position, size } => {
                    self.anchor(id, position, size);
                    self.history.seal();
                }
                // Sealed when the drag ends, as handle drags are.
                DesignerAction::MoveAnchor { id, position, size } => {
                    self.anchor(id, position, size);
                }
                DesignerAction::NextSelection {
                    id,
                    property,
                    target,
                } => self.set_next_selection(id, property, target),
                DesignerAction::Font { id, family } => self.set_font(id, &family),
                DesignerAction::TextStyle {
                    id,
                    property,
                    value,
                    dragging,
                } => self.set_own_style(id, property, &value, dragging),
                DesignerAction::StateStyle {
                    id,
                    state,
                    property,
                    value,
                    dragging,
                } => self.set_state_style(id, state, property, &value, dragging),
                DesignerAction::Insert { what, parent, at } => {
                    self.designer_insert(what, parent, at);
                }
                DesignerAction::Drag(edit) => self.apply_ui_drag(edit),
                DesignerAction::Edit(id, edit) => self.apply(id, edit),
                DesignerAction::Image(id, path) => {
                    self.apply(id, crate::ui_designer::image::image_edit(path));
                    // A pick is a whole step, not more typing.
                    self.history.seal();
                }
                DesignerAction::UploadImage(id) => {
                    self.apply(id, Edit::PickTexture("Image"));
                    self.asset_browser.refresh();
                }
                DesignerAction::Style(id, edit) => self.apply_style(id, edit),
                DesignerAction::ApplyStyleSet { ids, name, rules } => {
                    let label = match ids.as_slice() {
                        [only] => format!(
                            "Style {} as {name}",
                            self.world.get(*only).map_or("", |i| i.name())
                        ),
                        _ => format!("Style {} elements as {name}", ids.len()),
                    };
                    self.apply_style_set(ids, label, rules);
                }
                DesignerAction::ImportStyleFile(id) => self.import_style_file(id),
                DesignerAction::AddHandler { id, event, body } => {
                    self.add_ui_handler(id, &event, body.as_deref())
                }
                DesignerAction::AddCode {
                    id,
                    what,
                    code,
                    line,
                } => self.add_ui_code(id, &what, &code, line),
                DesignerAction::OpenScript { path, line } => self.open_script(&path, Some(line)),
                DesignerAction::InsertComponent {
                    parent,
                    name,
                    clipboard,
                    theme,
                } => self.insert_ui_component(parent, &name, clipboard, theme),
                DesignerAction::ShowCss(id) => self.show_ui_css(id),
                DesignerAction::Bevel {
                    id,
                    normal,
                    pressed,
                    dragging,
                } => {
                    // Both rules in one step: the edits below don't end it.
                    if !dragging {
                        self.history.seal();
                    }
                    self.set_own_style(id, "box-shadow", &normal, true);
                    if let Some(pressed) = pressed {
                        self.set_state_style(
                            id,
                            axcenity_ui::UiState::Pressed,
                            "box-shadow",
                            &pressed,
                            true,
                        );
                    }
                    if !dragging {
                        self.history.seal();
                    }
                }
                DesignerAction::Restack(changes) => self.restack(changes),
                DesignerAction::NewScreenGui => self.insert(Insertable::ScreenGui, None),
                DesignerAction::Strings { key, label, table } => {
                    if key.is_empty() {
                        self.history.seal();
                    }
                    let before = self.world.strings().clone();
                    self.world.set_strings(std::sync::Arc::new(table));
                    self.history
                        .record_strings(&mut self.world, key.clone(), label, before);
                    if key.is_empty() {
                        self.history.seal();
                    }
                }
                // Handled above.
                DesignerAction::GraphStep(_)
                | DesignerAction::PreviewOutput(_)
                | DesignerAction::Language(_)
                | DesignerAction::UiSettings(_) => {}
            }
        }
    }

    /// Asks for a `.css` file and reads its rule sets: one is applied to
    /// `id` at once, several are offered in the designer's Styles.
    fn import_style_file(&mut self, id: InstanceId) {
        let mut dialog = rfd::FileDialog::new()
            .set_title("Import styles from a stylesheet")
            .add_filter("Stylesheet", &["css"]);
        if let Some(project) = &self.project {
            dialog = dialog.set_directory(&project.folder);
        }
        let Some(file) = dialog.pick_file() else {
            return;
        };
        let name = file
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let source = match std::fs::read_to_string(&file) {
            Ok(source) => source,
            Err(err) => {
                self.output
                    .error(format!("Could not read `{}`: {err}", file.display()));
                return;
            }
        };
        let (sheet, warnings) = axcenity_ui::parse_stylesheet(&name, &source);
        for warning in warnings {
            self.output.warning(format!("{name}: {}", warning.message));
        }
        let mut sets = axcenity_ui::rule_sets(&sheet);
        match sets.len() {
            0 => self.output.warning(format!(
                "`{name}` has no rules for one element to import (rules like `.card {{ … }}` and \
                 `.card:hover {{ … }}`)."
            )),
            1 => {
                let set = sets.remove(0);
                self.designer_actions(vec![DesignerAction::ApplyStyleSet {
                    ids: vec![id],
                    name: set.selector,
                    rules: set.rules,
                }]);
            }
            _ => self.ui_designer.offer_imported_styles(name, sets),
        }
    }

    /// Layer order from the designer's menus: each element's new z, in its
    /// own `#Id` rule's `z-index` where CSS places it, else in `ZIndex`.
    fn restack(&mut self, changes: Vec<(InstanceId, f64)>) {
        let stylesheets = self
            .project
            .as_ref()
            .map_or(&[][..], |project| &project.stylesheets[..]);
        let (css, plain): (Vec<_>, Vec<_>) = changes
            .into_iter()
            .partition(|&(id, _)| axcenity_ui::css_sets_z_index(&self.world, id, stylesheets));
        self.history.seal();
        if !plain.is_empty() {
            let name = self
                .world
                .get(plain[0].0)
                .map(|i| i.name().to_owned())
                .unwrap_or_default();
            self.change_many(
                history::Field::Property("ZIndex"),
                format!("Change layer order of {name}"),
                plain
                    .into_iter()
                    .map(|(id, z)| (id, vec![Edit::Property("ZIndex", Value::Number(z))]))
                    .collect(),
            );
        }
        for (id, z) in css {
            self.set_own_style(id, "z-index", &z.to_string(), true);
        }
        self.history.seal();
    }

    /// Sets `id`'s `Position` and `Size` together, as an anchor change.
    fn anchor(
        &mut self,
        id: InstanceId,
        position: axcenity_core::UDim2,
        size: axcenity_core::UDim2,
    ) {
        let Some(name) = self.world.get(id).map(|i| i.name().to_owned()) else {
            return;
        };
        self.change(
            id,
            history::Field::Property("Position"),
            format!("Anchor {name}"),
            vec![
                Edit::Property("Position", Value::UDim2(position)),
                Edit::Property("Size", Value::UDim2(size)),
            ],
        );
    }

    /// Draws `id`'s text in `family` (CSS `font-family`), as one undo step.
    pub(in crate::app) fn set_font(&mut self, id: InstanceId, family: &str) {
        // CSS needs a family name with spaces in quotes.
        let value = if family.contains(' ') {
            format!("\"{family}\"")
        } else {
            family.to_owned()
        };
        self.set_own_style(id, "font-family", &value, false);
    }

    /// Sets `property` to `value` for `id`: its own `#Id` rule's declaration
    /// is changed in place, or added to that rule (which wins over class
    /// rules) when it has none. One undo step, or, while `dragging`, part of
    /// the step the drag is making.
    pub(in crate::app) fn set_own_style(
        &mut self,
        id: InstanceId,
        property: &str,
        value: &str,
        dragging: bool,
    ) {
        let own = self
            .world
            .get(id)
            .and_then(|instance| instance.property("Id"))
            .and_then(Value::as_str)
            .filter(|element_id| !element_id.is_empty())
            .map(style_panel::own_selector);
        let applied = self.project.as_ref().and_then(|project| {
            axcenity_ui::applied_declaration(&self.world, id, &project.stylesheets, property)
        });
        let edit = match applied {
            Some(declaration) if Some(&declaration.selector) == own.as_ref() => StyleEdit::Set {
                path: declaration.path,
                span: declaration.span,
                value: value.to_owned(),
            },
            // Added as part of the gesture, which goes on.
            _ if dragging => return self.add_style_unsealed(id, "", property, value),
            _ => StyleEdit::Add {
                property: property.to_owned(),
                value: value.to_owned(),
            },
        };
        if !dragging {
            self.history.seal();
        }
        self.apply_style(id, edit);
        if !dragging {
            self.history.seal();
        }
    }

    /// Sets `property` to `value` in `id`'s own rule for `state` (such as
    /// `#play:hover`): changed in place when that rule has it, else added to
    /// the rule, which is made if there isn't one. Normal is `#play` itself
    /// ([`Self::set_own_style`]). One undo step, or part of a drag's.
    pub(in crate::app) fn set_state_style(
        &mut self,
        id: InstanceId,
        state: axcenity_ui::UiState,
        property: &str,
        value: &str,
        dragging: bool,
    ) {
        if state == axcenity_ui::UiState::Normal {
            return self.set_own_style(id, property, value, dragging);
        }
        let own = self
            .world
            .get(id)
            .and_then(|instance| instance.property("Id"))
            .and_then(Value::as_str)
            .filter(|element_id| !element_id.is_empty())
            .map(|element_id| crate::ui_designer::state_selector(element_id, state));
        let existing = own.and_then(|selector| {
            let project = self.project.as_ref()?;
            axcenity_ui::rule_declaration(&project.stylesheets, &selector, property)
        });
        if !dragging {
            self.history.seal();
        }
        match existing {
            Some(declaration) => self.apply_style(
                id,
                StyleEdit::Set {
                    path: declaration.path,
                    span: declaration.span,
                    value: value.to_owned(),
                },
            ),
            None if dragging => self.add_style_unsealed(id, state.pseudo_class(), property, value),
            None => self.add_style_to(id, state.pseudo_class(), property, value),
        }
        if !dragging {
            self.history.seal();
        }
    }

    /// Puts a new `what` from the designer's palette into `parent`, its top
    /// left `at` design pixels from the parent's, and selects it. A Page
    /// goes into `parent` when it's a PageLayout, else into the PageLayout
    /// around it, else into a new PageLayout made in `parent` (never one
    /// in another ScreenGui).
    pub(in crate::app) fn designer_insert(
        &mut self,
        what: Insertable,
        parent: InstanceId,
        at: [f32; 2],
    ) {
        if what == Insertable::Page {
            let is_layout = |world: &World, id| {
                world
                    .get(id)
                    .is_some_and(|instance| instance.class() == ClassName::PageLayout)
            };
            let around = std::iter::successors(Some(parent), |&id| {
                self.world.get(id).and_then(|instance| instance.parent())
            })
            .take_while(|&id| self.world.get(id).map(|i| i.class()) != Some(ClassName::ScreenGui))
            .find(|&id| is_layout(&self.world, id));
            let layout = match around {
                Some(layout) => layout,
                None => {
                    self.insert_named(Insertable::PageLayout, Some(parent), "PageLayout", vec![]);
                    match self.selected.filter(|&id| is_layout(&self.world, id)) {
                        Some(layout) => layout,
                        None => return,
                    }
                }
            };
            self.insert_named(Insertable::Frame, Some(layout), "Page", Vec::new());
            return;
        }
        let mut properties = vec![(
            "Position",
            Value::UDim2(axcenity_core::UDim2::new(0.0, at[0], 0.0, at[1])),
        )];
        // A TextLabel fills its parent by default, which a drop at a point
        // doesn't mean.
        if what == Insertable::TextLabel {
            properties.push((
                "Size",
                Value::UDim2(axcenity_core::UDim2::new(0.0, 200.0, 0.0, 40.0)),
            ));
        }
        self.insert_named(what, Some(parent), what.class().as_str(), properties);
    }

    /// The Animation tab (see `animation.rs`), following the selection.
    pub(in crate::app) fn animation_pane(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
    ) {
        let folder = self.project.as_ref().map(|project| project.folder.clone());
        // The start screen's items, for when nothing is open.
        let library = self.animation.library();
        self.animation.start = self.animation_opener(&library);
        let entries = self.asset_browser.entries();
        let of_kind = |kind| -> Vec<String> {
            let mut paths: Vec<String> = entries
                .iter()
                .filter(|entry| entry.kind == kind)
                .map(|entry| entry.path.clone())
                .collect();
            paths.sort();
            paths
        };
        let editable = folder.is_some() && !self.playing();
        let stylesheets = self
            .project
            .as_ref()
            .map_or(&[][..], |project| &project.stylesheets[..]);
        let world_ref = &mut self.world;
        // The Rig view: the Model Studio on the previewed model, opened in
        // Armature mode once it's asked for (after this frame).
        let rig_models = of_kind(crate::asset_browser::AssetKind::Model);
        let model_studio = &mut self.model_studio;
        let snap = self.snap;
        let assets = &self.assets;
        let resolved = |mesh_id: &str| (*assets.resolve(mesh_id)).to_owned();
        let mut rig_wanted: Option<String> = None;
        let mut rig_actions = Vec::new();
        let mut draw_rig = |ui: &mut egui::Ui, mesh_id: &str| {
            let glb = super::super::model_studio::studio_path_of(&resolved(mesh_id));
            let showing = model_studio.doc.as_ref().map(|doc| doc.path.as_str());
            if showing != Some(glb.as_str()) {
                if model_studio.pending_path() != Some(glb.as_str()) {
                    rig_wanted = Some(mesh_id.to_owned());
                }
                if model_studio.pending_path().is_none() {
                    ui.weak(tr("Opening its model…"));
                    ui.ctx().request_repaint();
                    return;
                }
            }
            rig_actions.extend(model_studio.show(ui, render_state, &rig_models, snap, editable));
        };
        let actions = {
            self.animation.show_workspace(
                ui,
                folder.as_deref(),
                &self.assets,
                render_state,
                self.selected,
                world_ref,
                stylesheets,
                &mut self.output,
                Some(&mut draw_rig),
            )
        };
        for notice in std::mem::take(&mut self.model_studio.notices) {
            self.output.info(notice);
        }
        for action in rig_actions {
            self.studio_action(action);
        }
        if let Some(mesh_id) = rig_wanted {
            self.open_rig_in_model_studio(&mesh_id);
        }
        self.studio_actions(actions);
        let open = self.animation.open_file();
        self.note_opened(Editor::Animation, 0, open);
        self.note_object(Editor::Animation, 1, self.animation.followed());
    }

    /// Does what the Animation tab asked for.
    pub(in crate::app) fn studio_actions(&mut self, mut actions: Vec<StudioAction>) {
        let mut written = self.animation.take_written();
        written.append(&mut actions);
        for action in written {
            match action {
                StudioAction::Import => {
                    self.import_with_dialog(axcenity_assets::PROJECT_TEXTURES_FOLDER)
                }
                StudioAction::Animate(object) => self.animate(object),
                StudioAction::SelectObject(key) => self.pick_object(&key),
                StudioAction::Show => self.layout.open(Pane::Animation),
                StudioAction::ShowSequencer => self.layout.open(Pane::Sequencer),
                StudioAction::SetPivot { id, offset } => self.set_pivot_offset(id, offset),
                StudioAction::SetController {
                    part,
                    animator,
                    path,
                } => self.set_controller(part, animator, path),
                StudioAction::RecordFile {
                    path,
                    before,
                    after,
                    label,
                } => {
                    self.history.record_files(
                        &mut self.world,
                        label,
                        vec![crate::history::TextChange {
                            path,
                            before: Some(before),
                            after: Some(after),
                        }],
                    );
                }
                StudioAction::RecordFiles {
                    label,
                    files,
                    rebind_controller,
                } => self.record_asset_files(label, files, rebind_controller),
                StudioAction::DeleteAnimation(id) => self.delete_animation(id),
                StudioAction::DuplicateAnimation(id) => self.duplicate_animation(id),
            }
        }
    }

    /// Animates `object`, as one undo step: gives it an Animator if it has
    /// none, writes a new keyed clip to `assets/animations/<name>/<name>.anim.json`
    /// (a number added if taken), and puts an Animation named after the
    /// clip, playing it, in the Animator. Then the Animation tab opens the
    /// clip with Auto Key on.
    pub(in crate::app) fn animate(&mut self, object: InstanceId) {
        if self.playing() {
            return;
        }
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        // A character's Model is animated through its body, where its
        // skeleton and Animator are (as the Animation tab picks it); its
        // clip is named after the character, not "Body".
        let named = self.world.get(object).map(|i| i.name().to_owned());
        let object =
            crate::animation::character_body(&self.world, &self.assets, object).unwrap_or(object);
        let Some(instance) = self.world.get(object) else {
            return;
        };
        if !crate::animation::can_animate(instance.class()) {
            return;
        }
        let object_name = named.unwrap_or_else(|| instance.name().to_owned());
        let name = Some(axcenity_anim::files::file_safe(&object_name))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Animation".to_owned());
        let clip = crate::animation::new_keyed_clip();
        let written = match crate::animation::store::create_property_clip(&folder, &name, &clip) {
            Ok(written) => written,
            Err(err) => {
                self.output
                    .error(format!("Could not animate {object_name}: {err}"));
                return;
            }
        };
        let mut moves = Vec::new();
        let mut place = |world: &mut World, id: InstanceId, parent: InstanceId| {
            let wanted = world
                .get(id)
                .map(|i| i.name().to_owned())
                .unwrap_or_default();
            let unique = tree::unique_name(world, parent, &wanted);
            world.set_name(id, unique).expect("just made");
            let index = world.get(parent).map_or(0, |p| p.children().len());
            let place = Place { parent, index };
            history::put(world, id, Some(place)).map(|()| {
                moves.push(Move {
                    id,
                    before: None,
                    after: Some(place),
                });
            })
        };
        let animator = match crate::animation::animator_of(&self.world, object) {
            Some(animator) => animator,
            None => {
                let id = self
                    .world
                    .create(ClassName::Animator)
                    .expect("not a service");
                if let Err(err) = place(&mut self.world, id, object) {
                    self.output
                        .error(format!("Could not animate {object_name}: {err}"));
                    return;
                }
                id
            }
        };
        let animation = self
            .world
            .create(ClassName::Animation)
            .expect("not a service");
        let clip_name = axcenity_anim::files::clip_name(&written.path).to_owned();
        self.world
            .set_name(animation, clip_name)
            .expect("just made");
        self.world
            .set_property(animation, "Clip", Value::String(written.path.clone()))
            .expect("every Animation has a Clip");
        if let Err(err) = place(&mut self.world, animation, animator) {
            self.output
                .error(format!("Could not animate {object_name}: {err}"));
            return;
        }
        let texts = written
            .files
            .into_iter()
            .map(|file| history::TextChange {
                path: file.path,
                before: file.before,
                after: file.after,
            })
            .collect();
        self.history.record_files_and_tree(
            &mut self.world,
            format!("Animate {object_name}"),
            texts,
            moves,
        );
        self.asset_browser.refresh();
        self.output.info(format!(
            "Animating {object_name}: made the clip `{}`. Move it in the Animation tab: Auto Key keys it; tick AutoPlay on its Animation to play it when Play starts.",
            written.path
        ));
        self.animation.animated(
            &folder,
            &self.assets,
            object,
            &written.path,
            &mut self.world,
            &mut self.output,
        );
        self.layout.open(Pane::Animation);
    }

    /// Gives `part`'s Animator (making one if `animator` is `None`) the
    /// controller at `path`, as one undo step.
    pub(in crate::app) fn set_controller(
        &mut self,
        part: InstanceId,
        animator: Option<InstanceId>,
        path: String,
    ) {
        if self.playing() {
            return;
        }
        match animator {
            Some(animator) => {
                let name = self
                    .world
                    .get(animator)
                    .map_or("Animator".to_owned(), |a| a.name().to_owned());
                self.change(
                    animator,
                    Field::Property("StateMachine"),
                    format!("Set State Machine of {name}"),
                    vec![Edit::Property("StateMachine", Value::String(path))],
                );
                self.history.seal();
            }
            None => {
                let id = self
                    .world
                    .create(ClassName::Animator)
                    .expect("not a service");
                self.world
                    .set_property(id, "StateMachine", Value::String(path))
                    .expect("every Animator has a StateMachine");
                self.place_new(part, vec![id], "Insert Animator".to_owned());
            }
        }
    }

    /// Trades the shown Play device's particles and streaming with the
    /// viewport's (`Session::swap_effects`); a second call trades back.
    pub(in crate::app) fn swap_play_effects(&mut self) {
        if let Some(play) = &mut self.play {
            let (particles, streaming) = self.viewport.effects_mut();
            play.swap_effects(particles, streaming);
        }
    }

    /// The Scene View panel: the viewport.
    pub(in crate::app) fn scene_pane(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
    ) -> ViewportOutput {
        let ctx = ui.ctx().clone();
        self.scene_drawn_pass = Some(theme::frame_number(&ctx));
        self.update_layer_sets();
        self.refresh_nav_mesh(&ctx);
        self.refresh_clearances(&ctx);
        // Another tool took over without putting the road tool away:
        // its points go too, so none is left to start the next road from.
        if self.road_tool.is_none()
            && self.hedge_tool.is_none()
            && !self.viewport.road_tool.points.is_empty()
        {
            self.viewport.road_tool.stop();
            self.stop_laying();
        }
        if self.road_tool.is_some() {
            // Nothing drawn (put away with Backspace, or a mode changed):
            // the road laid so far is done, and snaps like any other.
            if self.viewport.road_tool.points.is_empty() {
                self.stop_laying();
            }
            self.road_lines.refresh(&self.world, self.laying_road);
        }
        if let Some(preset) = self.road_tool {
            self.road_lines
                .refresh_carry_on(&self.world, preset, self.laying_road);
        }
        self.refresh_utility_line();
        self.follow_transit_steps();
        self.follow_ride();
        self.keep_train_picked();
        self.refresh_transit_view();
        self.follow_ferry_route();
        self.follow_station_ghost();
        self.follow_station_placing(&ctx);
        self.follow_station_move();
        self.keep_voice_lines(&ctx);
        self.update_sequence_preview();
        // The junction picked, outlined (`app/intersections.rs`).
        self.viewport.junction_outline = if self.playing() {
            Vec::new()
        } else {
            self.junction_outline()
        };
        self.corner_handles = if self.playing() || self.tool != Tool::Select {
            Vec::new()
        } else {
            self.junction_corner_handles()
        };
        // Placing something inside: the building under the pointer cut
        // open to its storey (`app/inside_cutaway.rs`).
        self.inside_cutaway_keys(&ctx);
        self.update_inside_cutaway();
        // What a Floor Plan tool's click would add, see-through.
        self.update_plan_ghost();
        // What a Scatter Single click would place, or Fill's outline.
        self.update_scatter_ghost();
        // The road the Draw Road tool would lay, or one being reshaped.
        self.viewport.lift_handle = self.road_lift_handle();
        self.viewport.road_join_ends = self.road_join_ends();
        self.drop_stale_route();
        self.update_leg_shaping();
        if let Some(wait) = self.update_road_ghost() {
            ctx.request_repaint_after(wait);
        }
        // The roads being made on their own threads, outlined.
        if let Some(wait) = self.update_roads_being_made() {
            ctx.request_repaint_after(wait);
        }
        // What a click with a piece armed in the Place panel would place.
        self.update_place_ghost();
        // Looking through a Camera, outside the Sequencer's preview (which
        // shows its own camera cut).
        let previewing = !self.playing()
            && self.layout.is_open(Pane::Sequencer)
            && self.sequencer.shown().is_some();
        if !previewing {
            self.look_through_before_drawing();
        }
        // The game's particles and streaming, which its frame moves on, are
        // drawn in the viewport while it shows Play; swapped back below.
        self.swap_play_effects();
        let stale_light_probes = if self.overlays.light_probes {
            self.stale_light_probe_volumes()
        } else {
            Vec::new()
        };
        // The selected road's lines, to pick one by one.
        self.refresh_lane_lines();
        // The Sequencer's preview, outside Play (Phase 51): its own copy
        // of the world, posed and seen from its camera cut.
        let sequence = (!self.playing() && self.layout.is_open(Pane::Sequencer))
            .then(|| self.sequencer.shown())
            .flatten();
        let world = sequence.map_or_else(|| shown(&self.world, &self.play), |p| &p.world);
        let stylesheets = self
            .project
            .as_ref()
            .map_or(&[][..], |project| project.stylesheets.as_slice());
        // No tool during Play or while painting the weather surface mask;
        // over the Sequencer's preview only those that move things, which
        // try changes on it (`sequence_edit`).
        let tool = (!self.playing()
            && (sequence.is_none() || Tool::TRANSFORM.contains(&self.tool))
            && !self.weather_ui.brush.is_active()
            && !self.surface_brush_on())
        .then_some(self.tool);
        let preview = self.angular_preview();
        let game_ui = self.game_ui_shown();
        let game_screen_alone = self.game_screen_alone();
        let terrain_brush = self
            .terrain_brush_view(&ctx)
            .or_else(|| self.scatter_brush_view(&ctx));
        let plugin_mouse = self
            .plugins
            .entries
            .iter()
            .any(|entry| entry.running.is_some())
            .then(|| self.plugin_has_mouse());
        // Plugins only run while editing, so their drawings go in Play.
        let plugin_drawings: Vec<&axcenity_plugins::Drawing> = if self.playing() {
            Vec::new()
        } else {
            self.plugins
                .entries
                .iter()
                .filter(|entry| entry.running.is_some())
                .flat_map(|entry| &entry.drawings)
                .collect()
        };
        let plugin_handles: Vec<(usize, &axcenity_plugins::Handle)> = if self.playing() {
            Vec::new()
        } else {
            self.plugins
                .entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.running.is_some())
                .flat_map(|(index, entry)| entry.handles.iter().map(move |h| (index, h)))
                // The picked junction's corners (`app/intersections.rs`).
                .chain(
                    self.corner_handles
                        .iter()
                        .map(|h| (crate::app::intersections::CORNER_HANDLES, h)),
                )
                .collect()
        };
        let mut console = self.dev_console_items();
        let emits = std::mem::take(&mut self.pending_emits);
        let debug_rays = self
            .play
            .as_ref()
            .map(|play| play.debug_rays())
            .unwrap_or_default();
        let agent_paths = match &self.play {
            Some(session) if self.overlays.agent_paths => session.agent_paths(),
            _ => Vec::new(),
        };
        let physics_debug = match &self.play {
            Some(play) if self.overlays.contacts || self.overlays.bodies || self.overlays.water => {
                Some(play.physics_debug())
            }
            _ => None,
        };
        // While a station is being placed, the selected track's points
        // and stretch buttons hide: a click on the track places it.
        let spline_editing = self
            .spline_editing()
            .filter(|_| self.transit.placing_station.is_none());
        // Two tracks (or roads) close end to end: "Join these two tracks"
        // at the gap.
        let track_join = self
            .track_join_offer()
            .map(|join| (join.middle(), join.railway(&self.world)));
        // Or a route on to another road's end, offered or shown.
        let route = self.route_view();
        self.viewport.spline_segments = self.live_segments(spline_editing);
        // A ceiling light or wall fixture goes in the storey a house is
        // opened to (`app/inside_cutaway.rs`), else the plan selected.
        let floor_plan = self
            .inside_level()
            .filter(|_| self.plan_tool_places_inside() && !self.playing())
            .or(self.floor_plan_editing());
        let sketch = self.sketch_editing();
        let others = self.team_selections();
        let has_sequence = sequence.is_some();
        let plants_shown = !self.playing();
        let pieces = if plants_shown {
            self.piece_parts()
        } else {
            Vec::new()
        };
        // In Play the viewport bar has a strip of its own (below).
        let strip = self.play_bar_strip(ui.available_width());
        let mut output = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| match render_state {
                Some(render_state) => {
                    // In Play the viewport bar has a strip of its own above
                    // the game's picture, so it covers none of the game's
                    // own buttons (the game menu's Menu, top left).
                    if strip > 0.0 {
                        let (band, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), strip),
                            egui::Sense::hover(),
                        );
                        ui.painter()
                            .rect_filled(band, 0.0, theme::palette(ui.ctx()).panel);
                    }
                    self.viewport_rect = Some(ui.available_rect_before_wrap());
                    // The game's own window shows only the game: no view
                    // cube, grid, badge or viewport bar.
                    let game_window = self.drawing_game_window;
                    let top_inset = if game_window || strip > 0.0 {
                        0.0
                    } else {
                        super::viewport_bar::top_inset(self.viewport_bar, ui.available_width())
                    };
                    self.viewport.show(
                        ui,
                        render_state,
                        ViewportScene {
                            world,
                            assets: &self.assets,
                            selected: self.selected,
                            selection: &self.selection,
                            plants: if plants_shown {
                                &self.plants.picked
                            } else {
                                &[]
                            },
                            pieces: &pieces,
                            tool,
                            snap: self.snap,
                            modes: self.modes,
                            edit_pivot: self.edit_pivot,
                            preview: &preview,
                            emits: &emits,
                            stylesheets,
                            focused_text: self.focused_text,
                            loading_screen: self
                                .play
                                .as_ref()
                                .and_then(|play| play.loading_screen()),
                            hotbar: self.play.as_ref().and_then(|play| play.hotbar()),
                            ability_bar: self
                                .play
                                .as_ref()
                                .map(|play| play.ability_bar())
                                .unwrap_or_default(),
                            quests: self
                                .play
                                .as_ref()
                                .map(|play| play.quest_tracker())
                                .unwrap_or_default(),
                            dialogue: self.play.as_ref().and_then(|play| play.dialogue_view()),
                            leaderboard: self.play.as_ref().is_some_and(|play| play.leaderboard()),
                            chat: self
                                .play
                                .as_ref()
                                .map(|play| (play.chat_lines(), self.chat_typing.clone())),
                            prompts: self
                                .play
                                .as_ref()
                                .map(|play| play.prompts())
                                .unwrap_or_default(),
                            menu_open: self.play.as_ref().is_some_and(|play| play.menu_open()),
                            cutscene: self.play.as_ref().is_some_and(|play| play.cutscene()),
                            captions: self
                                .play
                                .as_ref()
                                .map(|play| play.captions())
                                .unwrap_or_default(),
                            click_cursor: self.play.as_ref().and_then(|play| play.click_cursor()),
                            console: std::mem::take(&mut console),
                            light_cones: self.light_cones,
                            game_ui,
                            game_screen_alone,
                            view_cube: self.view_cube && !game_window,
                            wind_dial: self.wind_dial && !game_window,
                            top_inset,
                            ray_badge: self.ray_badge && !game_window,
                            grid: self.grid && !game_window,
                            move_guide: self.move_guide,
                            grid_strength: self.grid_strength,
                            overlays: self.overlays,
                            stale_light_probes: &stale_light_probes,
                            view_mode: self.view_mode,
                            playing: self.play.is_some(),
                            debug_rays: &debug_rays,
                            nav_mesh: self.nav_mesh.as_ref().map(|cache| &cache.mesh),
                            agent_paths: &agent_paths,
                            physics: physics_debug.as_ref(),
                            // In edit mode, described characters at rest
                            // with their identity (OPEN-21).
                            poses: sequence
                                .map(crate::sequencer::Preview::poses)
                                .or(self.play.as_ref().map(|play| play.poses()))
                                .or_else(|| {
                                    let edit = self.edit_characters.poses();
                                    (!edit.is_empty()).then_some(edit)
                                }),
                            // A Sequencer preview draws its own poses, not
                            // the game's.
                            blends: self
                                .play
                                .as_ref()
                                .filter(|_| sequence.is_none())
                                .map(|play| play.blends()),
                            unseen: self
                                .play
                                .as_ref()
                                .filter(|_| sequence.is_none())
                                .and_then(|play| play.unseen_character()),
                            headless: self
                                .play
                                .as_ref()
                                .filter(|_| sequence.is_none())
                                .and_then(|play| play.headless_character()),
                            terrain_brush,
                            terrain_ghost: self
                                .grade_view
                                .shown(&self.terrain)
                                .or_else(|| self.river_view.shown(&self.terrain))
                                .or_else(|| self.mouth_view.shown(&self.terrain))
                                .or_else(|| self.coast_view.shown(&self.terrain)),
                            ground_ghost: crate::app::road_route::ground_ghost_of(
                                &self.route_preview,
                            )
                            .or_else(|| self.leg_shaping.ghost()),
                            constraint_pick: self
                                .constraint_tool
                                .as_ref()
                                .map(|tool| tool.first.map(|first| first.point)),
                            measure: self.measure_tool.as_ref().map(|tool| tool.view()),
                            light_place: (self.tool == Tool::Lighting).then_some(self.build.light),
                            piece_place: self
                                .placing
                                .as_ref()
                                .map(|placing| {
                                    self.place
                                        .item(placing.piece)
                                        .map_or(placing.piece, |item| item.name())
                                })
                                .or(self.transit.placing_station.as_ref().map(|_| "Station")),
                            pull: self.pull_tool.is_some(),
                            face_tool: self.face_tool.as_ref().map(|tool| tool.kind),
                            guide_tool: self.guide_tool,
                            road_tool: match self.hedge_tool {
                                Some(_) => Some(crate::app::hedge::hedge_drawing()),
                                None => self.road_tool.map(|_| {
                                    let mut drawing = self
                                        .road_draw
                                        .drawing(&self.road_options, &self.road_lines);
                                    drawing.shape_leg = self.leg_shaping.offered();
                                    drawing
                                }),
                            },
                            utility_line: self
                                .utility_line
                                .as_deref()
                                .filter(|_| self.road_tool.is_none()),
                            transit_line: if self.transit.ferry.on {
                                self.transit.ferry.view.as_ref()
                            } else {
                                self.transit.view.as_ref()
                            },
                            clearances: self.clearances.as_ref().map(|cache| &cache.clearances),
                            section: self.section,
                            spline_editing,
                            track_join,
                            route,
                            lane_lines: self.lane_lines.view(),
                            floor_plan,
                            sketch,
                            plugin_mouse,
                            plugin_drawings,
                            plugin_handles,
                            play_camera: match sequence
                                .filter(|_| !self.sequencer.own_view)
                                .and_then(|p| p.camera)
                            {
                                Some(shot) => Some(crate::viewport::PlayCamera {
                                    shown: axcenity_script::CameraView {
                                        position: shot.position,
                                        orientation: shot.orientation,
                                        field_of_view: shot.field_of_view,
                                    },
                                    holds: true,
                                    through: shot.camera,
                                    shake_at: sequence.and_then(|p| p.shown_at()),
                                }),
                                None => self.play.as_ref().map(|session| {
                                    let (position, orientation) = self.viewport.camera_view();
                                    crate::viewport::PlayCamera {
                                        shown: session.shown_camera(axcenity_script::CameraState {
                                            position,
                                            orientation,
                                        }),
                                        holds: session.holds_camera(),
                                        through: session.looks_through(),
                                        shake_at: Some(session.clock()),
                                    }
                                }),
                            },
                            // A LocalScript's change lasts until Stop; else
                            // the game's own settings, if Play uses them.
                            graphics: self
                                .play
                                .as_ref()
                                .and_then(|play| play.graphics().or(self.play_graphics.as_ref()))
                                .unwrap_or(&self.graphics),
                            others: &others,
                        },
                    )
                }
                // Can't happen: main.rs always picks the wgpu renderer.
                None => {
                    ui.label(tr("The viewport needs the wgpu renderer."));
                    Default::default()
                }
            })
            .inner;
        self.swap_play_effects();
        if !has_sequence {
            self.look_through_after_drawing();
        }
        if let Some(rect) = self.viewport_rect {
            if !has_sequence {
                self.look_through_banner(&ctx, rect);
                self.light_bar(&ctx, rect);
            } else {
                self.sequence_change_frame(&ctx, rect);
            }
            if !has_sequence {
                self.surface_brush_viewport(&ctx, rect);
                self.material_dropper_viewport(&ctx, rect, ui.layer_id());
                self.photo_match_viewport(&ctx, rect);
            }
            if !self.playing()
                && !has_sequence
                && let Some(stroke) = crate::weather_inspector::viewport_paint_and_overlay(
                    &ctx,
                    rect,
                    self.viewport.editing_view(rect),
                    &self.world,
                    &self.assets,
                    &self.weather_ui.brush,
                )
            {
                if let Some(new_mask) = stroke.mask {
                    let weather_id =
                        crate::weather_inspector::find_weather(&self.world).or_else(|| {
                            let id = self.world.create(ClassName::Weather).ok()?;
                            self.world
                                .set_parent(id, Some(self.world.lighting()))
                                .ok()?;
                            Some(id)
                        });
                    if let Some(id) = weather_id {
                        self.apply(
                            id,
                            properties::Edit::Property("SurfaceMask", Value::String(new_mask)),
                        );
                    }
                }
                // The parts the brush touched take its Interior or
                // Exterior (or Auto, erasing) as one undoable step.
                if !stroke.parts.is_empty() {
                    let before = self.world.clone();
                    for (id, item) in &stroke.parts {
                        let _ = self.world.set_property(
                            *id,
                            "WeatherSurface",
                            Value::EnumItem(axcenity_core::EnumItem {
                                enum_name: "WeatherSurface".to_owned(),
                                item: (*item).to_owned(),
                            }),
                        );
                    }
                    self.history.record_world(
                        &mut self.world,
                        "Paint Weather Surface".to_owned(),
                        before,
                    );
                }
                ctx.request_repaint();
            }
            let play_cpu = self
                .play
                .as_ref()
                .and_then(|play| play.cost())
                .map_or(std::time::Duration::ZERO, |cost| cost.total);
            if !self.drawing_game_window {
                // In Play, in its strip above the game's picture.
                let strip = self.play_bar_strip(rect.width());
                let bar = rect.with_min_y(rect.top() - strip);
                self.viewport_bar(&ctx, bar, ui.layer_id().order, output.render, play_cpu);
            }
        }
        if let Some(render) = output.render {
            self.profiler.record_render(render);
            self.profiler
                .record_setup(&self.graphics, self.viewport.pixel_size());
            self.last_drawn = Some(super::mcp::LastDrawn {
                cost: render,
                at: std::time::Instant::now(),
                size: self.viewport.pixel_size(),
                playing: self.play.is_some(),
            });
        }
        self.profiler.record_shader_errors(&output.shader_errors);
        for error in output.shader_errors.drain(..) {
            self.output.error(error.to_string());
        }
        output
    }

    /// A script's dock tab (see `scripts.rs`): Code/Blocks for a Script or
    /// LocalScript, then its code or blocks. `id` is its tab's id.
    pub(in crate::app) fn script_pane(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(path) = self.tabs.path_of(id).map(str::to_owned) else {
            return;
        };
        let ctx = ui.ctx().clone();
        let palette = theme::palette(&ctx);
        // Clicking or typing in a tab makes it the script used last.
        if ui.ui_contains_pointer() && ctx.input(|input| input.pointer.any_pressed()) {
            self.tabs.activate(id);
        }
        // Scripts and LocalScripts switch between Code, Blocks and Graph here.
        let graph = self.project.as_ref().is_some_and(|project| {
            project
                .block_scripts
                .iter()
                .any(|document| document.path == path && document.script.graph.shown)
        });
        if axcenity_project::switched_script_path(&path).is_some() {
            let view = if !axcenity_project::is_block_script(&path) {
                scripts::ScriptView::Code
            } else if graph {
                scripts::ScriptView::Graph
            } else {
                scripts::ScriptView::Blocks
            };
            let playing = self.playing();
            let switch = egui::Panel::top(egui::Id::new(("script mode", id)))
                .frame(
                    egui::Frame::new()
                        .fill(palette.panel)
                        .inner_margin(egui::Margin::symmetric(10, 5)),
                )
                .show(ui, |ui| scripts::mode_bar(ui, view, !playing))
                .inner;
            if let Some(view) = switch {
                self.switch_script_view(&path, view);
                ctx.request_repaint();
                return;
            }
        }
        // Paused in this script: where, the locals, watches, Continue and
        // the steps.
        if let Some(pause) = self.tabs.paused.clone().filter(|pause| pause.path == path) {
            let watches = &mut self.watches;
            let resume = egui::Panel::bottom(egui::Id::new(("paused", id)))
                .resizable(true)
                .default_size(180.0)
                .min_size(80.0)
                .frame(
                    egui::Frame::new()
                        .fill(palette.panel)
                        .inner_margin(egui::Margin::symmetric(10, 6)),
                )
                .show(ui, |ui| paused_panel(ui, &pause, watches))
                .inner;
            if self.watches.is_stale() {
                self.evaluate_watches();
            }
            if let Some(how) = resume {
                self.resume_play(how);
            }
        }

        if axcenity_project::is_block_script(&path) {
            let mut changed = false;
            let folder = self.project.as_ref().map(|project| project.folder.clone());
            let animation = &mut self.animation;
            let mut objects = block_objects(&self.world, |controller| match &folder {
                Some(folder) => animation.controller_names(folder, controller),
                None => Vec::new(),
            });
            if let Some(folder) = &folder {
                self.add_table_names(folder, &mut objects);
            }
            if ui.rect_contains_pointer(ui.max_rect()) {
                self.block_tab_pointer = Some(path.clone());
            }
            // Collaborate: someone else is editing it, so it's shown as is.
            let locked_by = self
                .team
                .as_ref()
                .and_then(|team| team.editing_elsewhere(&path));
            // An edit is over once nothing is held or typed (`BlockUndo`).
            let busy =
                ctx.egui_wants_keyboard_input() || ctx.input(|input| input.pointer.any_down());
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    if let Some(document) = self.project.as_mut().and_then(|project| {
                        project
                            .block_scripts
                            .iter_mut()
                            .find(|document| document.path == path)
                    }) {
                        if let Some(who) = &locked_by {
                            crate::scripts::locked_banner(ui, who);
                        }
                        let before = document.script.clone();
                        let context = block_editor::BlockContext {
                            key: &path,
                            client: axcenity_project::script_class(&path) == ClassName::LocalScript,
                            highlighted: document.highlighted,
                            objects: &objects,
                        };
                        changed = if graph {
                            block_editor::show_graph(ui, &mut document.script, context)
                        } else {
                            block_editor::show(ui, &mut document.script, context)
                        };
                        if changed && locked_by.is_some() {
                            document.script = before.clone();
                            changed = false;
                        }
                        if changed {
                            document.highlighted = None;
                        }
                        document.undo.track(before, &document.script, busy);
                    }
                });
            if changed {
                self.update_block_lua(&path);
            }
            return;
        }

        let stylesheet = axcenity_project::is_stylesheet(&path);
        let previous_source = stylesheet
            .then(|| self.tabs.get(&path).map(|tab| tab.text.clone()))
            .flatten();
        self.tabs.server = self.luau.note();
        egui::CentralPanel::default().show(ui, |ui| self.tabs.show(ui, &path, &self.world));
        match self.tabs.server_request.take() {
            Some(crate::scripts::ServerRequest::Download) => self.luau.start_download(),
            Some(crate::scripts::ServerRequest::Dismiss) => self.luau.offer_dismissed = true,
            None => {}
        }
        if let Some(definition) = self.tabs.take_definition() {
            self.go_to_definition(&ctx, definition);
        }
        if let Some(previous_source) = previous_source {
            let current_source = self
                .tabs
                .get(&path)
                .map(|tab| tab.text.clone())
                .unwrap_or_default();
            if current_source != previous_source {
                self.refresh_stylesheet(&path, &current_source);
                ctx.request_repaint();
            }
        }
    }
}

/// "▍ Paul is changing Transparency", the bar in their colour.
fn changing_bar(ui: &mut egui::Ui, name: &str, color: egui::Color32, field: &str) {
    let palette = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (bar, _) = ui.allocate_exact_size(egui::vec2(3.0, 16.0), egui::Sense::hover());
        ui.painter().rect_filled(bar, 1.5, color);
        ui.add(
            egui::Label::new(
                egui::RichText::new(format!("{name} is changing {field}")).color(palette.text_weak),
            )
            .truncate(),
        );
    });
}

/// The Screen `id` is, or is inside.
fn screen_of(world: &World, mut id: InstanceId) -> Option<InstanceId> {
    loop {
        let instance = world.get(id)?;
        if instance.class() == ClassName::ScreenGui {
            return Some(id);
        }
        id = instance.parent()?;
    }
}
