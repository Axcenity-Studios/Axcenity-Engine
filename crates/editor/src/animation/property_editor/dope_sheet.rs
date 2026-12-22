use super::*;
use axcenity_locale::tr;

impl PropertyDoc {
    /// The toolbar's part: Loop. Playing is the transport's, over the
    /// dope sheet.
    pub fn controls(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.file.looping, tr("Loop"))
            .on_hover_text(tr(
                "On, it plays again from the start; off, it holds its last frame",
            ));
    }

    /// The drawer: the copy's objects as a tree, each with its tracks, and
    /// under a skinned root its bones, which fold (`folds`). Returns what
    /// was clicked.
    pub fn objects(
        &mut self,
        ui: &mut egui::Ui,
        preview: &ObjectPreview,
        folds: &mut Folds,
    ) -> Option<Drawn> {
        let Some(root) = preview.root() else {
            ui.weak(tr("Select a Part, Model or Screen in the Explorer."));
            return None;
        };
        let world = preview.world();
        let mut picked = None;
        let mut delete = None;
        let mut shown = BTreeSet::new();
        for (id, depth) in preview.tree() {
            let Some(instance) = world.get(id) else {
                continue;
            };
            let Some(target) = axcenity_anim::reach_path(world, root, id) else {
                continue;
            };
            // What plays the clip isn't something it moves: an Animator or
            // Animation shows only if a track keys it.
            if matches!(instance.class(), ClassName::Animator | ClassName::Animation)
                && !self.file.tracks.iter().any(|t| t.target == target)
            {
                continue;
            }
            ui.horizontal(|ui| {
                ui.add_space(depth as f32 * 12.0);
                let text = format!(
                    "{} {}",
                    theme::class_icon(instance.class()),
                    instance.name()
                );
                let selected = preview.selected == Some(id) && preview.bones.selected.is_none();
                let label = egui::Button::selectable(selected, text).truncate();
                if ui.add(label).clicked() {
                    picked = Some(Drawn::Object(id));
                }
            });
            if id == root
                && let Some(rig) = preview.rig()
            {
                let model = preview.mesh_id().unwrap_or_default();
                let paths = axcenity_anim::bone_paths(rig);
                let tracks_of = |bone: usize| -> Vec<&PropertyTrack> {
                    self.file
                        .tracks
                        .iter()
                        .filter(|t| t.property == PropertyName::Bone)
                        .filter(|t| axcenity_anim::find_bone(rig, &paths, &t.target) == Some(bone))
                        .collect()
                };
                let keys: Vec<usize> = (0..rig.bones.len())
                    .map(|bone| {
                        let tracks = tracks_of(bone);
                        // Folded away, they're still this copy's.
                        shown.extend(tracks.iter().map(|t| t.id.clone()));
                        tracks.iter().map(|t| t.keys.len()).sum()
                    })
                    .collect();
                ui.horizontal(|ui| {
                    ui.add_space(depth as f32 * 12.0 + 12.0);
                    ui.weak(format!("{} Bones", icons::BONE));
                    folds.buttons(ui, &model, rig);
                });
                let add = ui.input(|input| input.modifiers.shift || input.modifiers.command);
                let mut toggle = None;
                let mut region = None;
                let rows = folds.drawer_rows(&model, rig, &keys);
                let grouped = matches!(rows.first(), Some(RegionRow::Header { .. }));
                for drawer_row in rows {
                    let row = match drawer_row {
                        RegionRow::Header {
                            region: which,
                            open,
                            bones,
                            keys,
                        } => {
                            ui.horizontal(|ui| {
                                ui.add_space(depth as f32 * 12.0 + 12.0);
                                let (button, toggled) = super::super::posing::region_header(
                                    ui,
                                    which,
                                    open,
                                    bones.len(),
                                    keys,
                                    preview.bones.has_all(&bones),
                                );
                                if toggled {
                                    region = Some((which, false));
                                }
                                if button.clicked() {
                                    region = Some((which, true));
                                    picked = Some(Drawn::Bones(bones, add));
                                }
                            });
                            continue;
                        }
                        RegionRow::Bone(row) => row,
                    };
                    let bone = row.bone;
                    let name = if grouped {
                        super::super::posing::short_name(&rig.bones[bone].name)
                    } else {
                        &rig.bones[bone].name
                    };
                    ui.horizontal(|ui| {
                        ui.add_space(depth as f32 * 12.0 + 12.0);
                        let (button, toggled) = super::super::posing::bone_row(
                            ui,
                            name,
                            &row,
                            preview.bones.is_selected(bone),
                            false,
                            keys[bone],
                        );
                        if button.clicked() {
                            picked = Some(Drawn::Bone(bone, add));
                        }
                        if toggled {
                            toggle = Some(bone);
                        }
                    });
                    for track in tracks_of(bone) {
                        ui.horizontal(|ui| {
                            ui.add_space(
                                depth as f32 * 12.0 + 12.0 + row.depth as f32 * 8.0 + 34.0,
                            );
                            self.track_label(ui, track, &mut delete);
                        });
                    }
                }
                match region {
                    Some((which, true)) => folds.open_region(&model, which),
                    Some((which, false)) => folds.toggle_region(&model, which),
                    None => {}
                }
                if let Some(bone) = toggle {
                    folds.toggle(&model, rig, bone);
                }
            }
            for track in self.file.tracks.iter().filter(|t| t.target == target) {
                shown.insert(track.id.clone());
                ui.horizontal(|ui| {
                    ui.add_space(depth as f32 * 12.0 + 18.0);
                    self.track_label(ui, track, &mut delete);
                });
            }
        }
        let lost: Vec<&PropertyTrack> = self
            .file
            .tracks
            .iter()
            .filter(|t| !shown.contains(&t.id))
            .collect();
        let mut point = None;
        if !lost.is_empty() {
            ui.add_space(4.0);
            ui.weak(tr("Not in this object:")).on_hover_text(tr(
                "Tracks of objects that aren't here (deleted, renamed or replaced in the Explorer)",
            ));
            // What a gone object's tracks can be pointed at instead: the
            // objects shown, but not what plays the clip.
            let objects: Vec<(String, String)> = preview
                .tree()
                .into_iter()
                .filter(|&(id, _)| {
                    world.get(id).is_some_and(|i| {
                        !matches!(i.class(), ClassName::Animator | ClassName::Animation)
                    })
                })
                .filter_map(|(id, _)| {
                    let name = world.get(id)?.name().to_owned();
                    Some((axcenity_anim::reach_path(world, root, id)?, name))
                })
                .collect();
            let mut targets: Vec<&str> = lost
                .iter()
                .filter(|t| t.property != PropertyName::Bone)
                .map(|t| t.target.as_str())
                .collect();
            targets.sort_unstable();
            targets.dedup();
            for track in lost.iter().filter(|t| t.property == PropertyName::Bone) {
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.weak(&track.target);
                    self.track_label(ui, track, &mut delete);
                });
            }
            for target in targets {
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.weak(format!("{} {target}", icons::WARNING));
                    if !self.read_only {
                        ui.menu_button(format!("{} Point at…", icons::ARROW_RIGHT), |ui| {
                            ui.weak(tr("Move its keys onto:"));
                            for (path, name) in &objects {
                                if ui
                                    .button(name)
                                    .on_hover_text(path.as_str())
                                    .clicked()
                                {
                                    point = Some((target.to_owned(), path.clone()));
                                    ui.close();
                                }
                            }
                        })
                        .response
                        .on_hover_text(
                            tr("It's gone from here: move its tracks onto another object, such as the part that replaced it"),
                        );
                    }
                });
                for track in lost.iter().filter(|t| t.target == target) {
                    ui.horizontal(|ui| {
                        ui.add_space(18.0);
                        self.track_label(ui, track, &mut delete);
                    });
                }
            }
        }
        if let Some(id) = delete {
            self.delete_track(&id);
        }
        if let Some((old, new)) = point {
            self.point_at(&old, &new);
        }
        picked
    }

    pub(super) fn track_label(
        &self,
        ui: &mut egui::Ui,
        track: &PropertyTrack,
        delete: &mut Option<String>,
    ) {
        let selected = self.selected_track.as_deref() == Some(track.id.as_str());
        let text = format!("{} {}", icons::KEY, track.property.as_str());
        ui.add(egui::Button::selectable(selected, text).truncate())
            .on_hover_text(format!("{} keys", track.keys.len()))
            .context_menu(|ui| {
                if ui
                    .button(format!("{} Delete track", icons::TRASH))
                    .clicked()
                {
                    *delete = Some(track.id.clone());
                    ui.close();
                }
            });
    }

    /// Add track, Key selected, copy, paste, delete and snap, then the
    /// dope sheet. Returns true if Key selected was pressed.
    pub fn keys(&mut self, ui: &mut egui::Ui, focus: Option<&Focus>) -> bool {
        let mut key = false;
        crate::responsive::toolbar(ui, |ui| {
            if ui
                .selectable_label(!self.show_curves, tr("Dope sheet"))
                .on_hover_text(tr("Keys in rows, one a track"))
                .clicked()
            {
                self.show_curves = false;
            }
            if ui
                .selectable_label(self.show_curves, tr("Curves"))
                .on_hover_text(tr("The shown tracks' values over time, and Bezier handles"))
                .clicked()
            {
                self.show_curves = true;
            }
            if self.show_curves
                && ui
                    .button(format!("{} Frame all", icons::FRAME_CORNERS))
                    .on_hover_text(tr("Fit the clip and its curves (F)"))
                    .clicked()
            {
                self.frame_all();
            }
            if self.read_only {
                return;
            }
            let addable: Vec<&EvaluatedProperty> = focus
                .map(|focus| {
                    focus
                        .values
                        .iter()
                        .filter(|v| {
                            !self
                                .file
                                .tracks
                                .iter()
                                .any(|t| t.target == v.target && t.property == v.property)
                        })
                        .collect()
                })
                .unwrap_or_default();
            ui.add_enabled_ui(!addable.is_empty(), |ui| {
                crate::widgets::menu_button(ui, Some(icons::PLUS), tr("Add track"), |ui| {
                    for value in &addable {
                        if ui.button(value.property.as_str()).clicked() {
                            self.key_values(std::slice::from_ref(*value));
                            ui.close();
                        }
                    }
                })
                .response
                .on_disabled_hover_text(tr("Select something in the preview to add its tracks"));
            });
            if ui
                .add_enabled(
                    focus.is_some(),
                    egui::Button::new(format!("{} Key selected", icons::KEY)),
                )
                .on_hover_text(tr("Key the selected object at the playhead (K)"))
                .clicked()
            {
                key = true;
            }
            self.new_keys.picker(ui);
            let any = !self.selected.is_empty();
            if ui
                .add_enabled(any, egui::Button::new(icons::COPY))
                .on_hover_text(tr("Copy the selected keys (Ctrl+C)"))
                .clicked()
            {
                self.copy();
            }
            if ui
                .add_enabled(self.can_paste(), egui::Button::new(icons::CLIPBOARD))
                .on_hover_text(tr("Paste at the playhead (Ctrl+V)"))
                .clicked()
            {
                self.paste();
            }
            if ui
                .add_enabled(any, egui::Button::new(icons::TRASH))
                .on_hover_text(tr("Delete the selected keys (Delete)"))
                .clicked()
            {
                self.delete_selected();
            }
            ui.checkbox(&mut self.snap, tr("Snap"))
                .on_hover_text(tr("Put keys and the playhead on whole frames"));
            if self.snap {
                ui.add(
                    egui::DragValue::new(&mut self.fps)
                        .range(1.0..=240.0)
                        .speed(1.0)
                        .suffix(" fps"),
                );
            }
        });
        if self.show_curves {
            self.curves(ui);
        } else {
            self.dope_sheet(ui);
        }
        key
    }

    /// Delete, K, Ctrl+C, Ctrl+X and Ctrl+V, while the mouse is over the
    /// Animation tab. Returns true if K (Key selected) was pressed.
    pub fn shortcuts(&mut self, ui: &egui::Ui) -> bool {
        if self.read_only {
            return false;
        }
        let (delete, key, copy, cut, paste, all) = ui.input(|input| {
            use crate::shortcuts::{Action, pressed};
            (
                pressed(input, Action::DeleteKeys),
                pressed(input, Action::KeySelected),
                pressed(input, Action::CopyKeys),
                pressed(input, Action::CutKeys),
                pressed(input, Action::PasteKeys),
                pressed(input, Action::SelectAllKeys),
            )
        });
        if all {
            self.selected = self
                .file
                .tracks
                .iter()
                .flat_map(|track| track.keys.iter().map(|k| (track.id.clone(), k.id.clone())))
                .collect();
        }
        if copy || cut {
            self.copy();
        }
        if delete || cut {
            self.delete_selected();
        }
        if paste {
            self.paste();
        }
        key
    }

    /// The clip's settings: its name, duration, the selected key and the
    /// events. Returns true if Rename was pressed.
    pub fn inspector(&mut self, ui: &mut egui::Ui, root: Option<&str>) -> bool {
        let mut rename = false;
        ui.horizontal_wrapped(|ui| {
            ui.heading(axcenity_anim::files::clip_name(&self.path));
            if ui
                .small_button(icons::PENCIL_SIMPLE)
                .on_hover_text(tr("Rename this clip (its file)"))
                .clicked()
            {
                rename = true;
            }
        });
        ui.weak(&self.path);
        if root.is_none() {
            ui.weak(tr(
                "Select a Part, Model or Screen in the Explorer to animate a copy of it.",
            ));
        }
        ui.add_space(4.0);
        crate::responsive::form(ui, "property clip settings", |ui| {
            ui.label(tr("Duration"));
            let changed = ui
                .add(
                    egui::DragValue::new(&mut self.file.duration)
                        .speed(0.05)
                        .range(0.0..=3600.0)
                        .suffix(" s"),
                )
                .changed();
            if changed {
                // Keys past the new end move to it.
                let end = self.file.duration;
                for key in self.file.tracks.iter_mut().flat_map(|t| &mut t.keys) {
                    key.time = key.time.min(end);
                }
                for event in &mut self.file.events {
                    event.time = event.time.min(end);
                }
            }
            ui.end_row();
        });

        let one = (self.selected.len() == 1)
            .then(|| self.selected.first().cloned())
            .flatten();
        if let Some((track_id, key_id)) = one
            && let Some(track) = self.file.tracks.iter_mut().find(|t| t.id == track_id)
            && let Some(key) = track.keys.iter_mut().find(|k| k.id == key_id)
        {
            ui.separator();
            ui.strong(format!("Key · {}", track.property.as_str()));
            ui.weak(&track.target);
            let duration = self.file.duration;
            let property = track.property;
            crate::responsive::form(ui, "property key", |ui| {
                ui.label(tr("Time"));
                ui.add(egui::DragValue::new(&mut key.time).speed(0.01).suffix(" s"));
                key.time = key.time.clamp(0.0, duration);
                ui.end_row();
                let shown = shown_numbers(property, &key.value);
                for (i, label) in value_labels(property, shown.len()).iter().enumerate() {
                    let Some(mut number) = shown.get(i).copied() else {
                        break;
                    };
                    ui.label(*label);
                    let unit = matches!(
                        property,
                        PropertyName::Color
                            | PropertyName::BackgroundColor3
                            | PropertyName::TextColor3
                            | PropertyName::Transparency
                            | PropertyName::BackgroundTransparency
                            | PropertyName::ImageTransparency
                    );
                    let mut drag = egui::DragValue::new(&mut number).speed(0.1);
                    if unit {
                        drag = drag.speed(0.01).range(0.0..=1.0);
                    } else if property == PropertyName::Bone && i < 3 {
                        drag = drag.speed(0.5).suffix("°");
                    }
                    if ui.add(drag).changed() {
                        set_shown_number(property, &mut key.value, i, number);
                    }
                    ui.end_row();
                }
                ui.label(tr("Interpolation"));
                egui::ComboBox::from_id_salt("property key interpolation")
                    .selected_text(interp_name(key.interp))
                    .show_ui(ui, |ui| {
                        for interp in [Interp::Step, Interp::Linear, Interp::Ease, Interp::Bezier] {
                            ui.selectable_value(&mut key.interp, interp, interp_name(interp));
                        }
                    });
                ui.end_row();
                match key.interp {
                    Interp::Ease => {
                        let easing = key.easing.get_or_insert_with(Easing::default);
                        ui.label(tr("Style"));
                        egui::ComboBox::from_id_salt("property key easing style")
                            .selected_text(easing.style.as_str())
                            .show_ui(ui, |ui| {
                                for style in EasingStyle::ALL {
                                    ui.selectable_value(&mut easing.style, style, style.as_str());
                                }
                            });
                        ui.end_row();
                        ui.label(tr("Direction"));
                        egui::ComboBox::from_id_salt("property key easing direction")
                            .selected_text(easing.direction.as_str())
                            .show_ui(ui, |ui| {
                                for direction in EasingDirection::ALL {
                                    ui.selectable_value(
                                        &mut easing.direction,
                                        direction,
                                        direction.as_str(),
                                    );
                                }
                            });
                        ui.end_row();
                    }
                    Interp::Bezier => {
                        let handles = key.bezier.get_or_insert(axcenity_anim::DEFAULT_BEZIER);
                        for (i, label) in ["Out time", "Out value", "In time", "In value"]
                            .into_iter()
                            .enumerate()
                        {
                            ui.label(label);
                            let mut drag = egui::DragValue::new(&mut handles[i]).speed(0.01);
                            if i % 2 == 0 {
                                drag = drag.range(0.0..=1.0);
                            }
                            ui.add(drag);
                            ui.end_row();
                        }
                    }
                    _ => {}
                }
            });
        } else if self.selected.len() > 1 {
            ui.separator();
            ui.weak(format!(
                "{} keys selected. Drag one to move them all.",
                self.selected.len()
            ));
        }

        ui.separator();
        ui.strong(tr("Events"));
        let mut remove = None;
        for (i, event) in self.file.events.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::DragValue::new(&mut event.time)
                        .speed(0.01)
                        .suffix(" s"),
                );
                ui.add(egui::TextEdit::singleline(&mut event.name).desired_width(110.0));
                if ui
                    .small_button(icons::TRASH)
                    .on_hover_text(tr("Remove"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.file.events.remove(i);
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_event).desired_width(110.0));
            if ui
                .add_enabled(
                    !self.new_event.trim().is_empty(),
                    egui::Button::new(format!("{} Add at playhead", icons::PLUS)),
                )
                .clicked()
            {
                self.file.events.push(axcenity_anim::ClipEvent {
                    time: self.playhead.clamp(0.0, self.file.duration),
                    name: self.new_event.trim().to_owned(),
                });
            }
        });

        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if self.unwritten() {
                ui.weak(tr("Saving…"));
            } else {
                ui.weak(format!("{} Saved", icons::CHECK));
            }
            if ui
                .add_enabled(self.file != self.opened, egui::Button::new(tr("Revert")))
                .on_hover_text(tr("Put the clip back as it was when it was opened"))
                .clicked()
            {
                self.file = self.opened.clone();
                self.selected.clear();
                self.playhead = 0.0;
            }
        });
        rename
    }

    /// The dope sheet's rows: a track each, except that a group of more
    /// than [`GROUP_OVER`] tracks (a hand's fingers, an object's many
    /// properties) gets a header row of its own, folded at first, whose
    /// keys stand for every key of its tracks at that time.
    pub(super) fn sheet_rows(&self) -> Vec<SheetRow> {
        let groups = self.track_groups();
        let mut rows = Vec::new();
        for (label, tracks) in groups {
            if tracks.len() > GROUP_OVER {
                let open = self.sheet_folds.get(&label).copied().unwrap_or(false);
                rows.push(SheetRow::Group {
                    label,
                    tracks: tracks.clone(),
                    open,
                });
                if open {
                    rows.extend(tracks.into_iter().map(|t| SheetRow::Track(t, true)));
                }
            } else {
                rows.extend(tracks.into_iter().map(|t| SheetRow::Track(t, false)));
            }
        }
        rows
    }

    /// The tracks by group, in the order each group is first met: a bone's
    /// by its body region (for a humanoid), anything else's by its object.
    fn track_groups(&self) -> Vec<(String, Vec<usize>)> {
        let paths = self.rig.as_deref().map(axcenity_anim::bone_paths);
        let regions = self.rig.as_deref().and_then(posing::regions);
        let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
        for (index, track) in self.file.tracks.iter().enumerate() {
            let label = match (&self.rig, &paths, track.property == PropertyName::Bone) {
                (Some(rig), Some(paths), true) => {
                    let region = axcenity_anim::find_bone(rig, paths, &track.target)
                        .and_then(|bone| regions.as_ref()?.get(bone).copied().flatten());
                    region.map_or("Bones".to_owned(), |r| r.label().to_owned())
                }
                (_, _, true) => tr("Bones").to_owned(),
                _ => object_name(&track.target).to_owned(),
            };
            match groups.iter_mut().find(|(l, _)| *l == label) {
                Some((_, tracks)) => tracks.push(index),
                None => groups.push((label, vec![index])),
            }
        }
        groups
    }

    /// The part of the clip the dope sheet shows (all of it unless zoomed).
    fn sheet_span(&self) -> (f64, f64) {
        let duration = self.file.duration.max(0.001);
        match self.sheet_view {
            Some((from, to)) if to > from => (from.max(0.0), to.min(duration)),
            _ => (0.0, duration),
        }
    }

    pub(super) fn dope_sheet(&mut self, ui: &mut egui::Ui) {
        let palette = theme::palette(ui.ctx());
        let duration = self.file.duration.max(0.001);
        let rows = self.sheet_rows();
        let content = ROW * rows.len().max(1) as f32 + 4.0;
        // It fills the room it's given (a docked timeline), its ruler
        // staying put while the rows scroll under it; with no limit (in a
        // scrolling column) it's as tall as its rows.
        let room = ui.available_height();
        let height = if room.is_finite() && room >= RULER + ROW * 2.0 {
            room.min(RULER + content).max(RULER + ROW * 2.0)
        } else {
            RULER + content
        };
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), height),
            egui::Sense::click_and_drag(),
        );
        self.sheet = rect;
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, palette.inset);

        let label_w = (rect.width() * 0.3).clamp(70.0, 160.0);
        let timeline = egui::Rect::from_min_max(
            egui::pos2(rect.left() + label_w + 6.0, rect.top()),
            egui::pos2(rect.right() - 8.0, rect.bottom()),
        );
        let rows_rect =
            egui::Rect::from_min_max(egui::pos2(rect.left(), rect.top() + RULER), rect.max);
        // Scrolling the rows (the wheel), zooming time (Ctrl + wheel, or a
        // pinch) round the mouse, and panning it (Shift + wheel).
        let (scroll, zoom, hover) =
            ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
        let over = response.hovered();
        let most = (content - rows_rect.height()).max(0.0);
        if over && zoom == 1.0 {
            self.sheet_scroll = (self.sheet_scroll - scroll.y).clamp(0.0, most);
        }
        self.sheet_scroll = self.sheet_scroll.clamp(0.0, most);
        let (mut from, mut to) = self.sheet_span();
        let width = timeline.width().max(1.0);
        if over
            && let Some(at) = hover
            && (zoom != 1.0 || scroll.x != 0.0)
        {
            let span = to - from;
            let pivot = from + ((at.x - timeline.left()) / width).clamp(0.0, 1.0) as f64 * span;
            let span_now = (span / zoom as f64).clamp(duration / 200.0, duration);
            let pan = -(scroll.x / width) as f64 * span_now;
            from = pivot - (pivot - from) * span_now / span + pan;
            from = from.clamp(0.0, (duration - span_now).max(0.0));
            to = from + span_now;
            self.sheet_view = (span_now < duration - 1e-9).then_some((from, to));
        }
        if over && ui.input(|i| crate::shortcuts::pressed(i, crate::shortcuts::Action::FrameCurves))
        {
            self.sheet_view = None;
            (from, to) = (0.0, duration);
        }
        let span = (to - from).max(1e-6);
        let x_of = |t: f64| timeline.left() + ((t - from) / span) as f32 * width;
        let t_of =
            |x: f32| (from + ((x - timeline.left()) / width) as f64 * span).clamp(0.0, duration);
        let scroll_y = self.sheet_scroll;
        let row_top = |row: usize| rows_rect.top() + row as f32 * ROW - scroll_y;
        let row_of = |y: f32| {
            if y < rows_rect.top() {
                return None;
            }
            let row = ((y - rows_rect.top() + scroll_y) / ROW).floor();
            (row >= 0.0 && (row as usize) < rows.len()).then_some(row as usize)
        };
        // The keys a row has at each time it has one: a track's own, or a
        // group's, every key of its tracks at that time. Taken once a frame,
        // so the gestures below can change the clip.
        let per_row: Vec<Vec<(f64, Vec<KeyRef>)>> = {
            let tracks = &self.file.tracks;
            rows.iter()
                .map(|row| {
                    let of = |index: usize| -> Vec<(f64, KeyRef)> {
                        let track = &tracks[index];
                        track
                            .keys
                            .iter()
                            .map(|k| (k.time, (track.id.clone(), k.id.clone())))
                            .collect()
                    };
                    let mut all: Vec<(f64, KeyRef)> = match row {
                        SheetRow::Track(index, _) => of(*index),
                        SheetRow::Group { tracks, .. } => {
                            tracks.iter().flat_map(|&t| of(t)).collect()
                        }
                    };
                    all.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let mut times: Vec<(f64, Vec<KeyRef>)> = Vec::new();
                    for (time, key) in all {
                        match times.last_mut() {
                            Some((t, keys)) if (time - *t).abs() < 1e-6 => keys.push(key),
                            _ => times.push((time, vec![key])),
                        }
                    }
                    times
                })
                .collect()
        };
        let row_keys = |row: usize| -> Vec<(f64, Vec<KeyRef>)> { per_row[row].clone() };
        let keys_at = |pos: egui::Pos2| -> Option<Vec<KeyRef>> {
            let row = row_of(pos.y)?;
            row_keys(row)
                .into_iter()
                .map(|(time, keys)| (keys, (x_of(time) - pos.x).abs()))
                .filter(|(_, dx)| *dx <= GRAB)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(keys, _)| keys)
        };

        // Ruler: a tick every "nice" step, and frames when they're far apart.
        let step = nice_step(span, width);
        let mut t = (from / step).floor() * step;
        while t <= to + 1e-9 {
            if t >= from - 1e-9 {
                let x = x_of(t);
                painter.line_segment(
                    [
                        egui::pos2(x, rect.top() + 12.0),
                        egui::pos2(x, rect.bottom()),
                    ],
                    egui::Stroke::new(1.0_f32, palette.border),
                );
                painter.text(
                    egui::pos2(x + 2.0, rect.top() + 1.0),
                    egui::Align2::LEFT_TOP,
                    seconds_label(t),
                    egui::FontId::proportional(crate::theme::type_scale::CAPTION),
                    palette.text_weak,
                );
            }
            t += step;
        }
        if self.snap && self.fps > 0.0 && width / (span * self.fps) as f32 > 6.0 {
            let first = (from * self.fps).ceil() as usize;
            let last = (to * self.fps).floor() as usize;
            for frame in first..=last {
                let x = x_of(frame as f64 / self.fps);
                painter.line_segment(
                    [
                        egui::pos2(x, rect.top() + RULER - 4.0),
                        egui::pos2(x, rect.top() + RULER),
                    ],
                    egui::Stroke::new(1.0_f32, palette.border_strong),
                );
            }
        }

        let rows_painter = painter.with_clip_rect(rows_rect);
        let keys_painter = rows_painter
            .with_clip_rect(rows_rect.intersect(timeline.expand2(egui::vec2(GRAB, 0.0))));
        let font = egui::FontId::proportional(crate::theme::type_scale::SMALL);
        for (index, row) in rows.iter().enumerate() {
            let y = row_top(index);
            if y > rect.bottom() || y + ROW < rows_rect.top() {
                continue;
            }
            let row_rect = egui::Rect::from_min_size(
                egui::pos2(rect.left(), y),
                egui::vec2(rect.width(), ROW),
            );
            let selected_row = matches!(row, SheetRow::Track(t, _)
                if self.selected_track.as_deref() == Some(self.file.tracks[*t].id.as_str()));
            if selected_row {
                rows_painter.rect_filled(row_rect, 0.0, palette.accent_soft);
            } else if matches!(row, SheetRow::Group { .. }) {
                rows_painter.rect_filled(row_rect, 0.0, palette.surface.gamma_multiply(0.8));
            } else if index % 2 == 1 {
                rows_painter.rect_filled(row_rect, 0.0, palette.surface.gamma_multiply(0.4));
            }
            let label_rect = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 4.0, y),
                egui::vec2(label_w, ROW),
            );
            let (text, colour) = match row {
                SheetRow::Group {
                    label,
                    tracks,
                    open,
                } => (
                    format!(
                        "{} {label} ({})",
                        if *open {
                            icons::CARET_DOWN
                        } else {
                            icons::CARET_RIGHT
                        },
                        tracks.len()
                    ),
                    palette.text,
                ),
                SheetRow::Track(t, true) => {
                    let track = &self.file.tracks[*t];
                    let name = if track.property == PropertyName::Bone {
                        posing::short_name(object_name(&track.target)).to_owned()
                    } else {
                        track.property.as_str().to_owned()
                    };
                    (format!("    {name}"), palette.text_secondary)
                }
                SheetRow::Track(t, false) => {
                    let track = &self.file.tracks[*t];
                    (
                        format!(
                            "{} · {}",
                            object_name(&track.target),
                            track.property.as_str()
                        ),
                        palette.text,
                    )
                }
            };
            rows_painter
                .with_clip_rect(label_rect.intersect(rows_rect))
                .text(
                    egui::pos2(label_rect.left(), y + ROW / 2.0),
                    egui::Align2::LEFT_CENTER,
                    text,
                    font.clone(),
                    colour,
                );
            let group = matches!(row, SheetRow::Group { .. });
            for (time, keys) in row_keys(index) {
                let center = egui::pos2(x_of(time), y + ROW / 2.0);
                let selected = keys.iter().all(|k| self.selected.contains(k));
                let (fill, r) = match (selected, group) {
                    (true, _) => (palette.accent, 6.0),
                    (false, true) => (palette.text, 5.5),
                    (false, false) => (palette.text_secondary, 5.0),
                };
                let diamond = vec![
                    center + egui::vec2(0.0, -r),
                    center + egui::vec2(r, 0.0),
                    center + egui::vec2(0.0, r),
                    center + egui::vec2(-r, 0.0),
                ];
                keys_painter.add(egui::Shape::convex_polygon(
                    diamond,
                    fill,
                    egui::Stroke::new(1.0_f32, palette.inset),
                ));
            }
        }
        if self.file.tracks.is_empty() {
            painter.text(
                egui::pos2(timeline.left(), rect.top() + RULER + ROW / 2.0),
                egui::Align2::LEFT_CENTER,
                self.empty_hint(),
                egui::FontId::proportional(crate::theme::type_scale::SMALL),
                palette.text_weak,
            );
        }
        // A scroll bar's thumb, when the rows don't all fit.
        if most > 0.0 {
            let share = rows_rect.height() / content;
            let thumb_h = (rows_rect.height() * share).max(16.0);
            let top = rows_rect.top() + (rows_rect.height() - thumb_h) * (scroll_y / most);
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(rect.right() - 5.0, top),
                    egui::vec2(3.0, thumb_h),
                ),
                theme::radius::NONE,
                palette.border_strong,
            );
        }

        // Interaction. Right-clicking a key not selected selects it alone,
        // for the menu.
        let (modifiers, origin) = ui.input(|i| (i.modifiers, i.pointer.press_origin()));
        let add = modifiers.shift || modifiers.command;
        if response.secondary_clicked()
            && let Some(pos) = response.interact_pointer_pos()
            && let Some(hit) = keys_at(pos)
            && !hit.iter().all(|k| self.selected.contains(k))
        {
            self.selected = hit.into_iter().collect();
        }
        if !self.read_only && !self.selected.is_empty() {
            response.context_menu(|ui| self.easing_menu(ui));
        }
        if response.drag_started()
            && let Some(origin) = origin
        {
            self.gesture = if origin.y < rect.top() + RULER {
                Some(Gesture::Scrub)
            } else if let Some(hit) = keys_at(origin) {
                if !hit.iter().all(|k| self.selected.contains(k)) {
                    if !add {
                        self.selected.clear();
                    }
                    self.selected.extend(hit.iter().cloned());
                }
                let start = self.selected_keys();
                let anchor = start
                    .iter()
                    .find(|(key, _)| *key == hit[0])
                    .map_or(0.0, |(_, time)| *time);
                // Read-only keys are selected, not moved.
                (!self.read_only).then_some(Gesture::Keys {
                    from: t_of(origin.x),
                    anchor,
                    start,
                })
            } else if origin.x >= timeline.left() {
                Some(Gesture::Box { from: origin, add })
            } else {
                None
            };
        }
        if let Some(pointer) = response.interact_pointer_pos() {
            match &self.gesture {
                Some(Gesture::Scrub) if response.dragged() => {
                    self.playhead = self.snapped(t_of(pointer.x));
                    self.playing = false;
                }
                Some(Gesture::Keys {
                    from,
                    anchor,
                    start,
                }) if response.dragged() => {
                    let moved = self.snapped(anchor + t_of(pointer.x) - from) - anchor;
                    let end = self.file.duration;
                    for ((track_id, key_id), time) in start.clone() {
                        if let Some(key) = self
                            .file
                            .tracks
                            .iter_mut()
                            .find(|t| t.id == track_id)
                            .and_then(|t| t.keys.iter_mut().find(|k| k.id == key_id))
                        {
                            key.time = (time + moved).clamp(0.0, end);
                        }
                    }
                }
                Some(Gesture::Box { from, .. }) => {
                    let area = egui::Rect::from_two_pos(*from, pointer);
                    painter.rect(
                        area,
                        0.0,
                        palette.accent_soft,
                        egui::Stroke::new(1.0_f32, palette.accent),
                        egui::StrokeKind::Inside,
                    );
                }
                _ => {}
            }
        }
        if response.drag_stopped() {
            match self.gesture.take() {
                Some(Gesture::Keys { .. }) => self.tidy(),
                Some(Gesture::Box { from, add }) => {
                    if let Some(to) = response.interact_pointer_pos() {
                        let area = egui::Rect::from_two_pos(from, to);
                        if !add {
                            self.selected.clear();
                        }
                        for index in 0..rows.len() {
                            let y = row_top(index) + ROW / 2.0;
                            for (time, keys) in row_keys(index) {
                                if area.contains(egui::pos2(x_of(time), y)) {
                                    self.selected.extend(keys);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let row = row_of(pos.y).and_then(|row| rows.get(row));
            // A group's name folds or unfolds it.
            if let Some(SheetRow::Group { label, open, .. }) = row
                && pos.x < timeline.left()
            {
                self.sheet_folds.insert(label.clone(), !open);
                return;
            }
            if let Some(SheetRow::Track(t, _)) = row {
                self.selected_track = Some(self.file.tracks[*t].id.clone());
            }
            match keys_at(pos) {
                Some(hit) if add => {
                    if hit.iter().all(|k| self.selected.contains(k)) {
                        for key in &hit {
                            self.selected.remove(key);
                        }
                    } else {
                        self.selected.extend(hit);
                    }
                }
                Some(hit) => {
                    self.selected = hit.into_iter().collect();
                }
                None => {
                    if !add {
                        self.selected.clear();
                    }
                    if pos.x >= timeline.left() {
                        self.playhead = self.snapped(t_of(pos.x));
                        self.playing = false;
                    }
                }
            }
        }

        // Playhead.
        if (from..=to).contains(&self.playhead.clamp(0.0, duration)) {
            let px = x_of(self.playhead.clamp(0.0, duration));
            painter.line_segment(
                [egui::pos2(px, rect.top()), egui::pos2(px, rect.bottom())],
                egui::Stroke::new(2.0_f32, palette.error),
            );
        }
    }
}

/// A track's object by name: the last of its target path (`(root)` for the
/// clip's own object).
fn object_name(target: &str) -> &str {
    match target {
        "." | "" => "(root)",
        path => path.rsplit('/').next().unwrap_or(path),
    }
}
