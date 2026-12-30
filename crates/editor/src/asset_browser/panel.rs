//! Drawing the Assets panel: the toolbar (chips, Source menu, search and
//! buttons), the tiles or list grouped by source, item menus, and the
//! dialogs they open. The browser's state, scanning and file operations are
//! in `asset_browser.rs`.

use super::*;
use axcenity_locale::{tr, tr_args};

impl AssetBrowser {
    /// Draws the panel. `can_edit` is false during Play, and `can_save` is
    /// true when something that can be a prefab is selected. With
    /// `picking`, a click on a prop or model picks it ([`Picking`]).
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        can_edit: bool,
        can_save: bool,
        picking: Option<&Picking>,
    ) -> Option<BrowserAction> {
        let mut action = None;
        let size_memory = egui::Id::new(TILE_SIZE_MEMORY);
        if let Some(index) = ui.data_mut(|data| data.get_persisted::<usize>(size_memory)) {
            self.tile_size = TileSize::ALL.get(index).copied().unwrap_or_default();
        }
        let layout_memory = egui::Id::new(SOURCE_LAYOUT_MEMORY);
        if let Some(index) = ui.data_mut(|data| data.get_persisted::<usize>(layout_memory)) {
            self.source_layout = SourceLayout::ALL.get(index).copied().unwrap_or_default();
        }
        self.thumbnails.poll(ui.ctx());
        self.global_thumbnails.poll(ui.ctx());
        for library in &mut self.libraries {
            library.thumbnails.poll(ui.ctx());
        }
        self.pictures.poll(ui.ctx());
        let width = ui.available_width();
        if width >= ONE_ROW_FROM {
            // Everything on one row: the chips, then the rest at the right.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                self.chips(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if let Some(done) = self.buttons(ui, can_edit, can_save, true) {
                        action = Some(done);
                    }
                    self.refresh_button(ui);
                    self.tile_size_control(ui);
                    widgets::search_field(ui, &mut self.search, tr("Search assets"), 170.0);
                });
            });
        } else {
            // The search on its own row, with the buttons beside it when
            // there's room, and the chips wrapping under it.
            let buttons_beside = width >= BUTTONS_BESIDE_FROM;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let search_width = if buttons_beside {
                    200.0
                } else {
                    // The width is the text's: the field adds its margins
                    // (for the magnifying glass and the clear button).
                    ui.available_width()
                        - ui.spacing().interact_size.y
                        - 6.0
                        - widgets::SEARCH_FIELD_MARGINS
                        - TILE_SIZE_CONTROL
                };
                widgets::search_field(ui, &mut self.search, tr("Search assets"), search_width);
                self.tile_size_control(ui);
                self.refresh_button(ui);
                if buttons_beside {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(done) = self.buttons(ui, can_edit, can_save, true) {
                            action = Some(done);
                        }
                    });
                }
            });
            ui.add_space(2.0);
            responsive::toolbar(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                self.chips(ui);
            });
            if !buttons_beside {
                ui.add_space(2.0);
                responsive::toolbar(ui, |ui| {
                    if let Some(done) = self.buttons(ui, can_edit, can_save, false) {
                        action = Some(done);
                    }
                });
            }
        }
        ui.add_space(4.0);
        widgets::divider(ui);
        ui.add_space(4.0);
        if let Some(done) = self.organize_row(ui, can_edit) {
            action = Some(done);
        }

        let search = self.search.trim().to_lowercase();
        let base_entries: Vec<AssetEntry> = self
            .entries()
            .into_iter()
            .filter(|entry| {
                self.category.holds(entry.kind)
                    || (self.category == Category::Particles && is_effect(&entry.path))
            })
            .filter(|entry| self.category != Category::Global || self.is_global(&entry.path))
            .filter(|entry| {
                // A source's name finds its assets too ("poly haven").
                search.is_empty()
                    || search_matches(entry, &search)
                    || self
                        .origins
                        .of(entry)
                        .label()
                        .to_lowercase()
                        .contains(&search)
            })
            .filter(|entry| {
                !self.unused_only
                    || self
                        .unused
                        .as_ref()
                        .is_some_and(|unused| unused.contains(&entry.path))
            })
            .collect();
        if !self.flat {
            self.source_bar(ui, &base_entries);
        }
        let entries: Vec<AssetEntry> = base_entries
            .into_iter()
            .filter(|entry| {
                self.source_filter
                    .as_ref()
                    .is_none_or(|origin| self.origins.of(entry) == *origin)
            })
            .collect();
        if self.unused_only && self.unused.is_none() && action.is_none() {
            // Worked out again after each change; nothing shows meanwhile.
            let candidates: Vec<String> = self
                .files
                .iter()
                .filter(|entry| entry.kind != AssetKind::Prop)
                .filter(|entry| !axcenity_project::is_model_part(&entry.path))
                .map(|entry| entry.path.clone())
                .collect();
            self.unused = Some(HashSet::new());
            action = Some(BrowserAction::FindUnused(candidates));
        }
        // If a custom folder is open, clear it if it no longer exists on disk.
        if let Some(open_dir) = &self.open_custom_folder
            && !self.custom_folders.iter().any(|f| f == open_dir)
        {
            self.open_custom_folder = None;
        }
        // Filter entries to the open custom folder when not searching.
        let mut entries = entries;
        if let Some(open_dir) = self.open_custom_folder.clone()
            && search.is_empty()
        {
            let prefix = format!("{open_dir}/");
            entries.retain(|entry| entry.path.starts_with(&prefix));
        }
        let packages = packages::packages(&self.files_and_shared());
        // A folder that's gone (deleted, or another project) closes.
        let open = self.open_package.as_ref().and_then(|name| {
            packages
                .iter()
                .find(|package| package.name.eq_ignore_ascii_case(name))
        });
        if open.is_none() {
            self.open_package = None;
        }
        // Hidden folders' assets stay out (`folder_view.rs`).
        let open_dir = self.open_folder_path(&packages);
        entries.retain(|entry| !self.hides_asset(&entry.path, &packages, open_dir.as_deref()));
        if search.is_empty() {
            self.favorites_row(ui, &packages);
        }
        let in_folder = (open.is_some() || self.open_custom_folder.is_some()) && search.is_empty();
        let searching = !search.is_empty() || self.unused_only;
        let shown = if self.flat || self.source_layout == SourceLayout::Tabbed {
            shown(entries, &packages, open, searching)
        } else {
            grouped(entries, &packages, open, searching, &self.origins)
        };
        if let Some(open_dir) = self.open_custom_folder.clone()
            && search.is_empty()
        {
            let palette = theme::palette(ui.ctx());
            ui.horizontal(|ui| {
                if ui
                    .add(widgets::button(
                        widgets::Role::Ghost,
                        Some(icons::ARROW_LEFT),
                        tr("All"),
                        &palette,
                    ))
                    .clicked()
                {
                    self.open_custom_folder = None;
                }
                ui.label(
                    egui::RichText::new(format!("{} {open_dir}", icons::FOLDER_OPEN))
                        .strong()
                        .color(palette.text),
                );
                self.favorite_star(ui, &open_dir);
            });
            ui.add_space(4.0);
        } else if search.is_empty() && open.is_none() {
            // Show custom folders matching this category (with drag-and-drop to move assets into them).
            let visible_folders: Vec<String> = self
                .custom_folders
                .iter()
                .filter(|dir| self.category.lists_folder(dir))
                .filter(|dir| {
                    self.show_hidden
                        || !(self.folder_view.is_hidden(dir) || self.folder_view.hides(dir, None))
                })
                .filter(|dir| {
                    // Don't duplicate the folders shown as folder tiles, or
                    // the folders inside them (a model's `textures`, each
                    // garment's folder in a character's).
                    !packages.iter().any(|package| package.covers(dir))
                        && !(dir.eq_ignore_ascii_case("assets/characters")
                            && packages.iter().any(|package| package.character))
                })
                .cloned()
                .collect();
            let hidden = self.hidden_count(&packages);
            if !visible_folders.is_empty() || hidden > 0 || self.show_hidden {
                let palette = theme::palette(ui.ctx());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                    for dir in visible_folders {
                        let label = dir.rsplit('/').next().unwrap_or(&dir);
                        // A hidden one (shown by Show hidden) is dimmed.
                        let is_hidden = self.folder_view.is_hidden(&dir);
                        let (role, icon) = if is_hidden {
                            (widgets::Role::Ghost, icons::EYE_SLASH)
                        } else {
                            (widgets::Role::Secondary, icons::FOLDER)
                        };
                        let resp = ui
                            .add(widgets::button(role, Some(icon), label, &palette))
                            .on_hover_text(tr_args(
                                "Open folder `{dir}` (or drop an asset here to move it). \
                                 Right-click to add it to Favorites or hide it.",
                                &[("dir", &dir)],
                            ));
                        if resp.clicked() {
                            self.open_custom_folder = Some(dir.clone());
                        }
                        resp.context_menu(|ui| self.folder_menu(ui, &dir));
                        if resp.dnd_hover_payload::<AssetPayload>().is_some() {
                            ui.painter().rect_stroke(
                                resp.rect,
                                theme::radius::CONTROL,
                                egui::Stroke::new(2.0, palette.accent),
                                egui::StrokeKind::Outside,
                            );
                        }
                        if let Some(payload) = resp.dnd_release_payload::<AssetPayload>() {
                            let file_name =
                                payload.0.path.rsplit('/').next().unwrap_or(&payload.0.path);
                            let to = format!("{dir}/{file_name}");
                            if to != payload.0.path {
                                action = Some(BrowserAction::RenameAsset {
                                    from: payload.0.path.clone(),
                                    to,
                                });
                            }
                        }
                    }
                    self.show_hidden_button(ui, hidden);
                });
                ui.add_space(4.0);
            }
        }
        if let Some(package) = open
            && search.is_empty()
            && self.folder_header(ui, package)
        {
            self.open_package = None;
        }
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                if shown.is_empty() {
                    let (title, sentence) = if in_folder {
                        (
                            tr("Empty folder"),
                            tr("Nothing of this kind in this folder."),
                        )
                    } else if search.is_empty() && self.source_filter.is_some() {
                        (
                            tr("Nothing from here"),
                            tr(
                                "No asset of this kind came from this source. Pick All sources \
                             in the Source menu to see the rest.",
                            ),
                        )
                    } else if search.is_empty() && self.category == Category::Global {
                        (
                            tr("No global assets"),
                            tr(
                                "Right-click an asset and tick Global asset to use it in every \
                             project.",
                            ),
                        )
                    } else if search.is_empty() {
                        (
                            tr("No assets yet"),
                            tr("Import files, or copy them into the project's assets folder."),
                        )
                    } else {
                        (tr("No matches"), tr("No asset's path has that in it."))
                    };
                    let icon = if search.is_empty() {
                        icons::FOLDER_DASHED
                    } else {
                        icons::MAGNIFYING_GLASS
                    };
                    widgets::empty_state(ui, icon, title, sentence, None);
                    return;
                }
                // A readable list in a narrow column, tiles where there's
                // room or when they're Large.
                let list = ui.available_width() < LIST_BELOW && self.tile_size != TileSize::Large;
                for block in shown {
                    if let Some(origin) = &block.origin {
                        let open = !self.folded.contains(origin);
                        if self.source_heading(ui, origin, block.items.len(), open) {
                            if open {
                                self.folded.insert(origin.clone());
                            } else {
                                self.folded.remove(origin);
                            }
                        }
                        if !open {
                            continue;
                        }
                    } else if let Some(heading) = &block.heading {
                        ui.add_space(4.0);
                        widgets::section_label(ui, heading);
                        ui.add_space(2.0);
                    }
                    let items = |ui: &mut egui::Ui| {
                        for item in block.items {
                            let entry = match item {
                                Shown::Asset(entry) => entry,
                                Shown::Folder(package) => {
                                    let (opened, menu) =
                                        self.folder_item(ui, &package, can_edit, list);
                                    if opened {
                                        self.open_package = Some(package.name.clone());
                                    }
                                    if let Some(done) = self.follow_menu(menu) {
                                        action = Some(done);
                                    }
                                    continue;
                                }
                            };
                            // A many-object file's objects, when unfolded, follow it.
                            let unfolded = self.unfolded_objects(&entry);
                            for entry in std::iter::once(entry).chain(unfolded) {
                                let (place, pick, menu) =
                                    self.item(ui, &entry, can_edit, list, picking);
                                if pick {
                                    action = Some(BrowserAction::Pick(entry.clone()));
                                } else if place {
                                    action = Some(BrowserAction::Place(entry.clone()));
                                }
                                if let Some(done) = self.follow_menu(menu) {
                                    action = Some(done);
                                }
                            }
                        }
                    };
                    if list {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            items(ui);
                        });
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                            items(ui);
                        });
                    }
                }
            });
        if let Some(done) = self.asset_dialog(ui.ctx()) {
            action = Some(done);
        }
        let index = self.tile_size.index();
        ui.data_mut(|data| data.insert_persisted(size_memory, index));
        action
    }

    /// S, M and L: how big the tiles are, beside the search.
    fn tile_size_control(&mut self, ui: &mut egui::Ui) {
        widgets::segmented_tips(
            ui,
            &mut self.tile_size,
            &[
                (TileSize::Small, None, "S"),
                (TileSize::Medium, None, "M"),
                (TileSize::Large, None, "L"),
            ],
            &[
                tr("Small tiles: more at once"),
                tr("Medium tiles"),
                tr("Large tiles: see models' detail, as tiles even in a narrow column"),
            ],
        );
    }

    /// Opens Rename or Move… for the project file at `path`, such as the
    /// code of a script inside an object, which has no tile here.
    pub fn start_move(&mut self, path: String) {
        self.dialog = Some(AssetDialog::Move {
            to: path.clone(),
            from: path,
        });
    }

    /// Does what a tile's right-click menu asked for, or opens its dialog.
    pub(super) fn follow_menu(&mut self, menu: Option<ItemMenu>) -> Option<BrowserAction> {
        match menu? {
            ItemMenu::Global { path, global } => {
                let (error, text) = match self.set_global(&path, global) {
                    Ok(text) => (false, text),
                    Err(problem) => (true, format!("Global assets: {problem}")),
                };
                return Some(BrowserAction::Notice { error, text });
            }
            ItemMenu::Rename { path, name } => {
                self.dialog = Some(AssetDialog::Rename {
                    path,
                    name,
                    error: None,
                });
            }
            ItemMenu::NewVariant { path } => {
                return Some(BrowserAction::NewVariant { path });
            }
            ItemMenu::FitsFace { path, fits } => {
                return Some(BrowserAction::PrefabFits { path, fits });
            }
            ItemMenu::Duplicate { path } => {
                return Some(BrowserAction::DuplicatePrefab { path });
            }
            ItemMenu::Delete { name, paths } => {
                let files = self.files_to_delete(&paths);
                if files.is_empty() {
                    return Some(BrowserAction::Notice {
                        error: true,
                        text: tr_args(
                            "Could not delete {name}: its files aren't there.",
                            &[("name", &name)],
                        ),
                    });
                }
                self.dialog = Some(AssetDialog::Delete {
                    name,
                    global: paths.iter().any(|path| self.is_global(path)),
                    files,
                });
            }
            ItemMenu::ExportPackage { name, paths } => {
                return Some(BrowserAction::ExportPackage { name, paths });
            }
            ItemMenu::EditMaterial { path } => return Some(BrowserAction::EditMaterial(path)),
            ItemMenu::EditModel { path } => return Some(BrowserAction::EditModel(path)),
            ItemMenu::EditTree { path } => return Some(BrowserAction::EditTree(path)),
            ItemMenu::EditInBlender { path } => return Some(BrowserAction::EditInBlender(path)),
            ItemMenu::FindReferences { path } => return Some(BrowserAction::FindReferences(path)),
            ItemMenu::Plugin {
                plugin,
                action,
                path,
            } => {
                return Some(BrowserAction::PluginAction {
                    plugin,
                    action,
                    path,
                });
            }
            ItemMenu::ImportPreset { path, preset } => {
                return Some(BrowserAction::SetImportPreset { path, preset });
            }
            ItemMenu::View { path } => return Some(BrowserAction::View(path)),
            ItemMenu::Move { path } => {
                self.dialog = Some(AssetDialog::Move {
                    to: path.clone(),
                    from: path,
                });
            }
        }
        None
    }

    /// The project files deleting the assets at `paths` removes: each one's
    /// own files (see `global_assets::own_files`: a model's folder and its
    /// clips, a texture set's folder, or the one file), sorted.
    pub fn files_to_delete(&self, paths: &[String]) -> Vec<String> {
        let Some(folder) = &self.folder else {
            return Vec::new();
        };
        let files: BTreeSet<String> = paths
            .iter()
            .flat_map(|path| global_assets::own_files(folder, path))
            .collect();
        files.into_iter().collect()
    }

    /// A click on the asset at `path`: picks only it, or with `adding`
    /// (Ctrl or Cmd held) picks or unpicks it along with the others.
    pub(super) fn pick_click(&mut self, path: &str, adding: bool) {
        match self.picked.iter().position(|picked| picked == path) {
            Some(at) if adding => {
                self.picked.remove(at);
            }
            None if adding => self.picked.push(path.to_owned()),
            _ => self.picked = vec![path.to_owned()],
        }
    }

    /// The "Global asset" checkbox of the asset at `path`'s right-click
    /// menu. Off while there's no folder for global assets.
    pub(crate) fn global_checkbox(&self, ui: &mut egui::Ui, path: &str) -> Option<ItemMenu> {
        let mut global = self.is_global(path);
        let response = ui
            .add_enabled(
                self.library.is_some() && self.folder.is_some(),
                egui::Checkbox::new(
                    &mut global,
                    theme::with_icon(icons::GLOBE, tr("Global asset")),
                ),
            )
            .on_hover_text(if global {
                tr("Untick to take it out of global assets. Projects that used it keep their copy.")
            } else {
                tr(
                    "Tick to use it in every project. It's copied into a project the first time \
                 it's used there.",
                )
            })
            .on_disabled_hover_text(tr("There's no folder for global assets on this computer."));
        if response.changed() {
            ui.close();
            return Some(ItemMenu::Global {
                path: path.to_owned(),
                global,
            });
        }
        None
    }

    /// A prefab tile's **Fits the face it's dropped on** checkbox (tool
    /// comparison stage 7b; `app/fit_to_face.rs`).
    fn fits_face_checkbox(&self, ui: &mut egui::Ui, path: &str) -> Option<ItemMenu> {
        let text = self
            .folder
            .as_ref()
            .and_then(|folder| std::fs::read_to_string(folder.join(path)).ok())?;
        let mut fits = crate::app::prefab_fits(&text);
        let response = ui
            .checkbox(
                &mut fits,
                theme::with_icon(icons::FRAME_CORNERS, tr("Fits the face it's dropped on")),
            )
            .on_hover_text(tr(
                "Tick it for a panel, a door or a rug: dropped on a wall, floor or part, it \
                 turns flat against the face and takes its width and height (its Width, \
                 Height or Depth parameters when it has them), centred on it.",
            ));
        if response.changed() {
            ui.close();
            return Some(ItemMenu::FitsFace {
                path: path.to_owned(),
                fits,
            });
        }
        None
    }

    /// A source's section heading: its fold caret, icon, name and how many
    /// things it holds. True when clicked (to fold or unfold it).
    pub(super) fn source_heading(
        &self,
        ui: &mut egui::Ui,
        origin: &Origin,
        count: usize,
        open: bool,
    ) -> bool {
        let palette = theme::palette(ui.ctx());
        ui.add_space(4.0);
        let caret = if open {
            icons::CARET_DOWN
        } else {
            icons::CARET_RIGHT
        };
        let text = egui::RichText::new(format!(
            "{caret} {} {}  {count}",
            origin.icon(),
            origin.label()
        ))
        .size(theme::type_scale::SMALL)
        .color(palette.text_secondary);
        let clicked = ui
            .add(egui::Label::new(text).sense(egui::Sense::click()))
            .on_hover_text(if open {
                tr_args(
                    "{hover}\nClick to fold this section.",
                    &[("hover", &origin.hover())],
                )
            } else {
                tr_args(
                    "{hover}\nClick to unfold this section.",
                    &[("hover", &origin.hover())],
                )
            })
            .clicked();
        ui.add_space(2.0);
        clicked
    }

    /// Quick source filter tabs (or linear sections indicator) plus a toggle to
    /// switch between Tabbed view and Linear list view.
    fn source_bar(&mut self, ui: &mut egui::Ui, entries: &[AssetEntry]) {
        let present = self.origins.present(entries);
        if present.is_empty() {
            return;
        }
        let palette = theme::palette(ui.ctx());
        let mut counts: std::collections::HashMap<Origin, usize> = std::collections::HashMap::new();
        for entry in entries {
            *counts.entry(self.origins.of(entry)).or_default() += 1;
        }

        let mut next_layout = self.source_layout;
        responsive::toolbar(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            if self.source_layout == SourceLayout::Tabbed {
                let all_on = self.source_filter.is_none();
                if source_tab(ui, None, tr("All"), entries.len(), all_on, &palette)
                    .on_hover_text(tr("Show assets from every source."))
                    .clicked()
                {
                    self.source_filter = None;
                }
                for origin in &present {
                    let count = counts.get(origin).copied().unwrap_or(0);
                    let on = self.source_filter.as_ref() == Some(origin);
                    if source_tab(
                        ui,
                        Some(origin.icon()),
                        &origin.label(),
                        count,
                        on,
                        &palette,
                    )
                    .on_hover_text(origin.hover())
                    .clicked()
                    {
                        self.source_filter = if on { None } else { Some(origin.clone()) };
                    }
                }
            } else {
                ui.label(
                    egui::RichText::new(theme::with_icon(
                        icons::LIST_BULLETS,
                        tr("Linear sections"),
                    ))
                    .size(theme::type_scale::SMALL)
                    .color(palette.text_secondary),
                );
                if let Some(active) = self.source_filter.clone()
                    && ui
                        .add(widgets::button(
                            widgets::Role::Ghost,
                            Some(icons::X),
                            &tr_args("Clear {active}", &[("active", &active.label())]),
                            &palette,
                        ))
                        .clicked()
                {
                    self.source_filter = None;
                }
            }

            // Segmented switcher between quick Tabs and Linear list sections.
            responsive::room_for(ui, 132.0);
            let changed = widgets::segmented(
                ui,
                &mut next_layout,
                &[
                    (SourceLayout::Tabbed, Some(icons::SQUARES_FOUR), tr("Tabs")),
                    (SourceLayout::List, Some(icons::LIST_BULLETS), tr("List")),
                ],
            );
            if changed {
                let layout_memory = egui::Id::new(SOURCE_LAYOUT_MEMORY);
                ui.data_mut(|data| data.insert_persisted(layout_memory, next_layout.index()));
            }
        });
        self.source_layout = next_layout;
        ui.add_space(4.0);
    }

    /// The Source menu: every source, or one; and whether sources show as
    /// quick tabs, stacked linear sections, or one flat grid.
    pub(super) fn source_menu(&mut self, ui: &mut egui::Ui) {
        let all = self.entries();
        let present = self.origins.present(&all);
        let selected = self
            .source_filter
            .as_ref()
            .map_or(tr("All sources").to_owned(), Origin::label);
        let mut grouped = !self.flat;
        let mut next_layout = self.source_layout;
        egui::ComboBox::from_id_salt("assets source")
            .selected_text(theme::with_icon(icons::FUNNEL, &selected))
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(self.source_filter.is_none(), tr("All sources"))
                    .clicked()
                {
                    self.source_filter = None;
                }
                for origin in present {
                    let on = self.source_filter.as_ref() == Some(&origin);
                    if ui
                        .selectable_label(on, theme::with_icon(origin.icon(), &origin.label()))
                        .on_hover_text(origin.hover())
                        .clicked()
                    {
                        self.source_filter = Some(origin);
                    }
                }
                ui.separator();
                if ui
                    .selectable_label(
                        grouped && next_layout == SourceLayout::Tabbed,
                        theme::with_icon(icons::SQUARES_FOUR, tr("Quick source tabs")),
                    )
                    .clicked()
                {
                    grouped = true;
                    next_layout = SourceLayout::Tabbed;
                }
                if ui
                    .selectable_label(
                        grouped && next_layout == SourceLayout::List,
                        theme::with_icon(icons::LIST_BULLETS, tr("Linear source sections")),
                    )
                    .clicked()
                {
                    grouped = true;
                    next_layout = SourceLayout::List;
                }
                ui.separator();
                ui.checkbox(&mut grouped, tr("Group by source"))
                    .on_hover_text(tr("Organize assets by where they came from (tabs or sections)."));
            })
            .response
            .on_hover_text(tr("Show the assets from one place: built-in, made here, imported, a Depot source or global."));
        self.flat = !grouped;
        if next_layout != self.source_layout {
            self.source_layout = next_layout;
            let layout_memory = egui::Id::new(SOURCE_LAYOUT_MEMORY);
            ui.data_mut(|data| data.insert_persisted(layout_memory, next_layout.index()));
        }
    }

    /// The category chips, which pick what's shown.
    pub(super) fn chips(&mut self, ui: &mut egui::Ui) {
        for category in Category::ALL {
            if widgets::chip(ui, category.label(), self.category == category).clicked() {
                self.category = category;
            }
        }
        if widgets::chip(ui, tr("Unused"), self.unused_only)
            .on_hover_text(tr(
                "Only the assets nothing uses: no Instance, script (by its path), material, \
                 prefab, level or data table names them.",
            ))
            .clicked()
        {
            self.unused_only = !self.unused_only;
            self.unused = None;
        }
        responsive::room_for(ui, 140.0);
        self.source_menu(ui);
    }

    /// When materials' maps lie loose in the project (a download's
    /// `_diff`, `_nor_gl`… side by side), a row offering to move each
    /// material's maps into a folder of their own, one tile each; and when
    /// an earlier Organize moved maps the project still looks for in their
    /// old place, a row offering to put them back. Both buttons ask first,
    /// listing what moves where.
    fn organize_row(&mut self, ui: &mut egui::Ui, can_edit: bool) -> Option<BrowserAction> {
        self.folder.as_ref()?;
        let mut action = None;
        if self.put_back > 0 {
            let text = match self.put_back {
                1 => tr("1 texture map was moved into a folder, but the project still looks for it in its old place.")
                    .to_owned(),
                n => tr_args(
                    "{n} texture maps were moved into folders, but the project still looks for them in their old place.",
                    &[("n", &n)],
                ),
            };
            let hover = tr(
                "Shows which files go back where before anything moves. Each goes back to \
                 where the project looks for it, with its asset ID. One undo step.",
            );
            if map_row(ui, icons::WARNING, &text, tr("Put Back…"), hover, can_edit) {
                action = Some(BrowserAction::PutBackTextureMaps);
            }
        }
        if self.loose_packs > 0 {
            let text = match self.loose_packs {
                1 => tr("1 material has its texture maps loose, beside other files.").to_owned(),
                n => tr_args(
                    "{n} materials have their texture maps loose, beside other files.",
                    &[("n", &n)],
                ),
            };
            let hover = tr(
                "Shows which files would move where before anything moves. Each material's \
                 maps go into a folder of their own with a texture set, so it shows here as \
                 one tile. Everything that uses them is changed to match, the saved world \
                 file too. One undo step.",
            );
            if map_row(
                ui,
                icons::FOLDER_SIMPLE,
                &text,
                tr("Move into Folders…"),
                hover,
                can_edit,
            ) {
                action = Some(BrowserAction::OrganizeTexturePacks);
            }
        }
        action
    }

    pub(super) fn refresh_button(&mut self, ui: &mut egui::Ui) {
        if widgets::icon_button(
            ui,
            icons::ARROW_CLOCKWISE,
            tr("Look for new files now"),
            false,
        )
        .clicked()
        {
            self.refresh();
        }
    }

    /// Import and Save prefab, added last-first when `right_to_left`, so
    /// they read the same way in either layout.
    pub(super) fn buttons(
        &mut self,
        ui: &mut egui::Ui,
        can_edit: bool,
        can_save: bool,
        right_to_left: bool,
    ) -> Option<BrowserAction> {
        let palette = theme::palette(ui.ctx());
        let mut action = None;
        let mut toolbox = false;
        let mut get_texture = |ui: &mut egui::Ui| {
            if ui
                .add_enabled(
                    self.folder.is_some(),
                    widgets::button(
                        widgets::Role::Secondary,
                        Some(icons::TOOLBOX),
                        "Depot",
                        &palette,
                    )
                    .min_size(egui::vec2(0.0, 24.0)),
                )
                .on_hover_text(tr(
                    "Find textures, skies, models and sounds on ambientCG, Poly Haven and \
                     Openverse, and get them into the project.",
                ))
                .clicked()
            {
                toolbox = true;
            }
        };
        let mut import = |ui: &mut egui::Ui| {
            if ui
                .add_enabled(
                    can_edit && self.folder.is_some(),
                    widgets::button(
                        widgets::Role::Secondary,
                        Some(icons::PLUS),
                        tr("Import"),
                        &palette,
                    )
                    .min_size(egui::vec2(0.0, 24.0)),
                )
                .on_hover_text(tr(
                    "Copy models, images, sounds or prefabs into the project's assets folder.",
                ))
                .clicked()
            {
                action = Some(BrowserAction::Import {
                    image_folder: self.category.image_folder(),
                });
            }
        };
        let save = |ui: &mut egui::Ui| {
            ui.add_enabled(
                can_edit && can_save,
                widgets::button(
                    widgets::Role::Secondary,
                    Some(icons::FLOPPY_DISK),
                    tr("Save prefab"),
                    &palette,
                )
                .min_size(egui::vec2(0.0, 24.0)),
            )
            .on_hover_text(tr(
                "Save the selected parts, Models or UI as a prefab in assets/prefabs, to place \
                 copies of from here.",
            ))
            .on_disabled_hover_text(tr("Select parts, Models or UI to save as a prefab."))
            .clicked()
        };
        let mut new_folder = false;
        let mut add_folder = |ui: &mut egui::Ui| {
            if ui
                .add_enabled(
                    can_edit && self.folder.is_some(),
                    widgets::button(
                        widgets::Role::Secondary,
                        Some(icons::FOLDER_PLUS),
                        tr("Folder"),
                        &palette,
                    )
                    .min_size(egui::vec2(0.0, 24.0)),
                )
                .on_hover_text(tr(
                    "Create a custom folder to organize textures, materials, or assets.",
                ))
                .clicked()
            {
                new_folder = true;
            }
        };
        let saved = if right_to_left {
            let saved = save(ui);
            add_folder(ui);
            import(ui);
            get_texture(ui);
            saved
        } else {
            get_texture(ui);
            import(ui);
            add_folder(ui);
            save(ui)
        };
        if new_folder {
            let parent = self
                .open_custom_folder
                .clone()
                .unwrap_or_else(|| self.category.base_folder().to_owned());
            self.dialog = Some(AssetDialog::NewFolder {
                parent,
                name: String::new(),
                error: None,
            });
        }
        if saved {
            action = Some(BrowserAction::SavePrefab);
        }
        if toolbox {
            action = Some(BrowserAction::OpenToolbox);
        }
        action
    }

    /// The rename question for a prefab tile, and the delete question for
    /// any project asset.
    pub(super) fn asset_dialog(&mut self, ctx: &egui::Context) -> Option<BrowserAction> {
        let folder = self.folder.clone();
        let dialog = self.dialog.as_mut()?;
        let mut action = None;
        let mut close = false;
        let ((), dismissed) = dialog::modal(ctx, "asset dialog", 380.0, |ui| {
            let palette = theme::palette(ui.ctx());
            match dialog {
                AssetDialog::Rename { path, name, error } => {
                    dialog::header(
                        ui,
                        icons::PENCIL_SIMPLE,
                        Tone::Question,
                        tr("Rename prefab"),
                        None,
                    );
                    ui.add(dialog::text_field(name));
                    if let Some(problem) = error {
                        ui.colored_label(palette.error, problem.as_str());
                    }
                    let picked = dialog::buttons(
                        ui,
                        &[
                            Button::cancel(),
                            Button::new(icons::CHECK, tr("Rename"), Kind::Main),
                        ],
                        Enter::FromField,
                    );
                    match picked {
                        Some(1) => match check_prefab_rename(folder.as_deref(), path, name) {
                            Ok(name) => {
                                action = Some(BrowserAction::RenamePrefab {
                                    path: path.clone(),
                                    name,
                                });
                                close = true;
                            }
                            Err(problem) => *error = Some(problem),
                        },
                        Some(_) => close = true,
                        None => {}
                    }
                }
                AssetDialog::Move { from, to } => {
                    let objects = format!("{}/", axcenity_project::OBJECTS_FOLDER);
                    let message = if from.starts_with(&objects) {
                        tr_args(
                            "A new name, or a path under {objects} to move `{from}`. Every \
                             script inside an object that runs it is changed to match, as one \
                             undo step.",
                            &[("objects", &objects), ("from", &from)],
                        )
                    } else {
                        tr_args(
                            "A new name, or a path under assets/ to move `{from}`. Every \
                             Instance, script, material, prefab, level and data table that \
                             uses it is changed to match, as one undo step.",
                            &[("from", &from)],
                        )
                    };
                    dialog::header(
                        ui,
                        icons::PENCIL_SIMPLE,
                        Tone::Question,
                        tr("Rename or move"),
                        Some(&message),
                    );
                    ui.add(dialog::text_field(to));
                    let target = to.trim();
                    // A bare name stays in its folder.
                    let target = if target.contains('/') {
                        target.to_owned()
                    } else {
                        match from.rsplit_once('/') {
                            Some((folder, _)) => format!("{folder}/{target}"),
                            None => target.to_owned(),
                        }
                    };
                    let changed = !target.is_empty() && target != *from;
                    let picked = dialog::buttons(
                        ui,
                        &[
                            Button::cancel(),
                            Button::new(icons::CHECK, tr("Rename"), Kind::Main).enabled(changed),
                        ],
                        Enter::FromField,
                    );
                    match picked {
                        Some(1) => {
                            action = Some(BrowserAction::RenameAsset {
                                from: from.clone(),
                                to: target,
                            });
                            close = true;
                        }
                        Some(_) => close = true,
                        None => {}
                    }
                }
                AssetDialog::NewFolder {
                    parent,
                    name,
                    error,
                } => {
                    let message = tr_args(
                        "Create a subfolder inside `{parent}/`.",
                        &[("parent", &parent)],
                    );
                    dialog::header(
                        ui,
                        icons::FOLDER_PLUS,
                        Tone::Question,
                        tr("New folder"),
                        Some(&message),
                    );
                    ui.add(dialog::text_field(name));
                    if let Some(problem) = error {
                        ui.colored_label(palette.error, problem.as_str());
                    }
                    let trimmed = name.trim();
                    let valid = !trimmed.is_empty()
                        && !trimmed.contains('/')
                        && !trimmed.contains('\\')
                        && !trimmed.starts_with('.');
                    let picked = dialog::buttons(
                        ui,
                        &[
                            Button::cancel(),
                            Button::new(icons::CHECK, tr("Create"), Kind::Main).enabled(valid),
                        ],
                        Enter::FromField,
                    );
                    match picked {
                        Some(1) if valid => {
                            let rel = format!("{parent}/{trimmed}");
                            if let Some(root) = &folder {
                                match std::fs::create_dir_all(root.join(&rel)) {
                                    Ok(()) => {
                                        self.open_custom_folder = Some(rel);
                                        self.scanned_at = None;
                                        close = true;
                                    }
                                    Err(err) => {
                                        *error = Some(tr_args(
                                            "Could not create folder: {err}",
                                            &[("err", &err)],
                                        ));
                                    }
                                }
                            }
                        }
                        Some(_) => close = true,
                        None => {}
                    }
                }
                AssetDialog::Delete {
                    name,
                    files,
                    global,
                } => {
                    let mut message = match files.as_slice() {
                        [only] => tr_args(
                            "This deletes `{only}` from the project.",
                            &[("only", &only)],
                        ),
                        files => tr_args(
                            "This deletes {count} files from the project.",
                            &[("count", &files.len())],
                        ),
                    };
                    message.push_str(
                        " Anything that uses it shows it as missing (File > Check Assets \
                         lists those). Undo puts the files back.",
                    );
                    if *global {
                        message.push_str(
                            " The global copy stays. Untick Global asset to take it out of \
                             every project.",
                        );
                    }
                    dialog::header(
                        ui,
                        icons::TRASH,
                        Tone::Danger,
                        &tr_args("Delete {name}?", &[("name", &name)]),
                        Some(&message),
                    );
                    if files.len() > 1 {
                        egui::ScrollArea::vertical()
                            .max_height(120.0)
                            .show(ui, |ui| {
                                for file in files.iter() {
                                    ui.label(
                                        egui::RichText::new(file)
                                            .size(theme::type_scale::SMALL)
                                            .color(palette.text_weak),
                                    );
                                }
                            });
                    }
                    let picked = dialog::buttons(
                        ui,
                        &[
                            Button::cancel(),
                            Button::new(icons::TRASH, tr("Delete"), Kind::Danger),
                        ],
                        Enter::Main,
                    );
                    match picked {
                        Some(1) => {
                            action = Some(BrowserAction::DeleteAssets {
                                name: name.clone(),
                                files: files.clone(),
                            });
                            close = true;
                        }
                        Some(_) => close = true,
                        None => {}
                    }
                }
            }
        });
        close |= dismissed;
        if close {
            self.dialog = None;
        }
        if matches!(action, Some(BrowserAction::DeleteAssets { .. })) {
            self.picked.clear();
        }
        action
    }

    /// Draws one asset: a tile, or a row of the list when `list`. The first
    /// bool is a double-click (place); the second is a pick ([`Picking`]).
    pub(super) fn item(
        &mut self,
        ui: &mut egui::Ui,
        entry: &AssetEntry,
        can_edit: bool,
        list: bool,
        picking: Option<&Picking>,
    ) -> (bool, bool, Option<ItemMenu>) {
        let (tile, picture_side) = (self.tile_size.tile(), self.tile_size.picture());
        let size = if list {
            egui::vec2(ui.available_width(), LIST_ROW)
        } else {
            tile
        };
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        crate::widgets::describe(
            &response,
            egui::WidgetType::Button,
            None,
            format!("{}, {}", entry.name, entry.kind.label()),
        );
        let id = response.id;
        let takes = picking.filter(|picking| picking.takes(entry));
        let selected = picking.is_some_and(|picking| picking.has(entry));
        let global = self.is_global(&entry.path);
        let mut hover = if let Some(picking) = takes {
            format!("{}\n{}", entry.path, picking.hover())
        } else {
            // The whole name first, for a tile whose name ends in "…".
            match entry.prop() {
                Some(prop) => format!("{}\n{}\n{}", entry.name, prop.hover, entry.kind.hover()),
                None => format!(
                    "{} ({})\n{}\n{}",
                    entry.name,
                    entry.kind.label(),
                    entry.path,
                    entry.kind.hover()
                ),
            }
        };
        if let Some((file, _)) = entry.path.split_once('#') {
            hover.push_str(&tr_args(
                "\nOne object of {file}: it places on its own.",
                &[("file", &display_name(file))],
            ));
        }
        if let Some(line) = self.source_line(objects::file_of(&entry.path)) {
            hover.push('\n');
            hover.push_str(&line);
        }
        if let Some(parent) = self.origins.parent(&entry.path) {
            hover.push_str(&tr_args(
                "\nMade from the texture set {display_name}.",
                &[("display_name", &display_name(parent))],
            ));
        }
        if let Some(library) = self.library_of(&entry.path) {
            hover.push_str(&tr_args(
                "\nFrom the asset library {library}: copied into this project the first time it's used.",
                &[("library", &library)],
            ));
        } else if global && !self.is_local(&entry.path) {
            hover.push_str("\nGlobal asset: copied into this project the first time it's used.");
        } else if global {
            hover.push_str("\nGlobal asset: in every project.");
        }
        // Only tiles on screen ask for their thumbnail, so a long list
        // loads what's visible first.
        // A model, prefab or prop shows a picture drawn in 3D (`pictures.rs`).
        let thumbnail = if !ui.is_rect_visible(rect) {
            None
        } else if matches!(
            entry.kind,
            AssetKind::Image
                | AssetKind::Texture
                | AssetKind::TextureSet
                | AssetKind::Material
                | AssetKind::Particle
                | AssetKind::Sky
        ) {
            self.thumbnail_of(ui.ctx(), entry)
        } else if look::in_3d(entry.kind) {
            self.picture_of(ui.ctx(), entry)
        } else {
            None
        };
        let in_3d = look::in_3d(entry.kind);
        // A 3D asset whose picture couldn't be drawn says why.
        let broken = (in_3d && thumbnail.is_none() && ui.is_rect_visible(rect))
            .then(|| self.picture_failed(entry))
            .flatten();
        if let Some(why) = &broken {
            hover.push_str(&tr_args(
                "\nIts picture couldn't be drawn: {why}",
                &[("why", why)],
            ));
        }
        // Space over a 3D tile opens it in Quick Look (and closes it again).
        if in_3d
            && response.hovered()
            && !ui.ctx().egui_wants_keyboard_input()
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Space))
        {
            self.quick_look(entry);
        }
        // A 3D asset's tooltip shows it live, turning (`look.rs`), unless
        // Quick Look is open; a picture's shows it larger, to see the whole
        // texture.
        let live = in_3d && !self.look.quick_open();
        let response = match (&thumbnail, self.render_state.clone(), self.look_at(entry)) {
            (_, Some(render_state), Some(shown)) if live => {
                let fit = self.pictures.fit(&shown.root, &shown.path);
                let look = &mut self.look;
                response.on_hover_ui(|ui| {
                    look.set_fit(fit);
                    look.show(ui.ctx(), &render_state, &shown);
                    if look.ready_to_draw() {
                        look.hover_view(ui, &render_state);
                    } else if let Some(texture) = &thumbnail {
                        ui.add(
                            egui::Image::new(texture).max_size(egui::Vec2::splat(look::HOVER_SIDE)),
                        );
                    }
                    ui.label(hover);
                    ui.weak(tr("Press Space for Quick Look, to turn it round yourself."));
                })
            }
            (Some(texture), _, _) => response.on_hover_ui(|ui| {
                ui.add(egui::Image::new(texture).max_size(egui::Vec2::splat(HOVER_PICTURE)));
                ui.label(hover);
            }),
            (None, _, _) => response.on_hover_text(hover),
        };
        if can_edit && response.drag_started() {
            egui::DragAndDrop::set_payload(ui.ctx(), AssetPayload(entry.clone()));
        }
        let palette = theme::palette(ui.ctx());
        let hover = theme::ease(
            ui.ctx(),
            id.with("hover"),
            response.hovered() || response.dragged(),
        );
        let painter = ui.painter();
        painter.rect_filled(rect, 6.0, palette.control_hover.gamma_multiply(hover));
        let picked = self.picked.contains(&entry.path);
        if picked {
            painter.rect_filled(rect, 6.0, palette.control_active);
        }
        if response.has_focus() || selected || picked {
            painter.rect_stroke(
                rect,
                6.0,
                egui::Stroke::new(1.0_f32, palette.accent),
                egui::StrokeKind::Inside,
            );
        }
        let picture = if list {
            egui::Rect::from_center_size(
                egui::pos2(rect.min.x + 6.0 + LIST_PICTURE / 2.0, rect.center().y),
                egui::vec2(LIST_PICTURE, LIST_PICTURE),
            )
        } else {
            egui::Rect::from_center_size(
                egui::pos2(rect.center().x, rect.min.y + 6.0 + picture_side / 2.0),
                egui::vec2(picture_side, picture_side),
            )
        };
        self.paint_picture(ui, picture, entry, thumbnail.as_ref());
        if global {
            global_badge(ui, picture);
        }
        if broken.is_some() {
            broken_badge(ui, picture);
        }
        if !list {
            kind_badge(ui, picture, entry.kind);
        }
        // A model file of several objects says how many on a badge of its
        // own, which unfolds them. Its click isn't the tile's, so placing
        // the whole file never unfolds it.
        let file_of_object = entry.path.split_once('#').map(|(file, _)| file);
        if entry.kind == AssetKind::Model
            && file_of_object.is_none()
            && ui.is_rect_visible(rect)
            && let Some(root) = self.root_of(entry)
        {
            let count = self
                .objects
                .of(self.generation, &root.join(&entry.path), &entry.path)
                .len();
            let open = self.objects.is_unfolded(&entry.path);
            if count > 0 && objects_badge(ui, picture, id.with("objects"), count, open) {
                self.objects.toggle(&entry.path);
            }
        }
        // An object's tile names its file under its own name, quietly.
        let file_name = file_of_object.map(|file| file.rsplit('/').next().unwrap_or(file));
        let text_color = if response.hovered() {
            palette.text_strong
        } else {
            palette.text
        };
        if list {
            // The kind at the right when there's room, then the name in
            // what's left, ending in "…" if it's too long.
            let mut name_right = rect.max.x - 6.0;
            if rect.width() >= 200.0 {
                let kind = ui.painter().text(
                    rect.right_center() - egui::vec2(8.0, 0.0),
                    egui::Align2::RIGHT_CENTER,
                    file_name.unwrap_or(entry.kind.label()),
                    egui::FontId::proportional(theme::type_scale::SMALL),
                    palette.text_weak,
                );
                name_right = kind.min.x - 8.0;
            }
            let left = picture.max.x + 8.0;
            let galley = widgets::elided(
                ui,
                entry.name.clone(),
                egui::FontId::proportional(theme::type_scale::BODY),
                text_color,
                (name_right - left).max(1.0),
                1,
            );
            ui.painter().galley(
                egui::pos2(left, rect.center().y - galley.size().y / 2.0),
                galley,
                text_color,
            );
        } else {
            // Long names show two lines, broken between words (and
            // CamelCase humps), then "…"; the tooltip has the whole name.
            let galley = widgets::elided_name(
                ui,
                &entry.name,
                egui::FontId::proportional(theme::type_scale::SMALL),
                text_color,
                tile.x - 8.0,
                if file_name.is_some() { 1 } else { 2 },
            );
            let below = picture.max.y + 5.0 + galley.size().y;
            ui.painter().galley(
                egui::pos2(rect.center().x, picture.max.y + 5.0),
                galley,
                text_color,
            );
            if let Some(file_name) = file_name {
                let galley = widgets::elided(
                    ui,
                    file_name.to_owned(),
                    egui::FontId::proportional(theme::type_scale::MICRO),
                    palette.text_weak,
                    tile.x - 8.0,
                    1,
                );
                ui.painter().galley(
                    egui::pos2(rect.center().x - galley.size().x / 2.0, below),
                    galley,
                    palette.text_weak,
                );
            }
        }

        // While dragged, a copy of the picture follows the mouse.
        if response.dragged()
            && let Some(pointer) = ui.ctx().pointer_latest_pos()
        {
            let layer = egui::LayerId::new(egui::Order::Tooltip, id.with("dragged"));
            let ghost = egui::Rect::from_center_size(
                pointer + egui::vec2(18.0, 18.0),
                egui::vec2(40.0, 40.0),
            );
            let painter = ui.ctx().layer_painter(layer);
            painter.rect_filled(ghost.expand(3.0), 6.0, ui.visuals().window_fill);
            match &thumbnail {
                Some(texture) => {
                    painter.image(texture.id(), ghost, uv(), egui::Color32::WHITE);
                }
                None => {
                    painter.text(
                        ghost.center(),
                        egui::Align2::CENTER_CENTER,
                        icon_of(entry),
                        egui::FontId::proportional(crate::theme::size::ICON_XL),
                        entry.kind.color(ui.visuals()),
                    );
                }
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        let mut menu = None;
        // Built-in props are in every project already.
        if entry.kind != AssetKind::Prop {
            let path = entry.path.clone();
            let name = entry.name.clone();
            let local = self.is_local(&path);
            let prefab = entry.kind == AssetKind::Prefab;
            let material = entry.kind == AssetKind::Material;
            let model = entry.kind == AssetKind::Model;
            // The picked assets if this is one of them, or else just this.
            let export = if picked {
                self.picked.clone()
            } else {
                vec![path.clone()]
            };
            // Only the project's own files: built-in props and global
            // assets it hasn't got have none to delete.
            let deletable: Vec<String> = export
                .iter()
                .filter(|path| self.is_local(path))
                .cloned()
                .collect();
            let mut quick = false;
            response.context_menu(|ui| {
                if (model || prefab || material)
                    && ui
                        .add(
                            egui::Button::new(format!("{} {}", icons::EYE, tr("Quick Look")))
                                .shortcut_text(tr("Space")),
                        )
                        .on_hover_text(tr(
                            "A live 3D look at it, in a window you can turn it round in.",
                        ))
                        .clicked()
                {
                    quick = true;
                    ui.close();
                }
                if (model || prefab || material)
                    && ui
                        .button(format!("{} {}", icons::CUBE, tr("View")))
                        .on_hover_text(tr("Look at it from every side in the Object Viewer."))
                        .clicked()
                {
                    menu = Some(ItemMenu::View { path: path.clone() });
                    ui.close();
                }
                if local
                    && ui
                        .button(format!(
                            "{} {}",
                            icons::MAGNIFYING_GLASS,
                            tr("Find References")
                        ))
                        .on_hover_text(tr(
                            "List every Instance, script, material, prefab, level and data \
                             table that uses it.",
                        ))
                        .clicked()
                {
                    menu = Some(ItemMenu::FindReferences { path: path.clone() });
                    ui.close();
                }
                // Plugins' items (`plugin:AddAssetAction`), for the project's own files.
                if local && can_edit {
                    for (plugin, action) in &self.plugin_actions {
                        if !action.offered_for(&path) {
                            continue;
                        }
                        let button = ui.button(format!("{} {}", icons::PUZZLE_PIECE, action.label));
                        let button = if action.tooltip.is_empty() {
                            button
                        } else {
                            button.on_hover_text(&action.tooltip)
                        };
                        if button.clicked() {
                            menu = Some(ItemMenu::Plugin {
                                plugin: *plugin,
                                action: action.id,
                                path: path.clone(),
                            });
                            ui.close();
                        }
                    }
                }
                if let Some(picked) = self.global_checkbox(ui, &path) {
                    menu = Some(picked);
                }
                if local && let Some(chosen) = export_package_button(ui, &name, &export) {
                    menu = Some(chosen);
                }
                if !can_edit || !local {
                    return;
                }
                ui.separator();
                if material
                    && ui
                        .button(format!("{} {}", icons::PENCIL_SIMPLE, tr("Edit material")))
                        .on_hover_text(tr("Open it in the Material tab."))
                        .clicked()
                {
                    menu = Some(ItemMenu::EditMaterial { path: path.clone() });
                    ui.close();
                }
                if model
                    && crate::tree_studio::is_tree_model(&path)
                    && ui
                        .button(format!("{} {}", icons::TREE, tr("Edit in Tree Studio")))
                        .on_hover_text(tr(
                            "Shape this kind of tree in the Tree Studio: its size, branches, \
                             bark and leaves. Every tree of this kind changes with it.",
                        ))
                        .clicked()
                {
                    menu = Some(ItemMenu::EditTree { path: path.clone() });
                    ui.close();
                }
                if model
                    && ui
                        .button(format!("{} {}", icons::POLYGON, tr("Edit in Model Studio")))
                        .on_hover_text(tr(
                            "Edit its meshes in the Model Studio tab. Saving writes a .glb.",
                        ))
                        .clicked()
                {
                    menu = Some(ItemMenu::EditModel { path: path.clone() });
                    ui.close();
                }
                if model
                    && path.to_ascii_lowercase().ends_with(".glb")
                    && ui
                        .button(format!(
                            "{} {}",
                            icons::ARROW_SQUARE_OUT,
                            tr("Edit in Blender")
                        ))
                        .on_hover_text(tr(
                            "Open it in Blender. Save there (Ctrl+S) to send it back; \
                             MeshParts using it reload.",
                        ))
                        .clicked()
                {
                    menu = Some(ItemMenu::EditInBlender { path: path.clone() });
                    ui.close();
                }
                if crate::app::import_presets::is_texture_file(&path)
                    && let Some(folder) = &self.folder
                    && let Some(chosen) = import_preset_menu(ui, folder, &path)
                {
                    menu = Some(chosen);
                }
                if !prefab
                    && ui
                        .button(format!(
                            "{} {}",
                            icons::PENCIL_SIMPLE,
                            tr("Rename or Move…")
                        ))
                        .on_hover_text(tr(
                            "Give it another name or folder. Everything that uses it is \
                             changed to match, as one undo step.",
                        ))
                        .clicked()
                {
                    menu = Some(ItemMenu::Move { path: path.clone() });
                    ui.close();
                }
                if prefab {
                    if ui
                        .button(format!("{} {}", icons::PENCIL_SIMPLE, tr("Rename")))
                        .clicked()
                    {
                        menu = Some(ItemMenu::Rename {
                            path: path.clone(),
                            name: name.clone(),
                        });
                        ui.close();
                    }
                    if ui
                        .button(format!("{} {}", icons::COPY, tr("Duplicate")))
                        .clicked()
                    {
                        menu = Some(ItemMenu::Duplicate { path: path.clone() });
                        ui.close();
                    }
                    if ui
                        .button(format!("{} {}", icons::GIT_BRANCH, tr("New variant")))
                        .on_hover_text(tr(
                            "Make a prefab built on this one, such as a Red Enemy from an \
                             Enemy. Its changes are its own; the rest follows this prefab.",
                        ))
                        .clicked()
                    {
                        menu = Some(ItemMenu::NewVariant { path: path.clone() });
                        ui.close();
                    }
                    if let Some(chosen) = self.fits_face_checkbox(ui, &path) {
                        menu = Some(chosen);
                    }
                }
                if let Some(chosen) = delete_button(ui, &name, &deletable) {
                    menu = Some(chosen);
                }
            });
            if quick {
                self.quick_look(entry);
            }
        }
        let pick = can_edit && takes.is_some() && response.clicked();
        let place = can_edit && !pick && response.double_clicked();
        if response.clicked() && !pick {
            let modifiers = ui.input(|input| input.modifiers);
            self.pick_click(&entry.path, modifiers.command || modifiers.ctrl);
        }
        (place, pick, menu)
    }

    pub(super) fn paint_picture(
        &self,
        ui: &egui::Ui,
        picture: egui::Rect,
        entry: &AssetEntry,
        thumbnail: Option<&egui::TextureHandle>,
    ) {
        let painter = ui.painter();
        let palette = theme::palette(ui.ctx());
        painter.rect(
            picture,
            5.0,
            palette.inset,
            egui::Stroke::new(1.0_f32, palette.border),
            egui::StrokeKind::Inside,
        );
        let side = picture.width();
        match thumbnail {
            Some(texture) => {
                // Fitted inside the square, keeping its shape.
                let [w, h] = texture.size().map(|n| n as f32);
                let scale = (side / w).min(side / h);
                let fitted =
                    egui::Rect::from_center_size(picture.center(), egui::vec2(w, h) * scale);
                painter.image(texture.id(), fitted, uv(), egui::Color32::WHITE);
            }
            None => {
                painter.text(
                    picture.center(),
                    egui::Align2::CENTER_CENTER,
                    icon_of(entry),
                    egui::FontId::proportional(side * 0.47),
                    entry.kind.color(ui.visuals()),
                );
            }
        }
    }
}

