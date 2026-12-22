use super::*;
use axcenity_locale::tr;
use clip_editor::ClipAsk;

impl AnimationStudio {
    /// The open clip: its toolbar, preview, drawer, timeline or dope sheet,
    /// and settings. `root` says what a property clip's preview shows, with
    /// the object the Explorer selection stands for.
    #[allow(clippy::too_many_arguments)] // Each is a different input to the tab.
    pub(super) fn clip_body(
        &mut self,
        ui: &mut egui::Ui,
        project: &Path,
        assets: &Assets,
        render_state: Option<&RenderState>,
        world: &mut World,
        (root, select): (Root, Option<InstanceId>),
        stylesheets: &[axcenity_ui::Stylesheet],
        output: &mut Output,
        actions: &mut Vec<StudioAction>,
    ) {
        // The transport's keys first, before any widget of the clip's can
        // take Space or an arrow.
        if self.wants_transport_keys(ui.ctx()) {
            let commands = ui.input_mut(transport::clip_keys);
            // Up and Down step to the previous and next key.
            let key_times = self.clip_key_times();
            if let Some(doc) = self.clip.playback() {
                for command in commands {
                    match command {
                        transport::Command::PreviousEdit | transport::Command::NextEdit => {
                            transport::apply_with(
                                doc,
                                &mut transport::PlayMode::default(),
                                &key_times,
                                command,
                            )
                        }
                        command => transport::apply(doc, command),
                    }
                }
            }
        }
        self.clip.drawn = Some((ui.max_rect(), ui.ctx().cumulative_pass_nr()));
        // "Preview on" picked something: it's shown until Follow the
        // selection is picked (or it's deleted).
        if self.clip.preview_on.is_some_and(|id| !world.contains(id)) {
            self.clip.preview_on = None;
        }
        let root = self.clip.preview_on.map_or(root, Root::Followed);
        match root {
            Root::Followed(object) => self.clip.objects.follow_within(world, object, select),
            Root::Selected => self.clip.objects.follow(world, select),
        }
        // An edit in the Explorer or Properties (a prop added, removed,
        // renamed or replaced) is copied into the preview once the mouse is
        // up, and tracks follow what was renamed or moved.
        if !ui.input(|input| input.pointer.any_down()) {
            let moved = self.clip.objects.sync(world);
            if !moved.is_empty()
                && let Some(Clip::Property(doc)) = &mut self.clip.doc
            {
                doc.retarget(&moved);
            }
        }
        // A keyed clip's tracks that climb out of what plays it
        // (`../Pistol`) show what they move beside it.
        if let Some(Clip::Property(doc)) = &self.clip.doc {
            let targets: Vec<&str> = doc.file.tracks.iter().map(|t| t.target.as_str()).collect();
            self.clip.objects.reach(world, &targets);
        }
        let stacked = ui.available_width() < STACK_BELOW;
        let pick = egui::Panel::top("clip toolbar")
            .show(ui, |ui| self.clip_toolbar(ui, world, assets, stacked, root))
            .inner;
        if let Some(pick) = pick {
            self.act(pick, project, assets, world, output, actions);
        }

        let dt = f64::from(ui.input(|input| input.unstable_dt)).min(MAX_FRAME_SECONDS)
            * self.clip.rate.0;
        let playing = match &mut self.clip.doc {
            Some(Clip::Take(doc)) => {
                doc.tick(dt);
                doc.playing
            }
            Some(Clip::Property(doc)) => {
                doc.tick(dt);
                doc.playing
            }
            None => false,
        };
        if playing {
            ui.ctx().request_repaint();
        }

        // A property clip poses its copy at the playhead (with moves not
        // yet keyed on top), before anything is drawn.
        let mut problem = None;
        let keys = self.wants_keys(ui.ctx());
        // 2 and 4, Move and Rotate as in the Scene view, pick the bone tool.
        if keys {
            use crate::gizmo::Tool;
            use crate::shortcuts::{Action, consume};
            let tool = ui.input_mut(|input| {
                if consume(input, Action::Tool(Tool::Move)) {
                    Some(Tool::Move)
                } else if consume(input, Action::Tool(Tool::Rotate)) {
                    Some(Tool::Rotate)
                } else {
                    None
                }
            });
            if let Some(tool) = tool {
                self.clip.bones.tool = tool;
                self.clip.objects.bones.tool = tool;
            }
        }
        // Shift+K keys the whole pose (+ Key Pose), before K alone keys
        // the selected (a plain key's shortcut also matches with Shift).
        if keys
            && ui.input_mut(|input| {
                crate::shortcuts::consume(input, crate::shortcuts::Action::KeyPose)
            })
            && let Err(problem) = self.key_pose(assets)
        {
            output.warning(problem);
        }
        if let Some(Clip::Take(doc)) = &mut self.clip.doc
            && keys
            && let Some(bone) = self.clip.bones.selected
            && ui.input(|input| {
                crate::shortcuts::pressed(input, crate::shortcuts::Action::KeySelected)
            })
            && let Err(problem) = doc.key_selected(assets, bone)
        {
            output.warning(problem);
        }
        if let Some(Clip::Property(doc)) = &mut self.clip.doc
            && keys
            && doc.shortcuts(ui)
            && let Some(focus) = self.clip.objects.focus()
        {
            doc.key_focus(&focus);
        }
        if let Err(err) = self.pose_copy(assets) {
            problem = Some(err);
        }

        let mut ask = None;
        let mut convert = false;
        let mut events = Vec::new();
        if stacked {
            egui::CentralPanel::default().show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("clip stacked")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        let height = (ui.available_width() * 0.75).clamp(160.0, 320.0);
                        let shown = ui.scope(|ui| {
                            self.clip_preview(
                                ui,
                                assets,
                                render_state,
                                stylesheets,
                                problem.as_deref(),
                                height,
                                output,
                            )
                        });
                        self.recording_frame(ui, shown.response.rect);
                        events.extend(shown.inner);
                        egui::CollapsingHeader::new(self.drawer_title())
                            .id_salt("clip drawer stacked")
                            .icon(widgets::chevron)
                            .show(ui, |ui| events.extend(self.clip_drawer(ui, assets)));
                        ui.separator();
                        convert |= self.clip_timeline(ui, assets);
                        ui.separator();
                        egui::CollapsingHeader::new(format!("{} Settings", icons::SLIDERS))
                            .id_salt("clip inspector stacked")
                            .default_open(true)
                            .icon(widgets::chevron)
                            .show(ui, |ui| {
                                ask = self.clip_inspector(ui, assets, project, output)
                            });
                    });
            });
        } else {
            // The dope sheet (a linked clip's under its timeline) grows
            // with its tracks, so it can be resized.
            let mut panels = self.docked.panels;
            panels::panel(
                ui,
                Edge::Bottom,
                "clip dope sheet",
                &mut panels.bottom,
                |ui| {
                    // A keyed clip's dope sheet fills the panel and scrolls
                    // its own rows under a ruler that stays put; a take's
                    // timeline scrolls as a whole.
                    if matches!(self.clip.doc, Some(Clip::Property(_))) {
                        convert |= self.clip_timeline(ui, assets);
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("clip timeline scroll")
                            .show(ui, |ui| convert |= self.clip_timeline(ui, assets));
                    }
                },
            );
            panels::panel(ui, Edge::Right, "clip inspector", &mut panels.right, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("clip inspector scroll")
                    .show(ui, |ui| {
                        ask = self.clip_inspector(ui, assets, project, output)
                    })
            });
            panels::panel(ui, Edge::Left, "clip drawer", &mut panels.left, |ui| {
                ui.strong(self.drawer_title());
                egui::ScrollArea::vertical()
                    .id_salt("clip drawer scroll")
                    .show(ui, |ui| events.extend(self.clip_drawer(ui, assets)))
            });
            self.docked.panels = panels;
            egui::CentralPanel::default().show(ui, |ui| {
                let height = ui.available_height();
                events.extend(self.clip_preview(
                    ui,
                    assets,
                    render_state,
                    stylesheets,
                    problem.as_deref(),
                    height,
                    output,
                ));
                self.recording_frame(ui, ui.max_rect());
            });
        }
        if convert && let Some(path) = self.clip_path() {
            self.act(
                Pick::ConvertToKeys(path),
                project,
                assets,
                world,
                output,
                actions,
            );
        }
        match (ask, self.clip_path()) {
            (Some(ClipAsk::Rename), Some(path)) => {
                self.dialog = Some(Dialog::Rename {
                    name: axcenity_anim::files::clip_name(&path).to_owned(),
                    path,
                    error: None,
                });
            }
            (Some(ClipAsk::TrimCopy), Some(path)) => self.act(
                Pick::NewVersion(path, "trimmed"),
                project,
                assets,
                world,
                output,
                actions,
            ),
            _ => {}
        }

        if !events.is_empty() {
            ui.ctx().request_repaint();
        }
        self.preview_events(events);
    }

    /// Poses a property clip's copy at the playhead, with moves not yet
    /// keyed on top, and its skeleton if it's a skinned MeshPart. Fails,
    /// saying why, if the clip can't play.
    pub(super) fn pose_copy(&mut self, assets: &Assets) -> Result<(), String> {
        let Some(Clip::Property(doc)) = &mut self.clip.doc else {
            return Ok(());
        };
        let posed = doc
            .evaluated()
            .map(|evaluated| self.clip.objects.pose(&evaluated));
        let rigged = self.clip.objects.rigged(assets);
        doc.rig = rigged.as_ref().and_then(|model| model.rig.clone());
        let skeleton = rigged.map(|model| {
            let pose = doc.bone_pose(model.rig.as_deref().expect("rigged"));
            (model, pose)
        });
        self.clip.objects.pose_bones(skeleton);
        posed
    }

    /// Both previews hold and show the open clip's pins.
    pub(super) fn follow_pins(&mut self) {
        let path = self.clip_path().unwrap_or_default();
        self.clip.bones.for_clip(&path);
        self.clip.objects.bones.for_clip(&path);
    }

    /// What was done in a property clip's preview: a pick selects there; a
    /// move is keyed with Auto Key on, or shown until the playhead moves.
    pub(super) fn preview_events(&mut self, events: Vec<PreviewEvent>) {
        if let Some(Clip::Property(doc)) = &mut self.clip.doc {
            for event in events {
                match event {
                    PreviewEvent::Select(id) => {
                        self.clip.objects.selected = id;
                        let focus = self.clip.objects.focus();
                        if let Some(track) =
                            doc.file.tracks.iter().find(|t| {
                                focus.as_ref().is_some_and(|focus| focus.target == t.target)
                            })
                        {
                            doc.selected_track = Some(track.id.clone());
                        }
                    }
                    PreviewEvent::Edit(edits) => {
                        let objects = &self.clip.objects;
                        doc.edit_from(edits, self.clip.auto_key.0, |edit| objects.rest_value(edit));
                    }
                    PreviewEvent::SetPivot { id, offset } => {
                        self.written.push(StudioAction::SetPivot { id, offset });
                    }
                    // Said in Output where the preview is drawn.
                    PreviewEvent::Warn(_) => {}
                }
            }
        }
    }

    /// What's open's playback, the preview model ("Preview on…") or the
    /// copy shown, the Preview-on line, the buttons that show or hide the drawer and the
    /// inspector, and the ⋯ menu. Returns what the ⋯ menu asked for.
    pub(super) fn clip_toolbar(
        &mut self,
        ui: &mut egui::Ui,
        world: &World,
        assets: &Assets,
        stacked: bool,
        root: Root,
    ) -> Option<Pick> {
        let open = self.clip_path();
        responsive::toolbar(ui, |ui| {
            let mut pick = None;
            let Some(doc) = &mut self.clip.doc else {
                return pick;
            };
            match doc {
                Clip::Take(doc) => {
                    doc.controls(ui, assets, &self.files.models);
                    self.clip.pose.overlay_toggles(ui);
                }
                Clip::Property(doc) => {
                    doc.controls(ui);
                    responsive::room_for(ui, 140.0);
                    let objects = &mut self.clip.objects;
                    self.clip.skinned = objects
                        .root()
                        .map(|root| skinned_near(world, assets, root))
                        .unwrap_or_default();
                    let on = format!(
                        "{} Preview on {}",
                        icons::CUBE,
                        objects.root_name().unwrap_or("(select something)")
                    );
                    let hover = match (self.clip.preview_on, root) {
                        (Some(_), _) => tr("The preview shows a copy of what you picked here"),
                        (None, Root::Followed(_)) => {
                            tr("The preview shows a copy of the object being animated")
                        }
                        (None, Root::Selected) => tr(
                            "The preview shows a copy of the Part, Model or Screen selected in the Explorer",
                        ),
                    };
                    let preview_on = &mut self.clip.preview_on;
                    let skinned = &self.clip.skinned;
                    ui.menu_button(on, |ui| {
                        if skinned.is_empty() {
                            ui.weak(tr("Nothing with a skeleton here"));
                        }
                        for (id, name) in skinned {
                            let shown = objects.root() == Some(*id);
                            if ui
                                .selectable_label(shown, format!("{} {name}", icons::BONE))
                                .on_hover_text(tr("Preview on this, and pose its bones"))
                                .clicked()
                            {
                                *preview_on = Some(*id);
                                ui.close();
                            }
                        }
                        ui.separator();
                        if ui
                            .selectable_label(preview_on.is_none(), tr("Follow the selection"))
                            .on_hover_text(hover)
                            .clicked()
                        {
                            *preview_on = None;
                            ui.close();
                        }
                    })
                    .response
                    .on_hover_text(hover);
                    if objects.root().is_some()
                        && ui
                            .small_button(icons::ARROWS_CLOCKWISE)
                            .on_hover_text(tr(
                                "Copy it again from the world, after editing it there",
                            ))
                            .clicked()
                    {
                        objects.refresh(world);
                    }
                    if let Some(id) = objects.addable(world)
                        && let Some(name) = world.get(id).map(|i| i.name().to_owned())
                        && ui
                            .button(format!("{} Add {name}", icons::PLUS))
                            .on_hover_text(format!(
                                "Show {name} beside {} and animate it in this clip too (a prop, a door, another character)",
                                objects.root_name().unwrap_or("it")
                            ))
                            .clicked()
                    {
                        objects.add(world, id);
                    }
                    if let Some(id) = objects.addable(world)
                        && let Some(name) = world.get(id).map(|i| i.name().to_owned())
                        && ui
                            .small_button(format!("{} Go to {name}", icons::ARROW_RIGHT))
                            .on_hover_text(format!(
                                "Leave this clip and follow {name}, to give it a clip of its own"
                            ))
                            .clicked()
                    {
                        self.follow_next = true;
                    }
                    self.clip.pose.overlay_toggles(ui);
                }
            }
            ui.separator();
            if !stacked {
                let drawer = if matches!(doc, Clip::Take(_)) {
                    "the bones"
                } else {
                    "the objects"
                };
                self.docked.panels.toggles(
                    ui,
                    &[
                        (Edge::Left, drawer),
                        (Edge::Bottom, "the timeline"),
                        (Edge::Right, "the settings"),
                    ],
                );
            }
            let linked = matches!(doc, Clip::Take(_));
            if let Some(path) = &open {
                ui.menu_button(icons::DOTS_THREE, |ui| {
                    if linked {
                        if ui
                            .button(format!("{} Convert to keys", icons::KEY))
                            .on_hover_text(
                                tr("Bake the take into bone keys you can edit, and unlink the clip (one undo step)"),
                            )
                            .clicked()
                        {
                            pick = Some(Pick::ConvertToKeys(path.clone()));
                            ui.close();
                        }
                        ui.separator();
                    }
                    asset_menu(ui, path, &mut pick)
                });
            }
            pick
        })
    }

    /// The drawer's heading: bones for a take clip, objects for a property clip.
    pub(super) fn drawer_title(&self) -> String {
        match &self.clip.doc {
            Some(Clip::Property(_)) => format!("{} Objects", icons::CUBE),
            _ => format!("{} Bones", icons::BONE),
        }
    }

    /// The bones, or the objects and their tracks. Picking an object
    /// selects it in the preview.
    pub(super) fn clip_drawer(
        &mut self,
        ui: &mut egui::Ui,
        assets: &Assets,
    ) -> Option<PreviewEvent> {
        match &mut self.clip.doc {
            Some(Clip::Take(doc)) => {
                doc.bones(ui, assets, &mut self.clip.bones, &mut self.clip.folds);
                None
            }
            Some(Clip::Property(doc)) => {
                match doc.objects(ui, &self.clip.objects, &mut self.clip.folds)? {
                    Drawn::Object(id) => {
                        self.clip.objects.select_bone(None);
                        Some(PreviewEvent::Select(Some(id)))
                    }
                    Drawn::Bone(bone, add) => {
                        self.clip.objects.click_bone(bone, add);
                        Some(PreviewEvent::Select(self.clip.objects.root()))
                    }
                    Drawn::Bones(bones, add) => {
                        self.clip.objects.pick_region(&bones, add);
                        Some(PreviewEvent::Select(self.clip.objects.root()))
                    }
                }
            }
            None => None,
        }
    }

    /// The open clip's preview, `height` points tall: the model posed at the
    /// playhead, or for a property clip, the copy of what it animates. A
    /// take clip's bones are posed here; a property clip's preview reports
    /// its edits.
    #[allow(clippy::too_many_arguments)] // Each is a different input to the preview.
    pub(super) fn clip_preview(
        &mut self,
        ui: &mut egui::Ui,
        assets: &Assets,
        render_state: Option<&RenderState>,
        stylesheets: &[axcenity_ui::Stylesheet],
        problem: Option<&str>,
        height: f32,
        output: &mut Output,
    ) -> Option<PreviewEvent> {
        self.follow_pins();
        match &mut self.clip.doc {
            Some(Clip::Take(doc)) => {
                show_model(&mut self.clip.preview, doc.preview_model.as_deref(), assets);
                let posing = match doc.pose(assets) {
                    Ok(posing) => Some(posing),
                    Err(problem) => {
                        ui.colored_label(ui.visuals().error_fg_color, problem);
                        None
                    }
                };
                let top = ui.cursor().top();
                if let Some(posing) = &posing {
                    let mut steady = self.clip.tools_row;
                    // The same tools whether or not a bone is picked (greyed
                    // out until one is), so picking one never moves the row.
                    steady.show(ui, |ui| {
                        self.clip.bones.tools(ui, posing.rig(), &mut self.clip.pose)
                    });
                    self.clip.tools_row = steady;
                }
                let height = (height - (ui.cursor().top() - top))
                    .min(ui.available_height())
                    .max(80.0);
                let posed = posing
                    .as_ref()
                    .and_then(|posing| posing.model.pose(&posing.pose))
                    .map(std::sync::Arc::new);
                let bones = posing.as_ref().map(|posing| preview::Bones {
                    poser: &mut self.clip.bones,
                    settings: &self.clip.pose,
                    rig: posing.rig(),
                    pose: &posing.pose,
                    locked: &posing.locked,
                });
                let event =
                    self.clip
                        .preview
                        .show_posing(ui, render_state, assets, posed, height, bones);
                match (event, &posing) {
                    (Some(posing::BoneEvent::Pose(bones)), Some(posing)) => {
                        if let Err(problem) =
                            doc.pose_bones(posing.rig(), &bones, self.clip.auto_key.0)
                        {
                            output.warning(problem);
                        }
                    }
                    (Some(posing::BoneEvent::Warn(message)), _) => output.warning(message),
                    _ => {}
                }
                None
            }
            Some(Clip::Property(_)) => {
                let objects = &mut self.clip.objects;
                let settings = &mut self.clip.pose;
                let top = ui.cursor().top();
                let mut steady = self.clip.tools_row;
                steady.show(ui, |ui| {
                    objects.tools(ui, settings);
                    if let Some(problem) = problem {
                        ui.colored_label(ui.visuals().error_fg_color, problem);
                    }
                    let bones_keyed = doc_keys_bones(&self.clip.doc);
                    if bones_keyed && objects.root().is_some() && objects.rig().is_none() {
                        ui.colored_label(
                            theme::palette(ui.ctx()).warning,
                            format!(
                                "{} This clip poses bones, but {} has no skeleton.",
                                icons::WARNING,
                                objects.root_name().unwrap_or("this")
                            ),
                        );
                        for (id, name) in &self.clip.skinned {
                            if ui
                                .button(format!("{} Preview on {name}", icons::BONE))
                                .clicked()
                            {
                                self.clip.preview_on = Some(*id);
                            }
                        }
                    }
                    let missing = objects.missing();
                    if !missing.is_empty() {
                        ui.colored_label(
                            theme::palette(ui.ctx()).warning,
                            format!(
                                "{} Not in this copy: {}",
                                icons::WARNING,
                                missing.join(", ")
                            ),
                        )
                        .on_hover_text(tr("Tracks whose object or property this copy hasn't"));
                    }
                });
                let used = ui.cursor().top() - top;
                let height = (height - used).min(ui.available_height()).max(80.0);
                match objects.show_ui(ui, render_state, assets, stylesheets, height, settings) {
                    Some(PreviewEvent::Warn(message)) => {
                        output.warning(message);
                        None
                    }
                    event => event,
                }
            }
            None => None,
        }
    }

    /// The transport, then the take clip's timeline with its imported keys
    /// under it, or the property clip's dope sheet. Returns true if Convert to keys was
    /// pressed.
    pub(super) fn clip_timeline(&mut self, ui: &mut egui::Ui, assets: &Assets) -> bool {
        let rate = &mut self.clip.rate;
        if let Some(doc) = self.clip.doc.as_mut().map(Clip::playback)
            && let Some(command) = transport::bar(ui, doc, rate)
        {
            transport::apply(doc, command);
        }
        self.key_status(ui, assets);
        match &mut self.clip.doc {
            Some(Clip::Take(doc)) => {
                doc.timeline(ui);
                ui.add_space(4.0);
                let convert = doc.imported(ui, assets);
                self.clip.new_keys = doc.new_keys;
                convert
            }
            Some(Clip::Property(doc)) => {
                let focus = self.clip.objects.focus();
                doc.recording = self.clip.auto_key.0;
                if doc.keys(ui, focus.as_ref())
                    && let Some(focus) = &focus
                {
                    doc.key_focus(focus);
                }
                self.clip.new_keys = doc.new_keys;
                false
            }
            None => false,
        }
    }

    /// The open clip's key times (seconds, sorted, each once): where Up and
    /// Down step to.
    fn clip_key_times(&self) -> Vec<f64> {
        let tracks = match &self.clip.doc {
            Some(Clip::Property(doc)) => &doc.file.tracks[..],
            Some(Clip::Take(doc)) => doc.tracks(),
            None => return Vec::new(),
        };
        let mut times: Vec<f64> = tracks
            .iter()
            .flat_map(|track| track.keys.iter().map(|key| key.time))
            .collect();
        times.sort_by(f64::total_cmp);
        times.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        times
    }

    /// A red frame around the preview while Auto Key is on, so it's plain
    /// that moving something there sets keys (as Unity tints its timeline).
    fn recording_frame(&self, ui: &egui::Ui, rect: egui::Rect) {
        let read_only = matches!(&self.clip.doc, Some(Clip::Property(doc)) if doc.read_only);
        if !self.clip.auto_key.0 || self.clip.doc.is_none() || read_only {
            return;
        }
        let color = theme::palette(ui.ctx()).error;
        ui.painter().rect_stroke(
            rect,
            4,
            egui::Stroke::new(2.0_f32, color),
            egui::StrokeKind::Inside,
        );
    }

    /// The keying row above the timeline: Auto Key, + Key Pose, and what
    /// moving something in the preview does now. With Auto Key on it sets a
    /// key (in red, like the frame around the preview); with it off and a
    /// move not keyed yet, moving the playhead drops it, and a button keys
    /// it. A read-only clip shows nothing.
    pub(super) fn key_status(&mut self, ui: &mut egui::Ui, assets: &Assets) {
        let palette = theme::palette(ui.ctx());
        let (playhead, unkeyed) = match &self.clip.doc {
            Some(Clip::Take(doc)) => (doc.playhead, doc.unkeyed()),
            Some(Clip::Property(doc)) if !doc.read_only => (doc.playhead, doc.unkeyed()),
            _ => return,
        };
        let mut key = false;
        let mut key_pose = false;
        let auto_key = &mut self.clip.auto_key.0;
        responsive::toolbar(ui, |ui| {
            auto_key_toggle(ui, auto_key);
            key_pose = ui
                .button(format!("{} Key Pose", icons::PLUS))
                .on_hover_text(
                    tr("Key the whole pose at the playhead: everything this clip animates, where the preview shows it now"),
                )
                .clicked();
            if *auto_key {
                ui.label(
                    egui::RichText::new(format!(
                        "Moving something in the preview keys it at {playhead:.2} s"
                    ))
                    .color(palette.error),
                )
                .on_hover_text(tr("Turn Auto Key off to try moves without keying them"));
            } else if unkeyed {
                ui.label(
                    egui::RichText::new(format!(
                        "{} Not keyed yet: moving the playhead or pressing play drops this change.",
                        icons::WARNING
                    ))
                    .color(palette.warning),
                );
                key = ui
                    .button(format!("{} Key it (K)", icons::KEY))
                    .on_hover_text(tr("Keep the change as a key at the playhead"))
                    .clicked();
            }
        });
        if key_pose && let Err(problem) = self.key_pose(assets) {
            ui.colored_label(palette.error, problem);
        }
        if !key {
            return;
        }
        match &mut self.clip.doc {
            Some(Clip::Take(doc)) => {
                // With moves pending, the bones they turned are keyed and
                // the bone passed is unused.
                let bone = self.clip.bones.selected.unwrap_or_default();
                if let Err(problem) = doc.key_selected(assets, bone) {
                    ui.colored_label(palette.error, problem);
                }
            }
            Some(Clip::Property(doc)) => {
                if let Some(focus) = self.clip.objects.focus() {
                    doc.key_focus(&focus);
                }
            }
            None => {}
        }
    }

    /// Key Pose (the + Key Pose button): keys the whole pose at the playhead (see the clips'
    /// `key_pose`). Returns how many things it keyed.
    pub(super) fn key_pose(&mut self, assets: &Assets) -> Result<usize, String> {
        match &mut self.clip.doc {
            Some(Clip::Take(doc)) => doc.key_pose(assets),
            Some(Clip::Property(doc)) => {
                let objects = &self.clip.objects;
                Ok(doc.key_pose(|edit| objects.rest_value(edit)))
            }
            None => Ok(0),
        }
    }

    /// Convert to keys (the linked clip's ⋯ menu): bakes its take into bone
    /// keys and unlinks it, as one undo step, then opens it as a keyed clip.
    pub(super) fn convert_to_keys(
        &mut self,
        project: &Path,
        assets: &Assets,
        output: &mut Output,
        actions: &mut Vec<StudioAction>,
    ) {
        actions.extend(self.write_all(project, output));
        let Some(Clip::Take(doc)) = &self.clip.doc else {
            return;
        };
        let path = doc.path.clone();
        let name = axcenity_anim::files::clip_name(&path).to_owned();
        let root_motion = doc.file.root_motion;
        let converted = doc.converted(assets).and_then(|file| {
            let before = std::fs::read_to_string(project.join(&path))
                .map_err(|err| format!("its file can't be read: {err}"))?;
            let after = file.to_json();
            axcenity_anim::files::write_file(&project.join(&path), &after)
                .map_err(|err| format!("its file can't be written: {err}"))?;
            Ok((before, after))
        });
        let (before, after) = match converted {
            Ok(files) => files,
            Err(err) => {
                output.error(format!("Could not convert {name} to keys: {err}"));
                return;
            }
        };
        remember(
            actions,
            format!("Convert {name} to keys"),
            vec![store::FileDiff {
                path: path.clone(),
                before: Some(before),
                after: Some(after),
            }],
            None,
        );
        self.badges.remove(&path);
        self.load_clip(project, assets, &path, output);
        output.info(if root_motion {
            format!(
                "Converted {name} to keys. Root motion isn't kept: the keyed clip plays in place."
            )
        } else {
            format!("Converted {name} to keys.")
        });
    }

    /// The previewed skeleton, posed as the preview shows it, and the
    /// selected bones (the gizmo's first), for the Hands and Pose sections;
    /// `None` with nothing posable (a read-only clip, no skeleton).
    fn posed_skeleton(
        &mut self,
        assets: &Assets,
    ) -> Option<(
        std::sync::Arc<axcenity_assets::Rig>,
        Vec<axcenity_assets::BoneTransform>,
        Vec<usize>,
    )> {
        match &mut self.clip.doc {
            Some(Clip::Take(doc)) => {
                let posing = doc.pose(assets).ok()?;
                let rig = std::sync::Arc::new(posing.rig().clone());
                Some((rig, posing.pose, self.clip.bones.selection()))
            }
            Some(Clip::Property(doc)) if !doc.read_only => {
                let objects = &self.clip.objects;
                let rig = std::sync::Arc::new(objects.rig()?.clone());
                let pose = objects.bone_pose()?.to_vec();
                Some((rig, pose, objects.bones.selection()))
            }
            _ => None,
        }
    }

    /// Poses `bones` in the preview the way a drag does: keyed with Auto
    /// Key on, otherwise shown until the playhead moves.
    fn pose_in_preview(
        &mut self,
        ui: &mut egui::Ui,
        rig: &axcenity_assets::Rig,
        bones: &[(usize, axcenity_assets::BoneTransform)],
    ) {
        if bones.is_empty() {
            return;
        }
        let auto_key = self.clip.auto_key.0;
        match &mut self.clip.doc {
            Some(Clip::Take(doc)) => {
                if let Err(problem) = doc.pose_bones(rig, bones, auto_key) {
                    ui.colored_label(theme::palette(ui.ctx()).error, problem);
                }
            }
            Some(Clip::Property(_)) => {
                if let Some(event) = self.clip.objects.bone_edits(bones) {
                    self.preview_events(vec![event]);
                }
            }
            None => {}
        }
    }

    /// The Hands section (for a skeleton with fingers: hand shapes, each
    /// finger's Curl and Spread) and the Pose section (copy, paste, mirror,
    /// and the project's saved poses), above the clip's settings.
    fn posing_sections(&mut self, ui: &mut egui::Ui, assets: &Assets, project: &Path) {
        use axcenity_editor_tools::posing::{Region, regions};
        let Some((rig, pose, selection)) = self.posed_skeleton(assets) else {
            return;
        };
        // Where the picked bone is in the skeleton: the bones above it to
        // click, and those under it.
        if let Some(&bone) = selection.first() {
            let picked = posing::bone_path(ui, &rig, bone, |_| true);
            ui.weak(tr("[ and ] in the preview: the bone above, the bone under"))
                .on_hover_text(tr("Shortcuts you can change in Settings > Shortcuts"));
            if let Some(picked) = picked {
                match &self.clip.doc {
                    Some(Clip::Take(_)) => self.clip.bones.click(picked, false),
                    _ => {
                        self.clip.objects.bones.click(picked, false);
                        self.clip.objects.select_bone(Some(picked));
                    }
                }
            }
            ui.separator();
        }
        if !posing::hands::hands(&rig).is_empty() {
            // Selecting a bone of a hand shows that hand.
            if let Some(Some(Region::Hand(side))) = selection
                .first()
                .and_then(|&bone| regions(&rig).map(|regions| regions[bone]))
            {
                self.clip.hands.side = side;
            }
            // Close until touching needs what the hand holds: a keyed
            // clip's preview has the character's world.
            let held = match &self.clip.doc {
                Some(Clip::Property(_)) => self.clip.objects.held_parts(assets),
                _ => Vec::new(),
            };
            let objects = &self.clip.objects;
            let touches = |a, b| objects.line_meets(assets, &held, a, b);
            let contact = objects
                .skeleton()
                .filter(|_| !held.is_empty())
                .map(|skeleton| posing::hands::Contact {
                    to_world: skeleton.to_world(),
                    touches: &touches,
                });
            let mut posed = Vec::new();
            let hands = &mut self.clip.hands;
            egui::CollapsingHeader::new(format!("{} Hands", icons::HAND))
                .default_open(true)
                .show(ui, |ui| {
                    posed = hands.show(ui, &rig, &pose, contact.as_ref())
                });
            self.pose_in_preview(ui, &rig, &posed);
            ui.separator();
        }
        let mut posed = Vec::new();
        egui::CollapsingHeader::new(format!("{} Pose", icons::PERSON_SIMPLE))
            .default_open(true)
            .show(ui, |ui| {
                posed = self.pose_section(ui, &rig, &pose, &selection, project)
            });
        self.pose_in_preview(ui, &rig, &posed);
        ui.separator();
    }

    /// Copy, Paste and Mirror, and the saved poses (one-key clips in
    /// `assets/animations/Poses`): click one to put it on, Save pose keeps
    /// the selected bones (or the whole pose) under a name. Returns the
    /// bones to pose.
    fn pose_section(
        &mut self,
        ui: &mut egui::Ui,
        rig: &axcenity_assets::Rig,
        pose: &[axcenity_assets::BoneTransform],
        selection: &[usize],
        project: &Path,
    ) -> Vec<(usize, axcenity_assets::BoneTransform)> {
        use posing::body_poses::{BODY_POSES, Kind, Scope, category_of, hand_shape_on};
        use posing::library::{NamedPose, POSES_FOLDER, mirrored};
        let what = if selection.is_empty() {
            "the whole pose"
        } else {
            "the selected bones"
        };
        let humanoid = posing::regions(rig).is_some();
        // What the library puts on goes only on the part of the body
        // picked here (a saved whole-body pose's arms only, say).
        if !humanoid && self.clip.pose_scope.by_region() {
            self.clip.pose_scope = Scope::All;
        }
        let mut library = Vec::new();
        ui.horizontal(|ui| {
            ui.label(tr("Put on"));
            egui::ComboBox::from_id_salt("pose scope")
                .selected_text(self.clip.pose_scope.label())
                .show_ui(ui, |ui| {
                    for scope in Scope::ALL {
                        if scope.by_region() && !humanoid {
                            continue;
                        }
                        ui.selectable_value(&mut self.clip.pose_scope, scope, scope.label());
                    }
                })
                .response
                .on_hover_text(
                    tr("Which part of the body a pose from the library goes on; the rest stays as it is"),
                );
        });
        if humanoid {
            for kind in [Kind::FullBody, Kind::Arms] {
                ui.horizontal_wrapped(|ui| {
                    ui.weak(kind.label());
                    for body in BODY_POSES.iter().filter(|p| p.kind == kind) {
                        if ui.button(body.name).on_hover_text(body.hover).clicked() {
                            library = body.on(rig, pose);
                        }
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                ui.weak(tr("Both hands"));
                for shape in posing::hands::PRESETS {
                    if ui
                        .small_button(shape.name)
                        .on_hover_text(shape.hover)
                        .clicked()
                    {
                        library = hand_shape_on(rig, pose, shape.name, None);
                    }
                }
            });
        }
        let mut posed = Vec::new();
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(format!("{} Copy", icons::COPY))
                .on_hover_text(format!(
                    "Copy {what}, to paste at another time or into another clip"
                ))
                .clicked()
            {
                self.clip.pose_clipboard = Some(NamedPose::take(rig, pose, selection));
            }
            let pasted = self.clip.pose_clipboard.as_ref();
            if ui
                .add_enabled(
                    pasted.is_some(),
                    egui::Button::new(format!("{} Paste", icons::CLIPBOARD)),
                )
                .on_hover_text(tr(
                    "Put the copied pose on the bones it names, at the playhead",
                ))
                .clicked()
                && let Some(named) = pasted
            {
                library = named.put(rig);
            }
            if ui
                .button(format!("{} Mirror", icons::ARROWS_LEFT_RIGHT))
                .on_hover_text(tr("Flip the whole pose left to right"))
                .clicked()
            {
                posed = mirrored(rig, pose, None);
            }
            if ui
                .add_enabled(
                    !selection.is_empty(),
                    egui::Button::new(format!("{} To other side", icons::ARROW_BEND_UP_RIGHT)),
                )
                .on_hover_text(tr(
                    "Give the other side of the body the selected bones' pose, mirrored",
                ))
                .clicked()
            {
                posed = mirrored(rig, pose, Some(selection));
            }
        });
        let saved: Vec<String> = self
            .files
            .clips
            .iter()
            .filter(|path| path.starts_with(&format!("{POSES_FOLDER}/")))
            .cloned()
            .collect();
        ui.weak(if saved.is_empty() {
            tr("No saved poses yet: name one below and press Save.")
        } else {
            tr("Saved poses: click one to put it on.")
        });
        // Saved poses by their folder (`Poses/Hands/…`); those saved
        // before folders are under Saved.
        let mut folders: Vec<(String, Vec<String>)> = Vec::new();
        for path in &saved {
            let rest = &path[POSES_FOLDER.len() + 1..];
            let folder = rest.rsplit_once('/').map_or("Saved", |(folder, _)| folder);
            match folders.iter_mut().find(|(f, _)| f == folder) {
                Some((_, paths)) => paths.push(path.clone()),
                None => folders.push((folder.to_owned(), vec![path.clone()])),
            }
        }
        let mut delete = None;
        for (folder, paths) in &folders {
            ui.horizontal_wrapped(|ui| {
                ui.weak(folder.as_str());
                for path in paths {
                    let name = axcenity_anim::files::clip_name(path);
                    let button = ui.button(name).on_hover_text(tr(
                        "Put this pose on at the playhead. Right-click to delete it.",
                    ));
                    if button.clicked() {
                        match store::read_any_clip(project, path) {
                            Ok(file) => library = NamedPose::from_clip(&file).put(rig),
                            Err(err) => {
                                ui.colored_label(theme::palette(ui.ctx()).error, err);
                            }
                        }
                    }
                    button.context_menu(|ui| {
                        if ui.button(format!("{} Delete", icons::TRASH)).clicked() {
                            delete = Some(path.clone());
                            ui.close();
                        }
                    });
                }
            });
        }
        if !library.is_empty() {
            posed = self.clip.pose_scope.keep(rig, selection, library);
        }
        let mut save = false;
        ui.horizontal(|ui| {
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.clip.pose_name)
                    .hint_text(tr("Pose name"))
                    .desired_width(120.0),
            );
            save |= field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            save |= ui
                .add_enabled(
                    !self.clip.pose_name.trim().is_empty(),
                    egui::Button::new(format!("{} Save pose", icons::FLOPPY_DISK)),
                )
                .on_hover_text(format!("Keep {what} in the project's pose library"))
                .clicked();
        });
        let name = axcenity_anim::files::file_safe(self.clip.pose_name.trim());
        if save && !name.is_empty() {
            let category = category_of(rig, selection);
            let path = format!(
                "{POSES_FOLDER}/{category}/{name}{}",
                axcenity_anim::CLIP_EXTENSION
            );
            let before = std::fs::read_to_string(project.join(&path)).ok();
            let after = NamedPose::take(rig, pose, selection).to_clip().to_json();
            if axcenity_anim::files::write_file(&project.join(&path), &after).is_ok() {
                remember(
                    &mut self.written,
                    format!("Save pose {name}"),
                    vec![store::FileDiff {
                        path,
                        before,
                        after: Some(after),
                    }],
                    None,
                );
                self.clip.pose_name.clear();
                self.rescan(project);
            }
        }
        if let Some(path) = delete
            && let Ok(before) = std::fs::read_to_string(project.join(&path))
            && std::fs::remove_file(project.join(&path)).is_ok()
        {
            let name = axcenity_anim::files::clip_name(&path).to_owned();
            remember(
                &mut self.written,
                format!("Delete pose {name}"),
                vec![store::FileDiff {
                    path,
                    before: Some(before),
                    after: None,
                }],
                None,
            );
            self.rescan(project);
        }
        posed
    }

    /// The open clip's settings, and what they asked for (Rename, Trim a
    /// copy).
    pub(super) fn clip_inspector(
        &mut self,
        ui: &mut egui::Ui,
        assets: &Assets,
        project: &Path,
        output: &mut Output,
    ) -> Option<ClipAsk> {
        // A linked clip's own settings (Start, End, Trim a copy) come
        // first; posing its free bones comes after.
        if let Some(Clip::Take(doc)) = &mut self.clip.doc {
            let ask = doc.inspector(ui);
            self.clip.retarget.show(ui, doc, assets, project, output);
            ui.separator();
            self.posing_sections(ui, assets, project);
            return ask;
        }
        self.posing_sections(ui, assets, project);
        match &mut self.clip.doc {
            Some(Clip::Take(_)) => None,
            Some(Clip::Property(doc)) => {
                let rename = doc.inspector(ui, self.clip.objects.root_name());
                doc.cleanup_section(ui, &assets.rig_definitions());
                rename.then_some(ClipAsk::Rename)
            }
            None => None,
        }
    }
}