/// The Import preset ▸ submenu of a texture file's tile (R12): every preset,
/// the file's ticked. Picking its folder's preset takes away its own pick.
fn import_preset_menu(ui: &mut egui::Ui, folder: &std::path::Path, path: &str) -> Option<ItemMenu> {
    let mut chosen = None;
    ui.menu_button(
        format!("{} {}", icons::SLIDERS_HORIZONTAL, tr("Import preset")),
        |ui| {
            let presets = axcenity_assets::ImportPresets::read_or_default(folder);
            let current = presets.preset_of(folder, path);
            let inherited = presets
                .folder_preset(path)
                .unwrap_or_else(|| axcenity_assets::DEFAULT_PRESET.to_owned());
            for name in presets.names() {
                let tip = presets
                    .settings(&name)
                    .map(|settings| settings.describe())
                    .unwrap_or_default();
                let label = if name == inherited {
                    tr_args("{name} (its folder's)", &[("name", &name)])
                } else {
                    name.clone()
                };
                if ui
                    .radio(name == current, label)
                    .on_hover_text(tip)
                    .clicked()
                    && name != current
                {
                    chosen = Some(ItemMenu::ImportPreset {
                        path: path.to_owned(),
                        preset: (name != inherited).then_some(name),
                    });
                    ui.close();
                }
            }
        },
    )
    .response
    .on_hover_text(tr(
        "How this texture is compressed and how big it's kept. Undo puts the last one back.",
    ));
    chosen
}