/// The Auto Key toggle: red while on.
fn auto_key_toggle(ui: &mut egui::Ui, auto_key: &mut bool) {
    let text = format!("{} {}", icons::RECORD, tr("Auto Key"));
    let text = if *auto_key {
        egui::RichText::new(text).color(theme::palette(ui.ctx()).error)
    } else {
        egui::RichText::new(text)
    };
    if ui
        .selectable_label(*auto_key, text)
        .on_hover_text(tr(
            "On, moving something or a bone in the preview sets a key at the playhead",
        ))
        .clicked()
    {
        *auto_key = !*auto_key;
    }
}

/// A toolbar row that keeps the tallest height it has had at this width,
/// so the preview under it doesn't jump when its tools change (picking a
/// bone swaps the object's tools for the bone's, which may take two rows).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct SteadyRow {
    width: f32,
    height: f32,
}

impl SteadyRow {
    fn show(&mut self, ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
        // A wider row may fit on fewer lines, so it measures again; a
        // narrower one keeps what it has reserved, so it never shrinks back.
        let width = ui.available_width();
        if width > self.width + 1.0 {
            *self = SteadyRow { width, height: 0.0 };
        }
        self.width = width;
        let reserved = self.height;
        let row = ui.scope(|ui| {
            ui.set_min_height(reserved);
            responsive::toolbar(ui, add);
        });
        self.height = reserved.max(row.response.rect.height());
    }
}

/// Whether the open clip is a property clip with bone tracks.
fn doc_keys_bones(doc: &Option<Clip>) -> bool {
    matches!(doc, Some(Clip::Property(doc)) if doc
        .file
        .tracks
        .iter()
        .any(|track| track.property == axcenity_anim::PropertyName::Bone))
}

/// The MeshParts with a skeleton in the Model `root` belongs to (the
/// outermost Model above it, or `root` itself), by name, for "Preview on".
/// Parts worn on another's skeleton (eyes, clothes, hair: they follow
/// their leader's Animator) are left out, so the list holds only what can
/// be posed on its own: a body, a skinned prop.
pub(crate) fn skinned_near(
    world: &World,
    assets: &Assets,
    root: InstanceId,
) -> Vec<(InstanceId, String)> {
    let workspace = world.workspace();
    let mut top = root;
    let mut at = world.get(root).and_then(|i| i.parent());
    while let Some(id) = at.filter(|&id| id != workspace) {
        if world.get(id).is_some_and(|i| i.class() == ClassName::Model) {
            top = id;
        }
        at = world.get(id).and_then(|i| i.parent());
    }
    let rig_of = |id: InstanceId| {
        let instance = world.get(id).filter(|i| i.class() == ClassName::MeshPart)?;
        let mesh = instance.property("MeshId").and_then(Value::as_str)?;
        match assets.model_slot(mesh) {
            axcenity_assets::Slot::Ready(model) => model.rig.clone(),
            _ => None,
        }
    };
    let worn = |id: InstanceId, own: &axcenity_assets::Rig| {
        let has_animator = world.get(id).is_some_and(|i| {
            i.children().iter().any(|c| {
                world
                    .get(*c)
                    .is_some_and(|c| c.class() == ClassName::Animator)
            })
        });
        !has_animator
            && world
                .get(id)
                .and_then(|i| i.parent())
                .and_then(rig_of)
                .is_some_and(|leader| own.bones.iter().any(|b| leader.bone(&b.name).is_some()))
    };
    std::iter::once(top)
        .chain(world.descendants_iter(top))
        .filter(|&id| rig_of(id).is_some_and(|own| !worn(id, &own)))
        .filter_map(|id| Some((id, world.get(id)?.name().to_owned())))
        .collect()
}