/// One clickable quick-filter source tab in the Assets panel's Tabbed view:
/// optional Phosphor icon, source label, and compact item count pill.
fn source_tab(
    ui: &mut egui::Ui,
    icon: Option<&str>,
    label: &str,
    count: usize,
    active: bool,
    palette: &theme::Palette,
) -> egui::Response {
    let text = match icon {
        Some(glyph) => format!("{glyph}  {label}"),
        None => label.to_owned(),
    };
    let count_text = count.to_string();
    let label_color = if active {
        palette.accent_text
    } else {
        palette.text_secondary
    };
    let label_galley = ui.painter().layout_no_wrap(
        text,
        egui::FontId::new(
            theme::type_scale::SMALL,
            if active {
                theme::medium_family()
            } else {
                egui::FontFamily::Proportional
            },
        ),
        label_color,
    );
    let count_galley = ui.painter().layout_no_wrap(
        count_text,
        egui::FontId::new(theme::type_scale::CAPTION, theme::medium_family()),
        if active {
            palette.accent_text
        } else {
            palette.text_muted
        },
    );
    let badge_w = (count_galley.size().x + 8.0).max(16.0);
    let width = 8.0 + label_galley.size().x + 6.0 + badge_w + 6.0;
    let height = 22.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, active, label)
    });
    let fill = if active {
        palette.accent_soft
    } else if response.hovered() {
        palette.control_hover
    } else {
        palette.surface
    };
    let stroke_color = if active {
        palette.accent
    } else if response.hovered() {
        palette.border_strong
    } else {
        palette.border
    };
    ui.painter().rect(
        rect,
        theme::radius::CONTROL,
        fill,
        egui::Stroke::new(1.0_f32, stroke_color),
        egui::StrokeKind::Inside,
    );
    ui.painter().galley(
        egui::pos2(
            rect.left() + 8.0,
            rect.center().y - label_galley.size().y / 2.0,
        ),
        label_galley,
        label_color,
    );
    let badge_rect = egui::Rect::from_center_size(
        egui::pos2(rect.right() - 6.0 - badge_w / 2.0, rect.center().y),
        egui::vec2(badge_w, 14.0),
    );
    ui.painter().rect_filled(
        badge_rect,
        7.0,
        if active {
            palette.accent.gamma_multiply(0.22)
        } else {
            palette.elevated
        },
    );
    ui.painter().galley(
        badge_rect.center() - count_galley.size() / 2.0,
        count_galley,
        if active {
            palette.accent_text
        } else {
            palette.text_muted
        },
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One row of the texture map rows: its words and a button that asks
/// first. True when the button was clicked.
fn map_row(
    ui: &mut egui::Ui,
    icon: &str,
    text: &str,
    button: &str,
    hover: &str,
    can_edit: bool,
) -> bool {
    let palette = theme::palette(ui.ctx());
    let mut clicked = false;
    responsive::toolbar(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add(
            egui::Label::new(
                egui::RichText::new(theme::with_icon(icon, text)).color(palette.text_secondary),
            )
            .wrap(),
        );
        clicked = ui
            .add_enabled(
                can_edit,
                widgets::button(widgets::Role::Secondary, None, button, &palette)
                    .min_size(egui::vec2(0.0, 22.0)),
            )
            .on_hover_text(hover)
            .on_disabled_hover_text(tr("Press Stop to move assets."))
            .clicked();
    });
    ui.add_space(4.0);
    clicked
}
